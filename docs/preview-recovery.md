# Preview delivery fix and release qualification

The installed release later reproduced a separate Windows presentation stall with
the original background clip. See the [DX12 trace, WhisperMode comparison and video-add regression](windows-dx12-preview-submit-stall.md).

## Fault and scope

The December 3 installed camera-rediscovery build can render/decode near 60 fps
while its UI monitors skip pictures. With Blur removed and streaming stopped,
one 16-second observation recorded zero new decoder drops and 30 Main-monitor
skip events. Preview VSync made delivery worse and was restored. These counters
measure UI sampling, not physical scanout; render fps alone is not acceptance.

The monitor ring already belongs to both threads, but its consumer ran inside
`ui_before`, which requires a successful nonblocking engine borrow. A failed
borrow reused the view model and never consumed pictures already in the ring.
This couples preview freshness to unrelated engine work. In addition,
`drain_ui_actions` ran thumbnail encoding once for every deferred UI batch,
amplifying a busy period with repeated encodes under the engine borrow.

The fix consumes monitor pictures using the UI's GPU context and cached model,
outside the engine borrow; publishes source identity and frame sequence together
after producer submission; and does no GPU copy for a repeated picture. Thumbnail
encoding runs once after a batch is drained. Decoder cadence, effects, output
resolution, output pacing, encoder settings, and preview quality are unchanged
by this preview patch. The branch also contains the separately documented hybrid
decoder experiment; qualification must identify exactly which revision was run.

## Immediate verification

- Run the real UI runner tests, including a held engine baton while Main and
  Preview consume successive GPU pictures; repeated pictures issue no submit;
  hiding/changing the cue cannot retain the previous source.
- Run monitor-ring selection, copy ownership, wraparound, source-switch and
  resize tests. Check that the pending producer slot is never selected.
- Freeze optimized baseline/candidate executables. Use
  `scripts/measure-preview.ps1` with a scratch show and separate API port;
  record binary hashes, UI samples/skips/repeats, render intervals, CPU cost,
  decoder delivery, and output counters. Reject empty/misloaded fixtures.
- Compare preview-only, a windowed output, and headless rendering in alternating
  baseline/candidate order on AC with the same driver settings and window sizes.
  Run three 60-second samples per case after warmup. Do not compare samples
  taken during compilation, shader warmup, a power-mode change, or a changing
  competing GPU workload.
- Acceptance: the contention regression passes; Main/Preview remain at show
  rate when the machine has headroom, with no recurring skipped/repeated frame
  pattern; output/headless fps, decoder drops and frame-time tails do not regress.
  Investigate a repeatable CPU/GPU cost increase above 5%, or a render-fps drop
  above 1%, before accepting. A noisy result calls for a rerun, not a pass.

## Next work, in order

1. **Finish presentation coverage.** Test Main, Preview, channel/deck tiles,
   detached panels, UI occlusion/minimize/restore, resizing, scrolling, input
   selection/reordering/removal and busy engine commands. Test 25/30/50/59.94/60
   fps shows against 60/120/144 Hz displays. Check CPU usage when hidden/idle so
   the repair does not become an unbounded redraw or copy loop. Add true Windows
   presentation timestamps or a frame-ID capture test: the existing Windows
   `on_screen` fields are zero and cannot establish displayed cadence.
2. **Qualify the hybrid decoder separately.** Execute draw/decoder-thread,
   fallback timer, pause/resume, loop, seek and readiness tests. Use frame-ID
   fixtures at 1080p60 and 4K60, ordinary and 2x speed, 30 fps clips at 4x,
   multiple clips and fractional seeks. Compare against the main-branch
   scheduler with fixed binaries; keep native GPU residency, interruptible waits,
   fence wakeups, generations and readiness budgets intact.
3. **Run the actual show under live load.** Use a copy of the user's show and
   media; missing/reconnecting camera inputs; projector output; recording; and
   simultaneous local stream ingest with hardware and software encoding. Count
   distinct source pictures and verify encoded files/streams with ffprobe and
   decode checks, not just the UI fps label. Test stream stop/start and recovery
   after a slow encoder/network; production services are unnecessary for this.
4. **Investigate remaining GPU costs.** Profile Blur separately and optimize it
   against a visual reference. Audit Windows shader warmup: its priority-lowering
   function currently only implements macOS, so do not assume Windows warmup is
   background-priority work. Repeat measurements with warmup active and complete,
   and document battery/AC, GPU clocks, throttling and driver caps.
