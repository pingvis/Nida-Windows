//! Keeping what is on air at its rate when the GPU's memory runs short.
//!
//! Two things went wrong at the VRAM limit in the soak of 6 December 2026
//! (`docs/qualification/gpu-memory-2026-12-06.md`): a show taken 1080p → 4K
//! → 1080p kept its 4K-era memory and ran at 15–25 fps, and 30 inputs at 4K
//! ran at 8–13 fps with nothing to say why. The first is the allocator's
//! (see `renderer::context::SUBALLOCATED_BLOCK_MAX`). For the second, this
//! watches what the OS lets Nida keep in the GPU's own memory and, while it
//! is all but used:
//!
//! - holds every off-air tile (see `Mixer::hold_tiles`), so only what is on
//!   air, cued or tapped is drawn and the rest can be left in system memory;
//! - tells the operator, once, what is happening and what would help.
//!
//! A change of size the card cannot hold is said as it is made.

use std::time::{Duration, Instant};

use super::VardaApp;

/// The share of its GPU memory budget at which Nida is short of it: the OS
/// starts keeping what Nida draws with in system memory at the budget, and
/// a few percent short of it is where the next input or effect tips it.
const SHORT: f64 = 0.95;
/// Back below this share, the tiles are drawn again.
const ENOUGH: f64 = 0.85;
/// Tiles held stay held at least this long, so a show on the edge does not
/// draw and hold them by turns.
const HOLD_AT_LEAST: Duration = Duration::from_secs(10);
/// A change of size whose full-frame targets alone come to more than this
/// share of the budget is said to be too big for the card.
const SIZE_WARNING: f64 = 0.8;
/// How long after a change of size the memory is logged again: the old
/// targets are given back once the GPU has finished the frames that used them.
const SETTLED: Duration = Duration::from_secs(3);

/// What the app keeps of watching the GPU's memory.
#[derive(Debug, Default)]
pub(crate) struct GpuMemoryWatch {
    /// Since when the memory has been short and the tiles held.
    short_since: Option<Instant>,
    /// When to log the allocator again after a change of size, and why.
    log_at: Option<(Instant, String)>,
}

