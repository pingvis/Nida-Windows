//! Keep UI-owned navigation live when the show thread has no frame to lend.
//!
//! Engine actions remain ordered and bounded. A full queue applies backpressure
//! before egui consumes more input; no accepted command is overwritten.

use super::UIRunner;
use crate::usecases::ui::{UIActions, UIData, UILayoutState};
use std::time::Duration;

pub(super) const MAX_PENDING_FRAMES: usize = 32;
// Even a 2 ms timed wait can round up to a Windows scheduler tick. A retained
// snapshot makes waiting unnecessary: take the engine only when it is free.
const UI_ENGINE_PATIENCE: Duration = Duration::ZERO;
/// How long the control window waits for the engine once the operator has
/// done something only the engine can apply (a CUT, a fader, a source staged),
/// or once the pending queue is full.
///
/// Taking the engine only when it happened to be free starved a busy engine's
/// edits: the engine thread lets a *waiting* thread have the engine between
/// its frames (`put_and_yield`), and a borrow that never waits is never
/// waiting, so the engine, behind on its frames, took itself back at once.
/// In the soak test of 6 December 2026 a switcher CUT then landed seconds
/// late or seemingly not at all, and once 32 frames were pending the control
/// window stopped drawing. Waiting is what lets the engine yield; it does so
/// as its current frame ends, so this is at most about one engine frame.
pub(super) const UI_EDIT_PATIENCE: Duration = Duration::from_millis(50);

/// Keep interaction at roughly 60 Hz even when a 25/30 fps show, or a busy
/// engine, supplies fewer wakeups. With no interaction, retain idle pacing.
pub(super) fn interaction_wait(interacting: bool, since: Option<Duration>) -> Option<Duration> {
    interacting
        .then(|| Duration::from_micros(16_667).saturating_sub(since.unwrap_or(Duration::MAX)))
}

impl UIRunner {
    pub(super) fn with_ui_engine<R>(
        &mut self,
        what: &'static str,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Option<R> {
        self.with_engine_for(what, self.ui_engine_patience(), f)
    }

    /// No wait while the operator only looks or navigates; a bounded one
    /// while an edit waits to be applied, or the queue is full (see
    /// [`UI_EDIT_PATIENCE`]).
    pub(super) fn ui_engine_patience(&self) -> Duration {
        if self.stashed_actions.len() >= MAX_PENDING_FRAMES
            || self.stashed_actions.iter().any(edits_the_show)
        {
            UI_EDIT_PATIENCE
        } else {
            UI_ENGINE_PATIENCE
        }
    }

    pub(super) fn drain_ui_actions(&mut self) {
        while let Some(actions) = self.stashed_actions.pop_front() {
            if let Some(shown) = self.ui_after(actions) {
                self.last_shown = Some(shown);
            }
        }
    }

    /// Resolve the last remaining positional engine action while the displayed
    /// snapshot still names its target. Reordering/removal during a busy period
    /// must never make a later click remove a different channel.
    pub(super) fn queue_ui_actions(&mut self, mut actions: UIActions, data: &UIData) {
        if let Some(index) = actions.session.remove_channel.take() {
            if let Some(channel) = data.channels.iter().find(|ch| ch.ch_idx == index) {
                actions
                    .commands
                    .push(crate::engine::EngineCommand::RemoveChannel {
                        channel_uuid: channel.uuid.clone(),
                    });
            }
        }
        self.stashed_actions.push_back(actions);
    }
}

/// Whether a frame's actions hold something only the engine can apply.
/// Selection and panel layout are the control window's own and are already
/// shown (see [`update_layout`]); these are not, until the engine has them.
fn edits_the_show(actions: &UIActions) -> bool {
    !actions.commands.is_empty()
        || actions.has_undoable_action()
        || actions.session.undo_requested
        || actions.session.redo_requested
        || actions.session.save_requested
}

