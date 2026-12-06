# Paid-show performance incident: December 2026

Written December 6, 2026. Scope: the Windows work and observations in this chat
on December 3–5. Later changes on main require their own review; this report is
not a claim about their installed or qualified state.

The December 6 follow-up reproduced the reported "add a video" slowdown on the
installed 0.9.9. A blocked DX12 control-window present delayed the mixer on the
same device. WhisperMode reproduced the wait on the test laptop, and the windowed
video-add test now detects it. The follow-up covers a single clip after the event.
[DX12 investigation and evidence](../windows-dx12-preview-submit-stall.md)

## Impact and ownership

The operator reported that Nida's lag made it unusable for the paid live job and
that they used vMix for the whole live session. The record does not establish
financial loss, audience impact, an exact outage duration or a complete trace of
the show. It does establish failure to deliver the reliability the job needed.

There were real software defects. There was also a maintainer failure: I, the
agent acting as sole maintainer, repeatedly stopped at partial diagnosis,
overstated what measurements established and left the operator to discover the
remaining problem. The operator's request for speed and permission to omit some
tests did not make an incompletely qualified build show-ready. I should have
made the tradeoff explicit, kept experiments distinct and owned the missing QA.

The lesson is not simply to increase a test count. The tests must reproduce
operator-visible failure conditions, enforce meaningful delivery requirements,
and exercise the installed artifact under the real combination of work.

## What happened, with confidence boundaries

Several different performance limits appeared during the investigation. They
must not be collapsed into a single cause of the paid-show failure.

| Observation | What it establishes | What it does not establish |
| --- | --- | --- |
| Earlier diagnostic episodes showed battery/low-clock operation; later GPU samples showed power/thermal limits and a QuietMode setting. | Power state and driver settings were material confounders to capture and control. | That a driver setting or battery state was the sole cause during the paid job. |
| Missing USB Capture HDMI rediscovery coincided with roughly 0.8–1.4 second stalls every two seconds; a manual scan took about 885 ms. | Synchronous device enumeration on the show thread was a concrete freeze mechanism. | That fixing discovery removes all rendering or preview problems. |
| With streaming active, changing hardware/software encoding did not remove the lag. | Investigation needed to include the common path before encoding. | That every encoder and network path was healthy. An earlier hardware-encoder sample also reported drops. |
| A controlled Blur comparison measured 49.31 fps enabled, 61.42 bypassed, 49.64 restored. | Blur materially consumed the available rendering budget in that sample. | That Blur was the complete explanation. The operator still saw lag without it. |
| With Blur removed and streaming stopped, a 16-second sample had no new decoder drops but 30 Main-monitor skip events. | The UI's picture delivery could fall behind while decode/render averages were near 60. | That those UI counters measure physical projector scanout or identify every visible hitch. |
| Preview VSync reduced sampled monitor delivery in its trial. | That particular setting change did not repair the problem and was restored. | A universal rule to enable or disable VSync on every rig. |

The observed UI defect was concrete: monitor pictures were already buffered for
both threads, but picking their next picture occurred inside `ui_before`, which
required a successful nonblocking borrow of the whole engine. When the borrow
failed, the UI reused a retained view model without consuming available video
pictures. UI responsiveness had been preserved while preview freshness had not.

There was a second amplification path: draining deferred UI batches invoked
thumbnail encoding once per batch while holding the engine. Recovery from a
busy period could therefore add repeated encoding of the same frame and extend
the next engine hold.

The repair moved monitor consumption outside the engine borrow, published source
identity and sequence together after submission, reused private copies for
repeated pictures, and encoded thumbnails once after queued actions were drained.
This is a demonstrated code-level repair and contention regression, not a
retrospective physical-screen measurement of the paid event.

## Delivery and experiment history

| Revision/artifact | Contents and limits at the time |
| --- | --- |
| `7d3750f` / `0.9.9-camera-rediscovery-fix` | Background camera discovery. The installed rediscovery build still exhibited lag. It did not contain the later preview repair. |
| `8282f89` | Repairs to merged Windows qualification fixtures so the test targets compile. Compile success alone is not test execution. |
| `2c388ed` | Experimental hybrid fallback-clock accounting. It preserves Windows native waiting/GPU mechanisms and upstream draw-driven policy; it requires separate qualification. |
| `e45c5e1` / `0.9.9-preview-fix-test` | Preview repair, regression coverage, measurement script and plan, on top of the hybrid work. This was an experimental test installer, not an isolated main-only hotfix or a fully qualified production release. |
| `fe3889b` | Extended test evidence. Documentation changes; no new runtime fix. |

