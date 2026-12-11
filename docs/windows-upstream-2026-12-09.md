# December 9 upstream integration

This source integration starts at Windows main `5695c545fd7e31aef8e26098767d9dec792ba4ee` and imports upstream main `39123db9615b2c4927e1695b4e07698b91cc0949`. The previous import and common ancestor are `2cbf8185c5faf0476b25ceed16c7dfc3b764a839`. The upstream delta is one commit. The latest published tag and the package version are both 0.9.9.

| Area | Integration decision | Evidence required before changing the retained Windows behavior |
| --- | --- | --- |
| File video | Adopt the shared colour helper. Retain the current file decoder, seek generations, D3D12 fence waits and three-slot pool. | Distinct-frame playback and pool/fallback checks on Windows. |
| Streams and RTSP | Use upstream packet timing and 10-bit plane delivery. Feed it the Windows hardware decoder’s reused download frame. Keep a handle to each Windows stream child for bounded quit cleanup. | Local receive/send, fallback, reconnect and quit tests. |
| Cameras and DeckLink | Adopt v210 plane handling with the Windows SDK’s native capability type, mode conversions and 8-bit fallback. Retain the background discovery path. | Physical device capture, format changes and missing-device recovery. |
| Preview and output | Adopt upstream queue-completion and presentation gating, timing diagnostics and output-cover controls. Retain independent preview consumption, Windows browser input and the gated DX12 diagnostic path. | Held-engine preview test, repeated optimized delivery comparisons and physical presentation evidence. |
| Effects and green screen | Integrate the key’s sampling and preview with background effect builds and the existing colour picker. | Reference pixels, effect lifecycle and copied-show checks. |

The installed executable observed on this PC has SHA-256 `88C6C5024BC533B78C11467C9F2ADFE3CE8300AE35A6CA9B66D7E752AB66D913`. Its hash matches the earlier [installed-build record](qualification/lag-check-installed-2026-12-07.md), which identifies source `715c470`. That evidence is specific to the earlier build. The source rollback point for this integration is `5695c54`.

## Build and verification

Windows checks used Rust 1.99.1, the native MSVC toolchain, the FFmpeg 9 SDK and the existing native Windows AEC3 library. The test host's GPU was an RTX 3060 Ti with driver 621.47. Set `FFMPEG_DIR`, `LIBCLANG_PATH`, and `NIDA_AEC_LIB_DIR` in an x64 MSVC session, and put the directory containing the FFmpeg DLLs and `ffmpeg.exe` on `PATH`.

```powershell
cargo fmt --all -- --check
cargo check --locked --offline --no-default-features --features screen-capture,windows-browser --all-targets -j 2
cargo clippy --locked --offline --no-default-features --features screen-capture,windows-browser --all-targets -j 2 -- -D warnings
cargo test --locked --offline --no-default-features --features screen-capture,windows-browser --lib --no-run -j 2
```

Formatting and Windows all-target checking completed successfully. Clippy with `-D warnings` exited zero. Existing dependency warnings from the generated FFmpeg bindings and wgpu-hal build configuration were emitted.

### 10-bit HLS reference

The first debug test run at merge `b4dee26` failed the 10-bit HLS test on Windows. The test compared independently encoded 8-bit H.264 and 10-bit HEVC bars. At the sampled gray pixel, native 8-bit NV12 converted by swscale produced red code 186 (linear 0.49102). Independent software decode of the 10-bit bitstream gave limited-range BT.709 codes `716, 512, 512`. Their computed linear gray was 0.51367, matching the GPU's 0.51367. The CPU's 16-bit RGBA reference from the same 10-bit bitstream was 0.50926. Across the 21 sampled positions and three channels the largest difference between the decoded 10-bit YUV calculation and the 16-bit software reference was 0.00868. The separate NV12 reference differed by up to 0.02864. The reference samples were identical on software-decoded frames 1, 3 and 5.

Commit `cd2f3f6` compares the GPU picture to the software reference from the same HEVC stream. It keeps all 63 comparisons at the original 0.02 tolerance and checks that the 8-bit input still uses RGBA. The shader and stream implementation are the ones from the merge.

### Replay the regressions

The unit-test executable is the path printed by `cargo test --lib --no-run`.
Run each command serially from the integration checkout. Check for active
rendering, exporting or gaming before GPU cases. Use the executable's
absolute path and a verified 1080p60 H.264 fixture for the last command.