/// The engine snapshot can be old while the panel arrangement and selection
/// are current. These fields belong to the UI, so refreshing them needs no
/// engine access and does not pretend an engine mutation has completed.
pub(super) fn update_layout(data: &mut UIData, layout: &UILayoutState) {
    data.selected_deck = layout.selected_deck;
    data.selected_channel = layout.selected_channel;
    data.selected_master = layout.selected_master;
    data.selected_sequence = layout.selected_sequence;
    data.selected_sequence_step = layout.selected_sequence_step;
    data.selected_macro.clone_from(&layout.selected_macro);
    data.stage_editor_open = layout.stage_editor_open;
    data.stage_editor_grid_size = layout.stage_editor_grid_size;
    data.stage_editor_snap = layout.stage_editor_snap;
    data.arrangement_mode_open = layout.arrangement_mode_open;
    data.arrangement_pixels_per_second = layout.arrangement_pixels_per_second;
    data.arrangement_scroll = layout.arrangement_scroll;
    data.arrangement_scroll_y = layout.arrangement_scroll_y;
    data.arrangement_snap = layout.arrangement_snap;
    data.arrangement_focus = layout.arrangement_focus.or_else(|| {
        data.transport
            .loop_region
            .map(|region| crate::usecases::ui::state::FocusRange::new(region.start, region.end))
    });
    data.library_panel_open = layout.library_panel_open;
    data.right_panel_open = layout.right_panel_open;
    data.screen.clone_from(&layout.screen);
    data.collapsed_channels
        .clone_from(&layout.collapsed_channels);
    data.dome_preview_open = layout.dome_preview_open;
    data.dome_mode_active = layout.dome_mode_active;
    data.dome_preset = layout.dome_preset;
    data.dome_geometry = layout.dome_geometry;
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn runner() -> UIRunner {
        UIRunner::new(crate::app::AppConfig::parse_from(["varda", "--headless"]))
    }

    #[test]
    fn interaction_has_a_deadline_even_without_an_engine_wakeup() {
        assert_eq!(interaction_wait(false, None), None);
        assert_eq!(interaction_wait(true, None), Some(Duration::ZERO));
        assert_eq!(
            interaction_wait(true, Some(Duration::from_millis(30))),
            Some(Duration::ZERO)
        );
        assert_eq!(
            interaction_wait(true, Some(Duration::from_millis(10))),
            Some(Duration::from_micros(6_667))
        );
    }

    #[test]
    fn local_navigation_updates_a_retained_snapshot_without_changing_engine_values() {
        let mut data = UIData::test_fixture();
        let volume = data.channels[0].opacity;
        let mut layout = UILayoutState::default();
        let mut actions = UIActions::new();
        actions.session.select_channel = Some(1);
        actions.session.toggle_right_panel = true;
        actions.session.toggle_library_panel = true;
        layout.apply_selections(&actions);
        update_layout(&mut data, &layout);
        assert_eq!(data.selected_channel, Some(1));
        assert!(!data.right_panel_open);
        assert!(!data.library_panel_open);
        assert_eq!(data.channels[0].opacity, volume);
    }

    #[test]
    fn queued_removal_keeps_the_displayed_uuid_not_a_later_position() {
        let mut runner = runner();
        let data = UIData::test_fixture();
        let uuid = data.channels[0].uuid.clone();
        let mut actions = UIActions::new();
        actions.session.remove_channel = Some(data.channels[0].ch_idx);
        runner.queue_ui_actions(actions, &data);
        let actions = runner.stashed_actions.pop_front().unwrap();
        assert!(actions.session.remove_channel.is_none());
        assert!(matches!(&actions.commands[0],
            crate::engine::EngineCommand::RemoveChannel { channel_uuid } if *channel_uuid == uuid));
    }

    #[test]
    fn accepted_engine_actions_remain_in_order_across_busy_frames() {
        let mut runner = runner();
        let data = UIData::test_fixture();
        for _ in 0..MAX_PENDING_FRAMES {
            let mut actions = UIActions::new();
            actions
                .commands
                .push(crate::engine::EngineCommand::AddChannel);
            runner.queue_ui_actions(actions, &data);
        }
        assert_eq!(runner.stashed_actions.len(), MAX_PENDING_FRAMES);
        assert!(runner.stashed_actions.iter().all(|actions| {
            matches!(
                actions.commands.as_slice(),
                [crate::engine::EngineCommand::AddChannel]
            )
        }));
    }

    #[test]
    fn deferred_engine_edits_are_applied_once_and_in_order() {
        let gpu = crate::renderer::GpuContext::new_headless().expect("a GPU");
        let config = crate::testing::headless_config();
        let mut runner = UIRunner::new(config.clone());
        runner.egui_renderer = Some(egui_wgpu::Renderer::new(
            &gpu.device,
            wgpu::TextureFormat::Rgba8Unorm,
            egui_wgpu::RendererOptions::default(),
        ));
        runner.varda = Some(Box::new(crate::app::VardaApp::new(gpu, &config).unwrap()));
        runner.frame_order = crate::usecases::ui::state::ChannelOrder::of(
            runner.varda.as_ref().unwrap().mixer_ref().channels(),
        );
        let data = UIData::test_fixture();
        for value in [0.2, 0.8] {
            let mut actions = UIActions::new();
            actions
                .commands
                .push(crate::engine::EngineCommand::SetCrossfader(value));
            runner.queue_ui_actions(actions, &data);
        }
        runner.drain_ui_actions();
        assert!(runner.stashed_actions.is_empty());
        assert_eq!(runner.varda.as_ref().unwrap().mixer_ref().crossfader(), 0.8);
        runner.drain_ui_actions();
        assert_eq!(runner.varda.as_ref().unwrap().mixer_ref().crossfader(), 0.8);
    }

    #[test]
    fn busy_engine_does_not_hold_up_a_cached_ui_frame() {
        use super::super::engine_thread::EngineThread;
        use crate::{app::VardaApp, renderer::GpuContext};
        let gpu = GpuContext::new_headless().expect("GPU required for busy-engine regression");
        let config = crate::testing::headless_config();
        let app = Box::new(VardaApp::new(gpu.clone(), &config).unwrap());
        let mut runner = UIRunner::new(config);
        runner.engine = Some(EngineThread::start(app, gpu, || {}));
        // Hold the actual baton: the engine cannot make it available until
        // the test returns it, independent of GPU load or timing sleeps.
        let app = runner.engine.as_ref().unwrap().baton().take().unwrap();
        runner.cached_ui_data = Some(UIData::test_fixture());
        let start = std::time::Instant::now();
        let legacy = runner.with_engine("legacy admission baseline", |_| panic!("engine is held"));
        let legacy_wait = start.elapsed();
        assert!(legacy.is_none());
        let start = std::time::Instant::now();
        let fresh = runner.with_ui_engine("responsiveness test", |_| panic!("engine is held"));
        let waited = start.elapsed();
        assert!(fresh.is_none());
        let mut data = runner.cached_ui_data.take().unwrap();
        runner.layout.right_panel_open = false;
        update_layout(&mut data, &runner.layout);
        assert!(!data.right_panel_open);
        runner.engine.as_ref().unwrap().baton().put(app);
        drop(runner.engine.take());
        eprintln!("busy engine: legacy admission {legacy_wait:?}; cached UI admission {waited:?}");
        assert!(
            waited < Duration::from_millis(50),
            "UI admission waited {waited:?}"
        );
    }

    /// The operator's edit reaches an engine that is behind on its frames.
    ///
    /// Soak test, 6 December 2026: with the engine busy, a switcher CUT was
    /// laid out and clicked, then sat behind up to 32 pending frames for
    /// 0.5–3 s (reproduced on a software-rendered desktop), because the
    /// control window only took the engine when it happened to be free, and
    /// an engine taking frame after frame is free only between them, for
    /// microseconds. Here a thread holds the engine 30 ms at a time and takes
    /// it back at once, as the engine thread does when it is late. Each pass
    /// is one control-window frame's attempt to apply what was done.
    #[test]
    fn an_edit_reaches_a_busy_engine_within_a_few_frames() {
        use super::super::engine_thread::{EngineThread, YIELD_PATIENCE};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let gpu = crate::renderer::GpuContext::new_headless().expect("GPU required");
        let config = crate::testing::headless_config();
        let app = Box::new(crate::app::VardaApp::new(gpu.clone(), &config).unwrap());
        let mut runner = UIRunner::new(config);
        runner.egui_renderer = Some(egui_wgpu::Renderer::new(
            &gpu.device,
            wgpu::TextureFormat::Rgba8Unorm,
            egui_wgpu::RendererOptions::default(),
        ));
        runner.frame_order =
            crate::usecases::ui::state::ChannelOrder::of(app.mixer_ref().channels());
        runner.engine = Some(EngineThread::start(app, gpu, || {}));
        let baton = runner.engine.as_ref().unwrap().shared_baton();
        let stop = Arc::new(AtomicBool::new(false));
        let frames_held = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let busy = {
            let (baton, stop, held) = (
                Arc::clone(&baton),
                Arc::clone(&stop),
                Arc::clone(&frames_held),
            );
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let Some(app) = baton.take() else { break };
                    held.fetch_add(1, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(30));
                    baton.put_and_yield(app, YIELD_PATIENCE);
                }
            })
        };
        // Busy from here on: the thread has had the engine at least once.
        while frames_held.load(Ordering::Relaxed) < 2 {
            std::thread::sleep(Duration::from_millis(1));
        }

        // Only looking: no edit queued, so no wait for the busy engine.
        assert_eq!(runner.ui_engine_patience(), Duration::ZERO);

        // Five edits, one after another, as an operator's clicks. Trying the
        // engine only when it was free, most were still waiting after 15
        // frames (49–75 frames for the five, here); waiting while one is
        // queued takes about one frame each.
        let data = UIData::test_fixture();
        let mut frames = Vec::new();
        for value in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let mut actions = UIActions::new();
            actions
                .commands
                .push(crate::engine::EngineCommand::SetCrossfader(value));
            runner.queue_ui_actions(actions, &data);
            assert_eq!(runner.ui_engine_patience(), UI_EDIT_PATIENCE);
            let mut tries = 0;
            while !runner.stashed_actions.is_empty() && tries < 15 {
                tries += 1;
                runner.with_ui_engine("applying what was done", UIRunner::drain_ui_actions);
                std::thread::sleep(Duration::from_millis(16));
            }
            frames.push(runner.stashed_actions.is_empty().then_some(tries));
            runner.stashed_actions.clear();
        }
        stop.store(true, Ordering::Relaxed);
        busy.join().unwrap();
        let mut engine = runner.engine.take().unwrap();
        let app = loop {
            engine = match engine.try_stop() {
                Ok(app) => break app.expect("the engine back"),
                Err(engine) => engine,
            };
            std::thread::sleep(Duration::from_millis(1));
        };
        let crossfader = app.mixer_ref().crossfader();
        let total: u32 = frames.iter().map(|n| n.unwrap_or(15)).sum();
        assert!(
            frames.iter().all(Option::is_some) && total <= 12,
            "frames each edit waited for the engine: {frames:?}"
        );
        assert!((crossfader - 0.9).abs() < 1e-6, "applied: {crossfader}");
    }

    /// The nonblocking view-model borrow can fail while rendered pictures are
    /// already available. Main and Preview must still consume those pictures,
    /// with no wait for the engine and no duplicate copy for a repeated frame.
    #[test]
    fn monitor_pictures_advance_while_the_engine_is_unavailable() {
        use super::super::{engine_thread::EngineThread, monitor_frames, preview::PreviewEncoder};
        let gpu = crate::renderer::GpuContext::new_headless().expect("GPU required");
        let config = crate::testing::headless_config();
        let app = Box::new(crate::app::VardaApp::new(gpu.clone(), &config).unwrap());
        let mut runner = UIRunner::new(config);
        runner.gpu = Some(gpu.clone());
        runner.egui_renderer = Some(egui_wgpu::Renderer::new(
            &gpu.device,
            wgpu::TextureFormat::Rgba8Unorm,
            egui_wgpu::RendererOptions::default(),
        ));
        runner.engine = Some(EngineThread::start(app, gpu.clone(), || {}));
        // Keep the actual engine unavailable throughout every UI pick.
        let app = runner.engine.as_ref().unwrap().baton().take().unwrap();
        assert!(runner.varda.is_none());
        let share = runner.engine.as_ref().unwrap().monitors().clone();
        let mut data = UIData::test_fixture();
        let channel = data.channels[0].uuid.clone();
        runner.layout.selected_deck = None;
        runner.layout.selected_channel = Some(data.channels[0].ch_idx);
        runner.preview_monitor_shown = true;
        let thumbnail = egui::TextureId::User(12345);
        runner.main_output_texture = Some(thumbnail);
        runner
            .channel_preview_textures
            .insert(data.channels[0].ch_idx, thumbnail);
        runner.drawn_px.insert(thumbnail, [16, 16]);
        {
            let mut shared = monitor_frames::lock(&share);
            shared.wants = [
                Some(monitor_frames::Want {
                    channel: None,
                    drawn: Some([16, 16]),
                }),
                Some(monitor_frames::Want {
                    channel: Some(channel),
                    drawn: Some([16, 16]),
                }),
            ];
        }
        let encoder = PreviewEncoder::new(&gpu.device);
        let source = gpu.create_compositing_texture(16, 16);
        let view = source.create_view(&wgpu::TextureViewDescriptor::default());
        for expected in 1..=4 {
            monitor_frames::capture(&share, &encoder, &gpu, |_| Some((&view, 16, 16)));
            runner.pick_monitor_frames(&mut data);
            assert_ne!(data.main_output_texture, Some(thumbnail));
            assert!(data.preview_monitor_texture.is_some());
            let stats = runner.monitor_picker.stats();
            assert_eq!(stats.main.shown, expected);
            assert_eq!(stats.preview.shown, expected);
            assert_eq!(stats.main.same_as_last, 0);
            assert_eq!(stats.preview.skipped, 0);
            // Each copy, made outside the lock, gave its slot back.
            for frames in monitor_frames::lock(&share).frames.iter().flatten() {
                assert_eq!(frames.reading, None, "a slot left marked read");
            }
            // Both monitor textures remain visible in subsequent UI frames.
            for id in runner.monitor_picked.iter().flatten() {
                runner.drawn_px.insert(*id, [16, 16]);
            }
        }
        let submits = gpu.submits.peek();
        runner.pick_monitor_frames(&mut data);
        assert_eq!(
            gpu.submits.peek(),
            submits,
            "repeated pictures need no GPU copy"
        );
        assert_eq!(runner.monitor_picker.stats().main.same_as_last, 1);
        // A retained model must not keep showing the previous selection.
        runner.layout.selected_channel = None;
        runner.pick_monitor_frames(&mut data);
        assert!(data.preview_monitor_texture.is_none());
        runner.layout.selected_channel = Some(data.channels[0].ch_idx);
        data.channels[0].uuid = "new-source".into();
        runner.pick_monitor_frames(&mut data);
        assert!(
            data.preview_monitor_texture.is_none(),
            "old source is not the new cue"
        );
        monitor_frames::capture(&share, &encoder, &gpu, |_| Some((&view, 16, 16)));
        runner.pick_monitor_frames(&mut data);
        assert!(data.preview_monitor_texture.is_some());
        assert_eq!(
            monitor_frames::lock(&share).frames[monitor_frames::PREVIEW]
                .as_ref()
                .unwrap()
                .source
                .as_deref(),
            Some("new-source")
        );
        assert!(runner.varda.is_none());
        runner.engine.as_ref().unwrap().baton().put(app);
        drop(runner.engine.take());
    }
}