The frozen optimized baseline hash was
`9f70ed7421bd29e29e7949d2ed601f7da03a16ec0df5370023480fd00f6a5172`.
The preview candidate hash was
`9157f6d06c84c65dbe6ab967bff50bb3f51880ac6284157bebc9dc517573834c`.
Packaging used that tested candidate, with checksummed runtime files and a
browser-source compatibility check. Those facts establish artifact identity and
startup/codec compatibility; they do not establish show readiness.

## Where my engineering and communication failed

1. **Partial cause presented as the answer.** Battery/driver state, rediscovery
   and Blur each explained something. I should have retained a multi-stage fault
   model and asked whether the remaining symptom occurred in preview, output or
   stream earlier. “Blur is a bottleneck” was supported; implying it settled the
   problem was not.
2. **Average fps substituted for delivered pictures.** Render fps, decoder
   counters, UI frame selection, compositor presentation and actual scanout are
   different observations. Windows `on_screen` fields in this investigation were
   zero/unavailable, not evidence of zero screen hitches. A healthy average can
   hide repeated frames and alternating long/short intervals.
3. **Coverage missed the interaction between otherwise reasonable mechanisms.**
   The retained UI snapshot and nonblocking engine borrow preserved controls, but
   preview picking depended on that same borrow. Existing happy-path tests did
   not exercise available monitor frames while the engine was inaccessible.
4. **Easy workloads were used to discuss a harder workload.** A single clip, no
   selected detail panel, disabled cameras and no simultaneous stream do not
   reproduce the entire show. The copied-show samples also changed workload:
   external outputs were removed and audio/timecode/stream settings were reset.
   The early comparisons retained another Nida process. They were useful narrow
   checks, but insufficient to promise no regression under production load.
5. **The fixture itself was initially wrong.** Scratch-stage `surfaces` was
   serialized as an array instead of its required object. Nida quarantined the
   stage. Three measurements were rejected and rerun. Future harnesses must
   validate loading, routing and actual source content before accepting timings.
6. **Live state verification was too optimistic.** An early Blur bypass used an
   immediate state snapshot as if it acknowledged the command's visible effect.
   Snapshot delay made restoration checks/retries unreliable. Enabled Blur was
   subsequently verified, and the corrected comparison completed. The exact
   duration of the first live bypass was not established. Blind toggle retries
   and premature restoration claims are unacceptable.
7. **A passing benchmark was nearly mistaken for a performance pass.** The
   measurement harness requires some delivered frames and valid GPU behavior,
   not full-rate delivery. Its 4K debug run exited successfully despite 425
   missing-frame ticks. Reading the counters caught that; a separate acceptance
   evaluator must enforce the workload's required delivery contract.
8. **Progress silence was misread.** I called the resumed soak a possible stall
   before accounting for its once-per-minute logging. It completed normally. The
   correction was made, but status claims should follow the documented heartbeat
   interval and watchdog evidence, not an empty tail of a log.
9. **Execution continuity was incomplete.** A tool approval review failed because
   of a usage limit, and the first soak had no terminal record. Its 60-second
   progress line was not a pass. The run was later repeated with a watchdog and
   separate result files. Future handoffs need durable, explicit completion and
   interruption records rather than promises to keep checking.

## What the subsequent tests actually established

- **107 UI runner tests passed**, including a real held-engine-baton regression
  where Main and Preview consume buffered GPU pictures, stale-cue rejection,
  ring-slot safety and no GPU submit for a repeated picture. The new condition
  was exercised after repair; the old revision was not rerun with an equivalent
  failing regression, so do not invent a recorded red/green history.
- **Eight valid optimized comparison runs**, one 30-second sample per
  scenario/variant after ten seconds of warmup, remained near 60 fps with no
  measured decoder drops. No meaningful CPU/output/headless regression appeared
  in those samples. They did not naturally reproduce the original contention,
  were not three repeated samples, and did not measure physical scanout.
- **236 decoder tests passed; 12 opt-in measurements were ignored** in that suite.
  Separate explicit checks passed for interlaced fallback, H.264/HEVC native
  recording with audio, and worker stop/restart with unique files. These do not
  establish network streaming under combined show load.
- **135-second GPU playlist qualification passed:** 8,015 GPU pictures, two
  playlist items, eight seeks, one reload, peak RSS 343,961,600 bytes. This is not
  a 30-minute or two-hour soak, and its memory observation is not proof against
  long-term leaks.
