# Review and test pass: fork commits of December 3–6, 2026

Reviewed revision: `main` at `0e7559b` (pulled 2026-12-06 11:05 UTC, matches origin).
Scope: the fork's own commits since the December upstream merge (`9f07c07`, `6a917d3`,
`53cabb7`, `7d3750f`, `8282f89`, `2c388ed`, `e45c5e1`, `a004293`, `aee141c`, `0e7559b`).
The upstream merge `2008918` was reviewed separately. Only the merge's test and
lint results are recorded here.

Classification: **experimental**. Nothing here qualifies a build as show-ready.
The review itself changed no code. Findings 1–4 were fixed afterwards on
`claude/project-thread-aoc8qg`, which is based on PR 15 (see "Follow-up fixes" at the end).

## Findings, most severe first

### 1. A wedged camera enumeration silently disables all camera rediscovery (medium)
`src/internal/camera/discovery.rs:18` (`Discovery::start`), `src/internal/camera/mod.rs` (`request_scan`).
Only one scan may run, and nothing times it out. If a Media Foundation enumeration or a
format probe never returns, `start` returns `Ok(false)` for the rest of the session. A
reconnecting camera then never comes back, and the manual Rescan does nothing. Nothing is
logged. This is the incident's failure class (USB capture rediscovery), now silent instead of stalling.
Suggest: log when a scan has been outstanding for more than a few seconds, show the operator a
warning, and allow a replacement worker after a timeout (abandoning the stuck one).

### 2. The monitor picker submits GPU work while holding the lock the engine needs (medium, not observed)
`src/usecases/ui/runner/mod.rs:1655-1693`, `src/usecases/ui/runner/monitor_frames.rs` (`Picker::pick`, `capture`).
`pick_monitor_frames` holds the shared monitor mutex across `gpu.submit` of its copy. The
engine thread's `capture` needs that mutex twice per frame. If a UI-thread submit waits on the
wgpu submission lock, for example behind the slow DX12 present documented in
`docs/windows-dx12-preview-submit-stall.md`, the show thread waits too. That reintroduces the
UI-to-engine coupling that `e45c5e1` set out to remove. There is no deadlock cycle (checked), only
added latency. Holding the lock is what makes slot reuse safe, so a fix needs a slot reservation
or fence rather than simply moving the submit out.

### 3. Known cameras are never re-probed for formats (medium-low)
`src/internal/camera/mod.rs` `request_scan` (`kept = self.devices.clone()`), `find_devices` (`in_use = kept.iter().find(..)`).
Before `7d3750f`, only *active* cameras kept cached formats. Now every listed device does. A device
whose modes change while it stays plugged in (ATEM video standard change, capture card input
change) keeps its stale format list until it drops out of enumeration or Nida restarts. This is
intentional per `docs/windows-camera-discovery.md`, but that doc does not mention this cost.
Suggest: keep formats only for active or opening devices, and serialise probe vs open per device.

### 4. Clippy gate is red on main (medium, process)
`cargo clippy --all-targets --no-default-features --features screen-capture,windows-browser -- -D warnings` fails with 5 errors:
- `src/internal/video/mod.rs:1753` `woke` too similar to `wake` (from `2c388ed`)
- `src/usecases/ui/panels/dock.rs:87` match arms with identical bodies: `Pane::Playlist` duplicates the arm above (from `9f07c07`)
- `src/usecases/ui/panels/transport.rs:9` unused import `PlaylistItem` (merge; related to the lost playlist transport)
- `src/internal/still.rs:71` deprecated `fetch_update` (merge/toolchain)
- `src/usecases/ui/runner/vsync.rs:245` unused method `is` (merge)

Several commits were `[skip ci]`, so CI never reported this. `cargo fmt --check` is clean.

### 5. Camera rational rates collapse to integers (low-medium)
`vendor/nokhwa-bindings-windows/src/lib.rs` `frame_rate_from_ratio`, enumeration (~603) and `set_format` (~1053).
The fix lets 30000/1001 and 60000/1001 devices open (confirmed by the ATEM capture). But 29.97 and
30, and 59.94 and 60, become the same integer. On a device that offers both, the first-enumerated
media type wins and the operator cannot choose. Each media type also contributes its RANGE_MAX,
current and RANGE_MIN rates as separate formats. Picking a RANGE_MIN entry opens the type at its
default rate while Nida reports the minimum rate. That last part was already in upstream, but it is
now reachable for rational devices too.

### 6. Camera Rescan API returns before scanning (low)
`src/app/commands.rs:2228`, `src/usecases/api/routes/system.rs:339`.
`POST /api/devices/cameras/scan` used to finish scanning before replying. It now replies OK at once,
so a client that reads devices right afterwards gets the old list. Document it or return a scan token.

### 7. Preview cue resolved from a possibly stale view model (low)
`src/usecases/ui/runner/mod.rs:1646-1651`.
The cued channel's UUID now comes from the retained `UIData` by `ch_idx`. While the engine is busy
after a channel add, remove or reorder, the Preview monitor can capture the wrong input for a few
frames. Program is unaffected.

