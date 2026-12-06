# Hybrid decoder pacing — first iteration

Base: camera-rediscovery fix `7d3750f`. This branch is separate from the local
installer built from that commit.

The upstream draw-driven decoder and lookahead/loop behavior remain the shared
playback policy. Windows retains its interruptible native timer/event channel,
GPU-resident frames, D3D12 fence notifications, seek generations, and one shared
frame-readiness budget. A shared `cadence::DecodeClock` owns fallback deadlines;
its deterministic policy is independent of the platform wait implementation.

This iteration corrects deadline accounting introduced by combining the two
implementations: consume a due timer slot when its tick starts, then subtract
decode work from the following wait. Previously the wait was calculated against
the consumed slot before its deadline advanced, causing an immediate extra
decoder tick after a timer wake. Early commands keep the future slot, draws
stand the fallback timer back by two observed show frames (at most 90 ms), and
resume discards a suspended deadline. Overruns do not accumulate a catch-up burst.

The 11 standalone cadence tests pass: the existing four timing/rate contracts
and seven new combined-clock cases. Windows production and all test-target
compilation pass. Recording fixtures now supply the fork's encoder field, and
video diagnostics use the upstream lookahead queue and the fork's frame-payload
accessor. The raw decode benchmark is explicitly one-shot so seamless-loop
predecoding does not turn its end-of-file measurement into another loop.
These checks do not establish presentation performance or execute the full
playback test suite.

Before merging this scheduler change:

- Run the upstream decoder-thread/draw, low-fps, seek, pause/resume and loop tests.
- Reconcile the readiness eligibility assumptions with draw-driven scheduling,
  especially 30 fps clips at 4x and faster sources at slower playback speed.
- Compare the current merged baseline with this candidate on one frozen binary
  per variant, with the same power state, driver caps, fixtures and show.
- Measure distinct pictures and CPU time at 1080p60/4K60, ordinary and 2x speed,
  multiple clips, fractional seeks, and at least one extended playlist run.
- Recheck the decoder's timer fallback when previews are hidden or draws cease.
- Keep physical scanout and non-NVIDIA qualification explicit; the November
  Windows measurements do not automatically qualify this merged scheduler.

The camera-discovery installer intentionally does not include this experiment.

## Matched Windows comparison

Compare the currently integrated hybrid with the imported draw-driven timer
from just before `2c388ed`. Reverse only that commit's two Rust files for the
imported variant. Keep the Windows timer/event implementation, D3D12 decoding
and GPU-frame transport, presentation patch, compiler flags and FFmpeg runtime
identical. This tests the scheduling difference in the fork's imported upstream
version on Windows.

The first deterministic comparison reproduced the fallback issue after draws
stop. For a 16 ms period and 3 ms of work, the imported timer immediately starts
another tick while the hybrid waits the expected 13 ms. All 11 existing cadence
tests passed in the same standalone run. This demonstrates deadline accounting;
the next comparison must exercise actual frame delivery.

### First paired playback samples

Both optimized variants used the same RTX 2060 Max-Q, GPU-resident D3D12
decoder, FFmpeg 9.1 runtime and exact 1080p60 fixture from the
[presentation investigation](windows-dx12-preview-submit-stall.md). The hybrid
executable SHA-256 is
`8ebf43087644e22e8bdd18a4b4994562db469998c93f5245de8f56150455df6f`.
The imported-timer executable SHA-256 is
`3eb87914b79d32ad7bc6cbc64f9fd834544e815f8d20401871d995b954520c3f`.
WhisperMode was Off. Each run had 8 seconds of idle warmup and about 12 seconds
of sampling after the video-add request began playback. The full-rate runs
used the split control-window path with a 60 FPS target. The sparse-draw runs
used headless rendering with an intentional 5 FPS target to exercise the
fallback timer between draws. Every run verified GPU residency and source hash.

| Case | Engine FPS | GPU frame rate | Decode starts | Timeout wakes with zero scheduled wait | CPU cores |
| --- | ---: | ---: | ---: | ---: | ---: |
| Imported timer, 60 FPS target | 59.70 | 59.70 | 708 | 0 | 0.383 |
| Hybrid, 60 FPS target | 60.04 | 60.04 | 699 | 0 | 0.409 |
| Imported timer, 5 FPS target | 4.94 | 4.94 | 309 | 124 | 0.063 |
| Hybrid, 5 FPS target | 4.95 | 4.95 | 179 | 0 | 0.059 |

The trace counts exclude the first second after the decoder starts and the
last 250 ms before shutdown. The imported timer had 26 decode starts less than
4 ms after the preceding start in the sparse run. The hybrid had zero. Both
held the intentional 5 FPS render target. The sparse case intentionally renders
a 60 FPS source at 5 FPS and does not qualify 60 FPS distinct-frame delivery.
Both full-rate samples reported zero decoder drops; the hybrid used 0.026 more
CPU cores in that sample. Repeat that result before inferring a normal-path CPU
cost. Physical scanout, frame identities around seeks and loops, multi-clip
load and repeat performance samples remain open. Local traces and summaries
are under `target/split-present-pacing-ab`.