/// What `share` of the budget used, `since` it was short (if it was) and
/// `now`, says to do: `Some(true)` hold the tiles, `Some(false)` draw them
/// again, `None` leave them as they are.
pub(crate) fn tiles_verdict(share: f64, since: Option<Instant>, now: Instant) -> Option<bool> {
    match since {
        None if share >= SHORT => Some(true),
        Some(since) if share < ENOUGH && now.saturating_duration_since(since) >= HOLD_AT_LEAST => {
            Some(false)
        }
        _ => None,
    }
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

impl VardaApp {
    /// Hold off-air tiles while the GPU's memory is short, and say so;
    /// draw them again once it is not. Every frame: it only compares the
    /// system monitor's latest figures, read on its own thread.
    pub(crate) fn watch_gpu_memory(&mut self) {
        let now = Instant::now();
        if let Some((at, why)) = &self.frame_stats.gpu_memory.log_at {
            if now >= *at {
                let why = why.clone();
                self.frame_stats.gpu_memory.log_at = None;
                self.log_gpu_memory(&why);
            }
        }
        // Kept in step every frame: a mixer made anew (a workspace loaded)
        // starts with nothing held.
        let short = self.frame_stats.gpu_memory.short_since.is_some();
        if self.mixer.tiles_held() != short {
            self.mixer.hold_tiles(short);
        }
        let Some(memory) = self.frame_stats.system_monitor.gpu_memory() else {
            return;
        };
        let since = self.frame_stats.gpu_memory.short_since;
        match tiles_verdict(memory.share(), since, now) {
            Some(true) => {
                self.frame_stats.gpu_memory.short_since = Some(now);
                self.mixer.hold_tiles(true);
                log::warn!(
                    "[GPU MEMORY] short: {:.2} of {:.2} GB used ({} full-frame targets at {}×{}); off-air tiles held",
                    gb(memory.used),
                    gb(memory.budget),
                    self.mixer.full_frame_targets(),
                    self.render_width,
                    self.render_height,
                );
                self.log_gpu_memory("short");
                self.session.notifications.warn(format!(
                    "GPU memory full ({:.1} of {:.1} GB). Input previews paused to keep Program smooth. \
                     Lower the resolution or remove inputs you do not need.",
                    gb(memory.used),
                    gb(memory.budget),
                ));
            }
            Some(false) => {
                self.frame_stats.gpu_memory.short_since = None;
                self.mixer.hold_tiles(false);
                log::info!(
                    "[GPU MEMORY] enough again: {:.2} of {:.2} GB used; off-air tiles drawn",
                    gb(memory.used),
                    gb(memory.budget),
                );
                self.session
                    .notifications
                    .info("GPU memory is enough again: input previews resumed");
            }
            None => {}
        }
    }

    /// Say, as a size is chosen, when its full-frame targets alone come
    /// near what the GPU gives Nida, and log the memory once the old
    /// targets are given back.
    pub(crate) fn warn_if_size_overfills_gpu(&mut self, width: u32, height: u32) {
        self.frame_stats.gpu_memory.log_at = Some((
            Instant::now() + SETTLED,
            format!("settled at {width}×{height}"),
        ));
        let Some(memory) = self.frame_stats.system_monitor.gpu_memory() else {
            return;
        };
        let bytes_per_pixel = u64::from(
            crate::renderer::context::COLOR_PATH_FORMAT
                .block_copy_size(None)
                .unwrap_or(8),
        );
        let targets = self.mixer.full_frame_targets() as u64;
        let need = targets * u64::from(width) * u64::from(height) * bytes_per_pixel;
        log::info!(
            "[GPU MEMORY] {width}×{height}: {targets} full-frame targets need {:.2} GB; budget {:.2} GB, {:.2} GB used",
            gb(need),
            gb(memory.budget),
            gb(memory.used),
        );
        if need as f64 > memory.budget as f64 * SIZE_WARNING {
            let inputs = self.mixer.channels().len();
            self.session.notifications.warn(format!(
                "⚠ {width}×{height} with {inputs} inputs needs about {:.1} GB of GPU memory for its \
                 pictures alone, and this GPU has {:.1} GB for Nida. Expect dropped frames: lower the \
                 resolution or remove inputs you do not need.",
                gb(need),
                gb(memory.budget),
            ));
        }
    }

    /// Log what the GPU allocator holds: what is in use, and what it has
    /// reserved from the driver. Reserved far above in use means heaps kept
    /// for a few small textures — what a resize left behind before
    /// `SUBALLOCATED_BLOCK_MAX`. Absent where the backend keeps no account.
    pub(crate) fn log_gpu_memory(&self, why: &str) {
        let Some(report) = self.context.device.generate_allocator_report() else {
            return;
        };
        let budget = self
            .frame_stats
            .system_monitor
            .gpu_memory()
            .map_or_else(String::new, |m| {
                format!("; OS: {:.2} of {:.2} GB used", gb(m.used), gb(m.budget))
            });
        log::info!(
            "[GPU MEMORY] {why}: {:.2} GB in use, {:.2} GB reserved in {} blocks{budget}",
            gb(report.total_allocated_bytes),
            gb(report.total_reserved_bytes),
            report.blocks.len(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_held_once_the_budget_is_all_but_used() {
        let now = Instant::now();
        assert_eq!(tiles_verdict(0.5, None, now), None);
        assert_eq!(tiles_verdict(0.94, None, now), None);
        assert_eq!(tiles_verdict(0.95, None, now), Some(true));
        assert_eq!(tiles_verdict(1.4, None, now), Some(true));
    }

    #[test]
    fn held_tiles_are_drawn_again_only_with_room_and_after_a_while() {
        let since = Instant::now();
        // Still short, or only just under: held.
        assert_eq!(
            tiles_verdict(0.99, Some(since), since + HOLD_AT_LEAST),
            None
        );
        assert_eq!(tiles_verdict(0.9, Some(since), since + HOLD_AT_LEAST), None);
        // Room again, but too soon: held, so the edge does not flicker.
        assert_eq!(
            tiles_verdict(0.5, Some(since), since + Duration::from_secs(2)),
            None
        );
        // Room, and long enough.
        assert_eq!(
            tiles_verdict(0.5, Some(since), since + HOLD_AT_LEAST),
            Some(false)
        );
    }
}