### 8. Pinned playlist panel can act on a different playlist than shown (low)
`src/usecases/ui/panels/playlist.rs` `render_panel`.
If the selected playlist deck disappears, the selection silently falls back to the first
playlist (`unwrap_or(0)`). The combo's closed label shows only the channel name, which is
ambiguous when a channel has two playlist inputs. Transport buttons then drive that playlist.

### 9. Split DX12 present: failure surfaces as a silent frozen preview (low, opt-in only)
`vendor/wgpu-hal/src/dx12/mod.rs` `present_after_prepare`, runner acquire at `src/usecases/ui/runner/mod.rs:2665`.
The state machine and lock ordering look sound, and it stays behind
`NIDA_TEST_DX12_PRESENT_OUTSIDE_SUBMIT_LOCK`. A deferred Present failure is returned at the next
acquire. The runner only recovers `Outdated` and otherwise logs at debug level and skips the frame.
Resize, minimize and device-loss are still untested, as its doc says.

### 10. Decode clock not applied to HAP; open qualification items (low)
`src/internal/video/mod.rs` `hap_decode_thread` still uses the old schedule. The `DecodeClock`
fix for the extra immediate decode after a timer wake is correct for the FFmpeg path (unit tests
pass). `docs/hybrid-video-pacing.md` still lists readiness and 4x-speed reconciliation as open.

### 11. FFmpeg build input is unpinned (low, supply chain)
`scripts/ci/windows-package.psm1` `Resolve-WindowsFfmpegAsset` takes the newest 9.x from BtbN's
rolling `latest`. Two release builds a day apart can link different FFmpeg minors. The local SDK
here is 9.0 while installers ship 9.1 DLLs. `vendor/ffmpeg-sys-next/NIDA-PATCH.md` says only
`hwcontext_wrapper.h` changed, but `build.rs` also changed (enum availability export).

## Test results (RTX 3060 Ti desktop, NVIDIA desktop driver, Windows 11)

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | clean |
| clippy, Windows feature set, `-D warnings` | **fails**, 5 errors (see 4) |
| `cargo test --lib`, `--test-threads=1` | 4998 passed, **8 failed**, 31 ignored, 1199 s |
| `cargo test --test ui_integration` | 90 passed |
| `scripts/ci/test-windows-package-helpers.ps1` | pass |
| Video-add harness, windowed direct | pass: 59.99 engine fps, 0 Main skips, add→playback 390 ms, GPU-resident hardware decode |
| Video-add harness, windowed split present | pass: 59.99 engine fps, 2 Main skips, 269 ms |
| Video-add harness, headless | pass: 60.07 engine fps, 334 ms |

Failing unit tests. All are in merge/upstream areas, none in the Dec 3–6 feature code. The
Nov 21 full run passed all 4605, so these are new since the merge:
- `usecases::ui::panels::monitors::tests::a_playlists_current_clip_has_a_playhead_and_transport` (lost playlist transport, as the merge review found)
- `internal::renderer::blit::tests::cached_blits_share_only_immutable_resources` and `..._separate_devices_formats_and_blend_states`: alpha stays 1.0 instead of the instance opacity on Windows. Triage whether blit opacity is broken on this path.
- `internal::scene::tests::a_live_source_keeps_how_its_picture_is_fitted`: Html source now serialises fps/width/height (fork browser persistence vs upstream expectation)
- `app::workspace::tests::a_saved_ltc_patch_is_restored_against_the_interface_of_that_name`, `app::workspace::tests::midi_mappings_of_a_controller_not_plugged_in_stay_the_shows`: possibly sensitive to devices present on this PC; needs triage
- `app::tests::an_effect_the_gpu_will_not_have_says_what_the_gpu_said`: the DX12 compiler accepts the shader that the test expects to be refused
- `app::stills::tests::only_a_whole_path_stands_in_for_downloads`: macOS-style `/Volumes` path expectation on Windows

**Parallel test hang.** With the default or 3–4 test threads, `app::commands::tests` froze about 1
run in 3 to 8. A WinDbg stack dump showed every stuck thread waiting on SRW locks inside
`nvwgf2umx.dll`. One test was dropping a D3D12 device in `request_adapter` while others and
effect-loader threads created pipeline state, with the D3D12 debug layer on. This is a driver
deadlock between several devices in one test process. The app uses one device in release, so it
is test-only. CI already runs GPU tests with `--test-threads=1`. Locally, run serially or share
one device across tests.

Harness limits. Runs used an isolated port (18127), a scratch one-channel template and a
synthetic 12 s 1080p60 H.264 clip (testsrc2), with 8 s warmup and 12 s sampling. This desktop
does not reproduce the laptop's WhisperMode slow present, so these runs do not re-verify the
split-present benefit. Physical scanout, streaming, recording and full shows were not measured.
Binary: `target/review-0e7559b/release/varda.exe`, SHA-256
`5F2E0836021EC8E9EA34E4177C27A344912721F93397C6851405744749E9220B`.

