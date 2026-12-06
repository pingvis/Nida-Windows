# Live soak of the installed 0.9.9: 6 December 2026

Classification: **experimental observation**. This was a single interactive run on
the operator's desktop. It is not a qualification of any build.

## Artifact and rig

- Installed `C:\Users\augus\AppData\Local\Programs\Nida Windows\varda.exe`,
  `varda 0.9.9`, SHA-256 `A6EB61397B3807EFC29C67F7AB074CB01BE5DE3B9889EAB1936E87FCD1B1306E`,
  file time 2026-12-06 19:35 local. This hash matches no local build in
  `target/`, so its exact commit is unrecorded.
- Desktop: 32 threads, RTX 3060 Ti 8 GB. Control window on a 2560x1080 166 Hz
  screen. Output window `TV` fullscreen on a 3840x2160 60 Hz TV (DISPLAY23), fed
  by bus `TV`, whose program is Master. There was no DeckLink or ATEM.
- The operator's open show was used at their request, not an isolated copy. The
  operator also used the app during part of the run. Test inputs were named
  `SOAK …` and removed at the end. Settings were restored: transition fade,
  recording options, stream destination 0 disabled, program back on its
  original input, and render size 1920x1080.
- Sampling: `/api/state` plus process, `nvidia-smi` and GPU-process memory
  counters every 5–10 s, and `%LOCALAPPDATA%\Nida\logs\nida.log`. The PC's
  screen capture could not see Nida's windows while a display-capture input
  existed (`WDA_EXCLUDEFROMCAPTURE`, by design). The TV picture was not
  visually checked.

## Load

There were 30 test inputs on top of the show's own inputs:

- five clips: a 1747 s recording, two camera MOVs (software fallback: "Decoder
  did not produce a D3D12 frame"), BeamNG at 2560x1080, and an Adobe Express
  clip;
- the show's moving background, plus a copy with Blur;
- the show's layout PNG, six projector slides and a lower-third overlay;
- two shaders (`black_hole` as a full-frame overlay in phase 1), a solid, a web
  page, and a display capture;
- failing sources: missing NDI, SRT caller to an unroutable address, SRT
  listener, RTMP pull, HLS (unroutable and NXDOMAIN), and an unreachable web
  page;
- refused cleanly with HTTP 400: camera id 7 (there were no cameras), a missing
  video file, and a corrupt PNG.

Program changed every 15 s, later every 8 s, with cut, fade, merge, wipe, zoom,
slide and iris. Failing sources were taken on air too.

## Timeline (UTC)

| Time | Phase | Result |
| --- | --- | --- |
| 20:13–20:14 | Baseline, 2 inputs | 60.0 fps, 0 late |
| 20:17–20:22 | Full load at 1080p with `black_hole` overlay (≈9.7 ms GPU per frame) | avg 57.8, min 45.2 fps; GPU 78% |
| 20:22–20:24 | `black_hole` overlay off (single-variable bypass), then restored and verified | 59.9 fps; back to ≈49 fps when restored |
| 20:25–20:31 | 4K render, software 4K recording, Blur + film grain on 3 inputs | **collapse to 8–13 fps**, recorder "cannot keep up" |
| 20:26–20:31 | Back to 1080p, extra effects and recording removed, `black_hole` deleted | **stayed at 15–25 fps** |
| 20:28–21:06 | YouTube unlisted RTMP, software H.264 6 Mbps | 2289 s live, 0 encoder drops, 0 reconnects |
| 20:32 | All test inputs deleted | 60 fps within 30 s, shared GPU memory 6.7 → 0.9 GB |
| 20:33 | Same inputs re-added at 1080p | 60 fps, 0.9 GB shared |
| 20:34–21:04 | Fault injection (below) with stream live | avg 59.6 fps; no API failure or hang |
| 21:04–21:06 | Manual clicks in the control window | see UI findings |

Fault injection, about 230 steps: program take every 8 s through 8
transitions, a clip added and removed live, camera/NDI/audio rescans, overlay
on/off setters, speed/seek on the program clip, and hardware-recording
start/stop. That produced 15 files, 451 MB, in `E:\Videos\Nida\soak-test`.
Process memory and handles fell over the run (private 10.3 → 4.6 GB after the
cleanup, handles 2676 → 1752), so this run shows no growth trend. It is 35
minutes, not the SOAK-01 two-hour gate.

## Findings

1. **No recovery after a render-size excursion (confirmed by the
   remove/re-add comparison).** The same 30 inputs at 1080p ran at 60 fps
   when loaded fresh. After a 4K excursion and back to 1080p they ran at
   15–25 fps for 6+ minutes. GPU was at 99% but drew only ≈86 W of 200 W, with
   dedicated 5.3 GB and **shared 6.7 GB** GPU-process memory (VRAM spilled to
   system RAM). The frames were dominated by `gpu wait` pinned at ≈100 ms,
   which looks like a 100 ms wait timeout. Removing the inputs freed the memory
   at once. Not yet established: whether per-input targets keep their 4K size,
   or whether WDDM simply does not re-promote spilled allocations. A
   regression should change render size up and back down with N inputs and
   assert both memory and fps return.
2. **Graceful degradation is missing at the VRAM limit.** At 4K with 30
   inputs the show fell to 8–13 fps instead of shedding off-air work. The first
   4K frame took 1725 ms. `tiles_resting` grew, but it did not prevent the
   collapse. A smaller VJ GPU (4–6 GB) would hit this with fewer inputs.
3. **Unexplained 17 s log gap and a 6 GB memory jump at 20:24:46–20:25:03**,
   before the 4K change at 20:25:07. No test command was sent in that window.
   The operator confirmed they were using the app then; not a defect.
4. **Single-frame mixer stalls of 230–330 ms when the Main transition type
   changed** (20:22:46 to wipe, 20:23:46 to zoom; first use of each). They did
   not recur during the fault run's repeated changes, which points to
   first-use pipeline creation on the render thread. Adding an NDI input
   (262 ms) and a display capture (273 ms) also stalled the mixer once each.
   Maintainer decision: expected. Effects are compiled when first loaded and
   must not all be preloaded at launch.
5. **Failing sources are well contained.** Unreachable SRT/RTMP/HLS retry
   every 10 s with a log warning and no frame stall attributable to them. Bad
   camera, missing file and corrupt image are refused with 400. Missing NDI
   warns after 30 empty captures.
6. **Control-window clicks in the right-hand dock were often ignored** when
   driven by the desktop automation. Switcher CUT/AUTO and the dock tabs did
   nothing on single clicks; a double-click on CUT made exactly one cut. The
   same actions worked through the API, and clicks in the Inputs area and the
   main CUT/FADE always worked. Synthetic-input timing is a plausible cause, so
   this needs a human click to confirm. The operator has also seen that panel
   respond slowly by hand, so it is under investigation.
7. A camera MOV pair falls back to software decode, which uploaded 4.6 GB
   over a short time. That is expected for that codec, but it is CPU and
   upload cost to note for shows.

The API client used `localhost`, which cost ≈2 s per request in IPv6 fallback.
That is a client artifact; use `127.0.0.1`.

## Not covered

DeckLink/ATEM, physical scanout or a capture of the TV, A/V sync, a run over
35 minutes, an isolated show copy, and a frame-ID delivery check.