- **Debug frame-delivery measurements:** 1080p60 delivered 1,800 distinct pictures
  in 1,800 ticks. 4K60 delivered 1,375 with 425 missing ticks/drops. Warmup counters
  were subtracted; cumulative counters must not be presented as measured drops.
- **Optimized 4K follow-up:** a 4K clip and 3840x2160 render resolution held about
  60 fps over 30 seconds, with zero measured decoder drops or Main-monitor
  skips/repeats and no CPU video transfers. This did not confirm the debug
  shortfall as a release defect, nor explain it fully or qualify all 4K cases.
- Production Clippy completed with five existing warnings. That was not the
  clean strict `-D warnings` gate required by CONTRIBUTING.md.

Evidence: [repair and measurements](../preview-recovery.md),
[initial summaries](../qualification/preview-delivery-20261203/summary.json),
[extended results](../qualification/preview-delivery-20261203/extended-tests-20261205.json)
and [hybrid scope](../hybrid-video-pacing.md). Those files are branch records;
if absent from a checkout, fetch the referenced history rather than assume the
checks ran there. The shared policy below is independently readable on main.

## Upstream integration lesson

The fork integrated upstream playback work while retaining Windows-specific
mechanisms. We qualified individual changes more thoroughly than the resulting
Windows application under combined live load. Upstream reported a different
shared frame-pacing fix and no Windows test machine. That leaves two decisions
with different owners. Upstream leads on shared behavior. The fork owns Windows
adaptations and verifies the integrated result on Windows before release.

Upstream also described conflicts against squashed public history and proposals
whose intended disposition differed from what had shipped. Track the commit
that implements each change, its release status and the evidence needed to
retire any overlapping fork patch. An open proposal, a stated intention and a
released artifact represent different stages. See the [integration plan](../upstream-integration.md).

## Prevention, ownership and current closure state

The maintainer agent owns every item below. No item delegates discovery to the
operator during the next paid job. These are tracked requirements, not claims
that CI already enforces them.

| Priority / ID | Action and acceptance | State in this chat |
| --- | --- | --- |
| P0 / QUAL-01 | A strict release evaluator rejects insufficient distinct frames, unexpected drops/repeats, invalid fixtures, absent required GPU, missing telemetry and incomplete runs. Add deliberately bad fixtures that must fail it. | Fixture rejection partly implemented; complete evaluator missing. |
| P0 / QUAL-02 | Frame IDs traced from known source through both UI monitors, projected window and local stream/record sink. Measure presentation separately from render ticks; unavailable physical evidence stays unqualified. | GPU ownership tests exist; Windows presentation/capture gate missing. |
| P0 / QUAL-03 | Rehearse the copied real show with preview interaction, missing/reconnecting camera, output, stream and recording together; verify local decoded sinks and A/V sync. | Combined rehearsal and physical projector checks outstanding. |
| P0 / REL-01 | Each artifact has an immutable manifest, baseline, qualification scope, unresolved gates and rollback artifact. Keep an experimental scheduler separate from a production hotfix. | Hashes/test naming exist; production promotion gate remains manual. |
| P1 / UI-01 | Contention, stalled snapshot, hidden/idle, cue changes, reorder/removal, resize/detached-window and bounded-backlog regressions; no redundant GPU copy/encode. | Core contention/copy/source tests pass; full UI matrix incomplete. |
| P1 / VID-01 | Optimized multi-clip, frame-ID, speed/seek/loop/refresh matrix against the main scheduler, with a defined expected repeat/drop pattern for rate conversion. | Decoder suite and narrow checks pass; matrix incomplete. |
| P1 / PERF-01 | Profile Blur and cold-start/warmup under controlled power/driver settings. Check the Windows implementation before assuming a background thread has background priority. Preserve a visual reference for any Blur optimization. | Blur cost observed; Windows warmup priority remains an audit item, not a proven incident cause. |
| P1 / SOAK-01 | At least 30 minutes per demanding scenario and two hours of representative combined show load, with bounded memory/handles/queues and verified recovery. | Only 135 seconds completed here. |
| P1 / CI-01 | Add an explicitly selected Windows hardware qualification lane to complement ordinary code/packaging checks; require archived evidence for production promotion. Keep the fork's Windows validation scope explicit. | Not implemented by this documentation change. |

Read the [qualification contract](../live-production-qualification.md) for the
test matrix, acceptance rules, release classifications and handoff format.
Until the missing gates are met, the proper closure is **preview defect repaired
and partially qualified; paid-show readiness still unproven for the full rig**.
