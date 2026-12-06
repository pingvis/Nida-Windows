# Windows preview presentation can stall the show queue

The Windows 0.9.9 package at revision `aee141c8a4f7dce99265f529d22d16c717a78502`
contains the preview-delivery repair. The installed executable matched its
manifest and had SHA-256
`6eab97710b17b92b1fc1af942d7be2b2583d0ed22c3345a045b6568647a87a57`.
The copied executable reproduced sustained frame loss after adding the
operator's 1080p60 H.264 background clip. The show thread had also slowed on
the installed show with streaming off. These were separate observations.

## Reproduction on the RTX 2060 Max-Q laptop

The test ran an isolated show on its own API port, with the original app
closed. It added the exact clip to an empty channel during the run, with
the default crop and transform shaders present. The binary was the
installed executable copied into the test directory. The initial isolated
measurements used the local FFmpeg 9.0.2 SDK DLLs. The installed package
ships FFmpeg 9.1 DLLs.

| Path | Observed show rate after add | Control present |
| --- | ---: | ---: |
| DX12 window, hardware decode and GPU-resident frames | 41.2 fps | 22.1 ms mean |
| DX12 window, forced software decode | 40.4 fps | 18.8 ms mean |
| Headless DX12, hardware decode and GPU-resident frames | 60.0 fps | No control surface |
| DX12 window, hardware decode, timing trace enabled | 41.1 fps | 23.0 ms p95 |

The traced windowed run captured 140 application GPU submissions longer
than 8 ms. All overlapped a slow control-window present on another thread.
129 began during that present and ended within 1 ms of its end. The longest
submission took 23.85 ms. The mixer debug log also recorded a 24.9 ms tick
with less than 2 ms attributed to video update and channel encoding.

In wgpu-core 30, queue presentation holds the device's submission-index
write lock while DX12 calls DXGI. Submitting work on another thread needs
the same lock. So a slow control-window present can make a cheap mixer
frame spend much of its wall time waiting to submit. A single moving video
changes the control window from an idle workload to continuous presentation.
This accounts for the observed stall mechanism in the scratch case. The reason
DXGI took around 22 ms on this rig was isolated by toggling WhisperMode.

## WhisperMode comparison

The scratch run used NVIDIA driver 621.47, the same Windows release, its
installed FFmpeg 9.1 DLLs, hardware decode with GPU-resident frames, the same
control layout, and control VSync off. The source was the
`BS26 fonas judantis 1920x1080 60p 10s.mp4` H.264
clip with SHA-256
`8336846ac51405931daa85b8fc4d91448e589e8c5ec8cb8ce553421e4f91ef4e`.

| NVIDIA WhisperMode | Engine FPS after add | Mean control present | Longest engine frame interval | Submissions over 8 ms |
| --- | ---: | ---: | ---: | ---: |
| Off | 60.12 | 0.30 ms | 20.19 ms | 1 |
| Restored to On | 41.06 | 22.06 ms | 48.60 ms | 211 |

With WhisperMode On, all 211 slow submissions overlapped a slow control-window
present. Of those, 202 started during the present and finished within 1 ms of
its end. Idle engine rate was near 60 FPS in both tests. Both reported the same
855 MHz GPU clock at the end of sampling. The trace and polling summaries are
under `target/exact-video-add-6e46ebaa` and `target/exact-video-add-7c69ef8f` on the
test rig. WhisperMode was restored to On and the installed Nida reopened the
operator's saved show.

The operator reported that MPC-HC played the same clip smoothly. Nida also held
60 FPS headless with hardware decoding and the same media. Both observations
are consistent with the bottleneck in Nida's control-window presentation path.
The player comparison did not measure MPC-HC's renderer or driver profile.

Disabling WhisperMode in the NVIDIA App under Graphics → Global Settings, then
restarting Nida, is a measured workaround for this single-clip scenario on this
laptop. The measurements cover engine cadence and CPU-side present time. Physical
preview/projector delivery and a sustained full show with concurrent streaming
and recording still require qualification.

## Attempts and next fix

- Turning on Nida control-window VSync with WhisperMode On still yielded 40.2
  FPS and a 22.17 ms mean present.
- An optimized DX12 prototype passed `DXGI_PRESENT_DO_NOT_WAIT` to `Present1`.
  The same executable measured 41.44 FPS and 22.10 ms with the flag disabled,
  then 40.24 FPS and 21.98 ms with it enabled. The prototype was reverted.
- The durable fix should let the mixer submit work when desktop presentation
  blocks, while preserving swap-chain buffer ownership, queue ordering and GPU
  residency. Moving the existing `present` call to a worker while keeping the
  same wgpu submission lock would still stall the mixer. Validate a presentation
  path with independent submission synchronization, including resize, device
  loss and shutdown; qualify the projector and local stream concurrently on the
  same binary. Use an induced slow present or the confirmed driver setting for
  the adverse case, and compare the ordinary fast path for performance.

## Regression harness