```powershell
& $testExe quit_terminates_the_registered_windows_child --test-threads=1
& $testExe internal::camera::blackmagic::tests --test-threads=1
& $testExe an_rtsp_address_is_live a_live_streams_line_at_the_connect a_live_stream_keeps_to_the_least_delay a_jump_in_the_streams_clock the_wait_to_retry_ends --test-threads=1
& $testExe internal::renderer::on_screen::tests --test-threads=1
& $testExe internal::video::frame_mailbox::tests internal::video::command_channel::tests internal::video::cadence::tests internal::video::frame_readiness::tests internal::video::gpu_pool::tests --test-threads=1
& $testExe internal::video::gpu_windows::tests --test-threads=1
& $testExe a_stream_decodes_on_the_media_engine a_streams_sound_comes_through --test-threads=1
& $testExe a_stream_waiting_for_its_sender_holds_up_no_other a_connection_gone_quiet_is_made_again --test-threads=1
& $testExe nidas_srt_output_reaches_an_srt_input --test-threads=1
& $testExe a_ten_bit_stream_keeps_its_bits_and_its_colours --test-threads=1
& $testExe internal::renderer::yuv_planes::tests --test-threads=1
& $testExe the_key_tab_ a_stroke_asked_for a_stroke_waited_for a_stroke_over_the_screen a_pick_of_the_screen_colour --test-threads=1
& $testExe usecases::ui::runner::monitor_frames::tests --test-threads=1
& $testExe internal::video::gpu_windows::tests::copy_completion_notification_rechecks_fence_and_reuses_event --exact --ignored --test-threads=1
$env:VARDA_VIDEO_BENCH_CLIP = (Resolve-Path $fixture).Path
$env:VARDA_REQUIRE_GPU_RESIDENT = '1'
& $testExe internal::video::gpu_windows::tests::gpu_resident_picture_seek_pool_and_fallback --exact --ignored --test-threads=1 --nocapture
```

The hardware file check used the continuous `h264-1080p60.mp4` fixture from
the [GPU-resident qualification](windows-gpu-resident-qualification.md)
(`1920x1080`, 60/1, 7,200 frames, 120 seconds, SHA-256
`4AA2A4B8F4001D7610C1B76CAEA6A758E8E6D15B3152027FC9866C4498E3F6AC`).

### December 11 test results

| Source | Debug test executable SHA-256 | Executed results |
| --- | --- | --- |
| `b4dee26` | `5F8C6079A6CDC3E50D5B6B2657585E3A76B4511596D5F764BEE96234DC1B94B7` | 65 passed, 1 failed, 3 ignored in the selected runs. The 10-bit HLS comparison failed as described above. |
| `cd2f3f6` | `1FCCB1691CCD081E15B9CF4F2EAA82315EAC5334F40DB9ED0DBF7ECCD7BA7F72` | 64 passed, 0 failed, 3 ignored in the selected runs. The GPU guard skipped eight groups while a game was active. |

On `b4dee26` the local HLS decoder delivered a picture within the test's
25 fps band. The seven preview ring cases checked source selection, picture
ownership, and producer progress when a consumer holds a slot. The native
playback case matched five pictures at four seek positions, exhausted and
recovered the three-slot pool, exercised ping-pong fallback, and asserted
zero production downloads and uploads. The test readbacks are for reference
comparisons. The native fence notification case remained ignored.

On `cd2f3f6` the stream child cleanup, Blackmagic pixel conversions, stream
timing and retry policy, output interval accounting, playback ownership and
native copy recovery, and eight key control tests all exited zero. The
corrected 10-bit comparison, plane shader checks, loopback and stream recovery,
preview ring, native fence and native file checks remain to run on the rebuilt
binary. The green-screen pixel integration suite compiled under all-target
checking and Clippy; it was not run.

The local process logs are in `target/upstream-dec09-regressions` and
`target/upstream-dec09-regressions-final` at the original checkout. Each
`progress.log` records process IDs, start times, deadlines, skips and exit
results with a five-second progress interval. In the first run the failing
10-bit test exited 101 (PID 21288, 60-second timeout). The native file case
exited zero (PID 3840, 90-second timeout, 6.85 seconds). Neither run timed out.

## Qualification remaining

This is an experimental source candidate for Windows evaluation. The tests above use the debug profile; they do not measure release cadence. Before promotion, freeze optimized baseline and candidate builds and compare delivery using verified frame IDs under the same playback and preview loads. Run the isolated representative show with physical presentation, cameras, simultaneous recording and local streaming, recovery, and the applicable endurance and installer gates in the [live-production qualification contract](live-production-qualification.md).
