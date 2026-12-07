# "A bit laggy": check of the installed build, 2026-12-07

Observation only. Nothing in the running instance was changed or restarted.

## What ran

- Installed Nida 0.9.9, `varda.exe` SHA-256 `88C6C502…AB66D913`,
  build-info revision `715c470` (main with PR 17 and PR 18), marked experimental.
- Operator's test show: 4 inputs, program on a looping 1080p60 10 s clip
  (`BS26 fonas judantis`), input 2 in preview. Render 1920x1080 at 60 fps.
- Control window maximised on the main monitor, 2560x1080 at **165 Hz**
  (DISPLAY1). TV output window on DISPLAY2, 3840x2160 at 60 Hz.
- RTX 3060 Ti, driver 621.47, HAGS on, "Ultimate" power plan. Parsec virtual
  display adapter installed. Claude desktop app open on the main monitor.

## Measurements (API `/api/state`, 127.0.0.1:8080)

- Process: ~0.12 CPU cores, 84 threads, 1.5 GB private. GPU 3D ~20–35 % (all of
  it Nida), video decode ~11 %. Nida GPU memory 1.1 GB of 7.6 GB budget.
- Engine steady state: 60.0 fps, interval mean 16.67 ms, sd ~0.2 ms, max 17.2 ms,
  0 late frames. Control window parts all < 0.6 ms worst.
- Two captures (90 s at 1 s, 75 s at ~1.2 s) plus spot reads over ~8 minutes:
  **four bursts of 2–3 s** (uptime ~319 s, ~344–347 s, ~409–417 s, ~420 s)
  where alternate frames take ~32 ms. Late frames reached 44 per 5 s.
  In every slow engine frame the time is `gpu wait` (15 or 31 ms, i.e. one or
  two refreshes); at the same moments the control window's `ui acquire`
  takes ~30–33 ms. The engine and the UI wait on the GPU together; Nida's own
  CPU work stays ~1 ms.
- Per-process GPU engine counters at 1 s resolution showed no other process
  above 1 % during a burst. Inducing a large Claude-app redraw did not cause
  one. Cause of the bursts: **not found**.

## Likely causes of the felt lag

1. Confirmed configuration, inferred effect: the control window draws at the
   show's 60 fps on a 165 Hz monitor. 165/60 = 2.75 refreshes per frame, so
   moving pictures in Preview/Program are held 3,3,3,2 refreshes: steady
   judder, though every frame is delivered. Not yet A/B-tested (would need
   the monitor at 120 or 60 Hz, a system setting change).
2. Observed, cause unknown: the GPU-wait bursts above. These also make the TV
   output late (late_frames up to 44/5 s), so they matter for a live show.
3. Present during this check only after computer-use was granted: a topmost,
   layered, non-transparent Claude window at physical (2012,20)–(2548,479)
   owns hit-testing over the right of the Program monitor and the top of the
   right dock (WindowFromPoint confirmed). Clicks there do not reach Nida. It
   is probably the computer-use overlay, not the operator's normal setup.

## Unresolved

- A/B of the main monitor at 120 Hz vs 165 Hz with a known-frame-ID cadence
  check on the control window.
- Finer-grained (ETW/PresentMon) capture across a burst to see which GPU queue
  or DWM event holds the frame.