5. **Soak, then package the tested binary.** Run at least 30 minutes per demanding
   case and a two-hour representative show with playlist loops, camera loss,
   UI interaction and stream/record transitions. Watch memory, handles, decode
   slots, queue growth and audio/video sync. Verify physical projector scanout
   and another Windows GPU before broad release; macOS/Linux need their own
   shared-UI regression runs. Build an installer from the exact qualified binary,
   hash it, smoke-test installation/startup/CEF/encode/decode, and retain the prior
   installer for rollback. Publish the evidence and remaining limits with it.

## Evidence from this repair

- UI runner suite: **107 passed, 0 failed, 0 ignored**, including real GPU
  monitor copies while the engine baton is held, stale-cue rejection, no submit
  on a repeated picture, ring wraparound and the existing UI/engine tests.
- Both optimized builds completed with the same release settings: opt-level 3,
  LTO disabled, 16 codegen units. The baseline is `2c388ed`; the candidate adds
  this preview patch. The frozen binary hashes and eight valid run summaries
  are in [qualification/preview-delivery-20261203/summary.json](qualification/preview-delivery-20261203/summary.json).
- Formatting and diff checks pass. Production Clippy completes with five
  existing warnings outside this preview patch; this is not a strict
  `-D warnings` pass. Clear that baseline before the broader release gate.
- Each run sampled 30 seconds after 10 seconds of warmup. The original installed
  Nida instance remained running throughout; no stream/projector settings in it
  were changed. The copied-show fixture omitted external outputs and used
  default audio/timecode/stream settings; missing camera hardware was disabled.

| Case | Baseline render fps | Candidate render fps | Baseline CPU cores | Candidate CPU cores |
| --- | ---: | ---: | ---: | ---: |
| One clip, Main monitor | 60.01 | 59.86 | 0.356 | 0.342 |
| One clip, headless | 60.09 | 60.12 | 0.146 | 0.147 |
| One clip, windowed output | 59.82 | 59.86 | 0.643 | 0.614 |
| Copied show, Blur removed | 60.22 | 60.24 | 0.531 | 0.518 |

All eight runs had zero decoder drops and zero downloaded/uploaded video bytes.
All visible Main-monitor runs had zero reported skips/repeats. Both output runs
had zero skipped/unavailable presents. Observed frame-interval maxima were below
18.2 ms and the candidate did not introduce a recurring slow-frame pattern.
Counter publication and sampling boundaries account for rates slightly above or
below 60; these are not physical scanout measurements.

These are single-run steady-state checks, not a statistical qualification of
every workload. They did not naturally reproduce the original engine contention;
the held-baton GPU regression exercises that fault deterministically. Three
60-second repetitions, real screen presentation, live encoder/network load and
the longer soak remain pending as described above. Three earlier measurements
with an invalid scratch-stage schema were rejected and rerun, not accepted as
evidence. The harness now rejects missing-video and quarantined-show fixtures.

## Extended tests resumed December 5

The broader decoder suite completed with **236 passed, zero failed, 12 opt-in
measurements ignored**. Explicit follow-up checks passed for interlaced fallback,
native H.264/HEVC recording with audio, and recording-worker stop/restart with
unique files. A 135-second GPU playlist run delivered 8,015 GPU pictures across
two items, eight seeks and one reload; peak RSS was 343,961,600 bytes. The earlier
December 3 soak had no completion record and is not counted as passed. The
resumed soak logs progress once per minute and completed normally.

Explicit debug-harness playback delivered 1,800 distinct pictures in 1,800 ticks
at 1080p60. At 4K60 it delivered 1,375 pictures, with 425 missing-frame ticks and
425 measured decoder drops. The benchmark's process exit alone does not enforce
full-rate delivery, so that result is recorded as a shortfall despite its test
pass label. An optimized-candidate follow-up with a 4K clip and 3840x2160 render
resolution held approximately 60 fps over 30 seconds, with zero measured decoder
drops, zero Main-monitor skips/repeats, GPU residency and no video transfers
through CPU memory. The debug shortfall is not established as a release defect.

Details: [extended-tests-20261205.json](qualification/preview-delivery-20261203/extended-tests-20261205.json).
Physical scanout, simultaneous streaming/show load, the longer soak, and the
optimized multi-clip/speed/refresh matrix still remain open.