Earlier headless playback and preview snapshot ownership tests exercised valid
subsystems while leaving this shared Windows presentation lock outside their
coverage. Faster API acknowledgement, a buffered preview frame and a correct
decode can coexist with a delayed GPU submission.

Use `scripts/measure-preview.ps1` with an isolated template containing one empty
channel routed to Main, the standard `crop.fs` and `transform.fs` shaders, an
identified frozen Windows build, its FFmpeg runtime, and the same 1080p60 clip.
Set `-VideoToAdd <clip>` to add the video after warmup and time actual playback,
and `-MinimumRenderFps 58` for a 60 FPS scratch show to reject sustained engine
slowdowns. Run windowed first, then repeat with `-Headless` and a fresh output
directory. A floor failure preserves `summary.json` and `samples.json` before
returning a failure to the caller. This check targets engine starvation. Exact
delivered frame IDs and physical scanout still have their own acceptance gates
in the [qualification contract](live-production-qualification.md).

On the installed 0.9.9 executable with WhisperMode On, this harness rejected the
windowed run at 39.30 engine FPS and 39.30 Main updates per second. The headless
control passed the same 58 FPS floor at 59.32 engine FPS. Both runs confirmed
hardware decode, GPU residency and the exact source hash. This was an 8-second
idle warmup and a 10-second measurement after playback began. The harness owned
port 18127 and finished before the installed show reopened. Local results are
under `target/preview-qualification/video-add-windowed-gate` and
`target/preview-qualification/video-add-headless-gate`.

## Split presentation experiment

`NIDA_TEST_DX12_PRESENT_OUTSIDE_SUBMIT_LOCK=1` is an experimental control-window
path. It lets the regular wgpu call validate, transition, and relinquish its
back buffer before calling DXGI. The caller retains single-threaded ownership
of its swap chain through the native present. The swap chain remains on its
dedicated D3D12 presentation queue and presents from the window thread.
[D3D12 swap chains](https://learn.microsoft.com/en-us/windows/win32/direct3d12/swap-chains)
[DXGI and the window thread](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/dxgi-best-practices)

Use one frozen optimized executable and the exact RTX 2060 Max-Q video-add
fixture. Compare the hook absent against the hook enabled, with WhisperMode On.
Run the control window alone and then a software output window alongside it.
Require GPU-resident playback, an active Main route, output telemetry when an
output is requested, and at least 58 engine FPS in the 60 FPS case. Compare
trace overlaps too, since an average can hide bursts. Each initial smoke sample
uses 8 seconds of idle warmup and 12 seconds of video playback, with a 90-second
startup limit and 10-second limit on the add request. Capture hardware is absent;
physical delivery and full-show qualification remain separate checks.

### Initial normal-path results

The optimized Windows candidate was built with `screen-capture,windows-browser`
and the local FFmpeg 9.0.2 SDK, then tested with the installed FFmpeg 9.1 runtime.
Executable SHA-256 `8ebf43087644e22e8bdd18a4b4994562db469998c93f5245de8f56150455df6f`.
WhisperMode was Off in this first run. All four cases delivered GPU-resident
video on the exact source. The build completed with pre-existing compiler warnings.

| Case | Engine FPS | Main samples/s | Mean control present | Long submits overlapping slow control present |
| --- | ---: | ---: | ---: | ---: |
| Direct, control only | 59.68 | 59.68 | 0.54 ms | 1 |
| Split, control only | 60.11 | 60.11 | 0.68 ms | 0 |
| Direct, control and output window | 50.01 | 50.01 | 6.05 ms | 2 |
| Split, control and output window | 49.88 | 49.80 | 5.15 ms | 0 |

The control-only pair passed the smoke floor with and without the patch. Both
output-window cases failed the 58 FPS floor with an average engine GPU wait near
17 ms and a final GPU utilization sample of 100%. No slow submits in the split
output sample overlapped a slow control present. No display scanout was measured.
Local traces and samples are under `target/split-present-window-ab`.

### Adverse control-window results

WhisperMode was temporarily enabled for the control-window pair on the same
frozen executable. It was restored to Off and independently verified before
the pacing comparison. Both cases used the same GPU-resident 1080p60 source.

| Case | Engine FPS | Main samples/s | Mean control present | Longest engine interval | Submits over 8 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct | 40.01 | 40.01 | 20.02 ms | 48.47 ms | 72 |
| Split | 59.94 | 39.99 | 21.66 ms | 17.88 ms | 0 |

In the direct run, 71 slow submissions started during a slow control present
and ended within 1 ms of its end. The longest submission dropped from 22.41 ms
to 5.14 ms with split presentation. The control monitor still sampled about 40
frames per second. The split protects the engine's frame cadence in this case
while the driver still limits control-window presentation. The test did not
measure physical scanout or establish performance with a concurrent stream,
recording, or output window under WhisperMode. Keep the prototype opt-in pending
repeat samples, swap-chain resize/minimize/recovery tests, and an output test
with enough GPU headroom to evaluate delivery. Evidence is under
`target/split-present-window-whisper-on`.