## Follow-up fixes (branch `claude/project-thread-aoc8qg`, on top of PR 15)

| Finding | Fix |
| --- | --- |
| 1. Hung camera scan | A scan outstanding for 15 s is reported once to the operator and a replacement worker may start, at most twice; a third hung worker is kept and the operator is told cameras will not be found until restart (`discovery.rs` `stalled`, `CameraManager::check_discovery_stall`). |
| 2. Picker lock | The window chooses its frame under the monitor lock, marks the slot `reading`, and submits the copy with the lock released. The engine skips a capture into a slot being read instead of waiting (`monitor_frames.rs` `Picker::plan`/`copy`, `done_reading`). |
| 3. Stale camera formats | Only capturing/starting cameras keep cached formats; idle ones are re-read. A camera that starts mid-scan, or whose formats could not be read, keeps its listed formats (`CameraManager::keep_known_formats`). |
| 4. Clippy | PR 15 cleared the library errors. This branch clears the ~40 remaining test-target errors (new 1.99 `assert_is_empty` lint, `similar_names` in the discovery tests, `default_trait_access`, `semicolon_if_nothing_returned`). |

New regressions: `a_driver_that_never_returns_is_reported_and_replaced_a_bounded_number_of_times`,
`a_scan_that_finishes_in_time_is_never_reported`, `a_stuck_scan_is_reported_once`,
`a_background_listing_refreshes_idle_formats_and_keeps_busy_ones`,
`the_engine_skips_a_slot_the_window_is_still_copying_and_never_waits`,
`done_reading_only_clears_the_ring_it_marked`, and a read-mark check in
`monitor_pictures_advance_while_the_engine_is_unavailable`.

Results on the branch: clippy `--all-targets -D warnings` clean, fmt clean, lib tests
(serial) 5010 passed / 7 failed / 31 ignored (the same 7 merge-area failures listed above;
the playlist test is fixed by PR 15), UI integration 90 passed. Video-add harness on the
optimized branch build (SHA-256 `F602B7893F6A0F3B8D51B3A986E7C41E8BE85EF73686848F75E05315223DDA38`):
windowed direct 59.94 fps, 0 Main skips; windowed split 60.37 fps, 0 skips; headless 59.64 fps.
All GPU-resident, same limits as above. Not yet exercised: a real hung camera driver and a
real slow-present stall on the laptop.

### Remaining merge-area test failures

Each of the 7 failures above was triaged. Three hid real bugs:

| Test | Cause | Fix |
| --- | --- | --- |
| `cached_blits_share_only_immutable_resources`, `cached_blits_separate_devices_formats_and_blend_states` | Real: since the merge, `blit_columns_through` skipped writing a cached blit's params when it had no column part, so a reused blit drew with the previous opacity | Params are written again whenever a part or coded value is given (`blit.rs`) |
| `midi_mappings_of_a_controller_not_plugged_in_stay_the_shows` | Real: mappings of an unplugged controller were written twice per save (once from the store's waiting list, once from the loaded file) and grew on every open and save | The file's entries are added only for controls the store does not hold (`midi_config_for_save`) |
| `a_saved_ltc_patch_is_restored_against_the_interface_of_that_name` | Real, Windows only: cpal 0.17 names WASAPI endpoints by their bare description, so every microphone was "Microphone" and every output "Speakers". Saved LTC patches, audio bands, output routing and the DeckLink sync probe matched the first device of that name | Sound devices are named by the endpoint's friendly name ("Microphone (USB Audio CODEC)"), the name shows saved before 0.17 hold (`audio::device_label`) |
| `a_live_source_keeps_how_its_picture_is_fitted` | The fork's browser size and rate were always written, so an older show's Html source saved back changed | Width/height are written only when set, fps only when not the default 30 |
| `an_effect_the_gpu_will_not_have_says_what_the_gpu_said` | Test predates the fork's background effect loading: the command is accepted and the GPU's refusal arrives when the build finishes | Test now waits for the refusal notice, checks the GPU's message, that the effect is marked failed, and that no device fault is left |
| `only_a_whole_path_stands_in_for_downloads` | Test used a macOS absolute path, which is relative on Windows | Test uses a drive path on Windows and checks a drive-relative `\Stills` is refused |

Regression added: `a_sound_device_is_named_by_its_friendly_name_on_windows`.
Not verified on hardware: a show with two identical USB interfaces; output routing
by name on the operator's rig after the rename (shows saved by builds using cpal 0.17
hold the bare names and need their device re-picked once).

Results after these fixes (merged with `main` at `fe99f72`, PR 15): lib tests (serial)
5018 passed / 0 failed / 31 ignored, UI integration 90 passed, clippy `--all-targets -D warnings`
clean, fmt clean. The full lib run predates the saved-name fallback (`saved_device_at`); the
audio, timecode and MIDI tests (757) were run again after it and pass. The DeckLink sync probe
matches a box to its sound device by exact name, which a Windows endpoint name
("Line In (…)") does not meet with either naming; this is unchanged and untested on hardware.
Classification stays **experimental**.
