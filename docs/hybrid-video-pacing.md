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
