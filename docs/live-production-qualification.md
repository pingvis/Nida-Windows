# Live-production qualification contract

This contract follows the [December paid-show incident](incidents/2026-12-live-show-performance.md).
It governs readiness claims for this Windows fork. It describes both required
manual gates and automation still to implement; adding this document does not
make those checks run in CI. It supplements CONTRIBUTING.md's build, formatting,
lint and test requirements. Other platforms require their own qualification.

## Release classifications

| Classification | Evidence required | Allowed claim |
| --- | --- | --- |
| Experimental | Identified source/artifact, successful build, exact executed checks and explicit missing gates. | Available for isolated evaluation; no show-readiness claim. |
| Locally qualified | Applicable regressions plus valid, repeated optimized comparisons for named scenarios on a named rig. | Those scenarios passed under the recorded conditions. |
| Show-ready for a stated rig/workload | All applicable delivery, combined-load, recovery, soak, packaging and rollback gates below. | Qualified for that rig/workload and declared operating envelope. |

A quick-build request changes which checks can finish, not what the results
mean. Skipped/ignored, timed-out, unavailable or interrupted checks are missing
evidence. The operator does not inherit responsibility for discovering the gaps.
A green packaging workflow is not a show-readiness certificate.

## Common requirements for every performance experiment

Before testing, write the hypothesis, changed variable, expected frame behavior,
failure criterion, progress interval and deadline. Inventory the current show,
source format/rate, target rate, selected preview, effects, output routing,
encoder, camera/device state, power and driver settings. Use a copied workspace
with verified media, routing and effects. Exercise both cold start/shader warmup
and a settled session; do not silently omit startup load.

Freeze optimized baseline and candidate binaries and record their hashes,
source revisions/patches, dirty state, toolchain/features/profile and SDK/runtime
versions. Verify which binary is installed or running. Compare in alternating
order with the same window sizes, layout, sources and workload. Record competing
processes and GPU clocks/utilization/throttling; isolate them where authorized.
Debug builds can diagnose correctness but cannot establish release performance.

Reject a run before performance acceptance if the source is missing, the stage
is quarantined, an expected route is black, an effect silently failed, the test
skipped its GPU path, or required telemetry is unavailable. A live video object
alone does not prove that the correct pixels reached the sink. Prefer known
frame IDs and reference pixels/geometry as well as schema validation.

## Test levels and matrix

| Level | Required cases | Success must establish |
| --- | --- | --- |
| Deterministic regressions, ordinary CI | Engine unavailable with buffered monitor pictures; blocked discovery worker; queued UI recovery; seek generations and ownership; timeouts/disconnect/drop; source switch and resize. | The failure condition is exercised, progress/ordering/ownership are correct, queues are bounded, the render/UI thread does not join a blocked driver, repeated pictures do not trigger duplicate GPU work. Run the reproducer against the old implementation where practical and record whether that was actually done. |
| Hardware component qualification, explicit Windows lane | Hardware/software decode and fallback, GPU residency, H.264/HEVC recording/audio/restart; pool exhaustion; interlaced material and format/range changes. | Real hardware was used where required; expected fallback retains correct pixels; no unexpected CPU transfers, GPU validation errors or leaked slots; saved media probes and decodes correctly. |
| Optimized delivery matrix | 1080p60/4K60, ordinary and multiple clips; 30 fps clips at 4x; 0.5x/1x/2x speeds; fractional seeks, loops, paused preload and resume. Show rates 25/30/50/60, fractional-rate sources, and 60/120/144 Hz displays where available. | Distinct frame IDs and timing follow the specified rate conversion, without unexplained drops/repeats or catch-up bursts. A slower source or paused clip has a declared expected repeat pattern; it must not be judged against a blanket zero-repeat rule. |
| UI and presentation matrix | Main, Preview, channel/deck tiles, selected detail panel, detached panels; mouse/keyboard/scroll; cue/reorder/remove; resize; minimize/restore; hidden and idle. | Controls remain usable; buffered pictures advance independently of a stale model; expected pictures reach presentation; hidden/idle CPU/GPU work stays bounded; improving preview does not worsen show outputs. |
| Copied-show combined load | Representative media/effects, missing and reconnecting camera, output window, both streaming encoder choices, simultaneous recording and local stream ingest. Include encoder backlog, receiver/network interruption and reconnect. | Preview, output, decoded recording and received stream remain correct together; A/V sync and recovery satisfy the written scenario limits. Native recording success alone does not establish streaming success. |
| Endurance and installed artifact | At least 30 minutes per demanding scenario, then two hours of representative show operation with transitions and recovery. Install the exact qualified artifact and retain the prior package. | Memory/handles/queues stabilize; progress continues; stop/restart/finalization and shutdown are bounded; installer/runtime/browser/codec checks pass; rollback can restore the preserved show and prior artifact. |

Do not demand unavailable hardware from ordinary CI and then silently skip its
test. Mark the hardware gate unqualified and run it explicitly on the target rig.
For upstream/shared-platform changes, record which platform checks remain open;
do not infer Metal/Linux behavior from Windows or vice versa.

## Measurements and acceptance

Trace source frame ID/PTS through decoder publication, mixer selection, UI
sampling, presentation, encoder submission and local sink decode. Capture
per-stage counts and intervals, repeat/drop reasons, command latency, encode and
network backlog, CPU/GPU cost, memory/handles/slots, and audio/video timestamps.
Separate cumulative counters from deltas after warmup. Publish distributions and
worst intervals, not only mean fps. Preserve raw evidence with secrets removed.

For a controlled 60 fps, one-frame-per-tick case, full-rate delivery means the
expected distinct frame at every measured tick, zero unexpected empty ticks and
zero unexplained measured drops. Equivalent contracts must be specified for
other rates and intentional repeats. A pass that merely proves `frames > 0`
is a valid liveness measurement, not this gate. Add a separate strict evaluator
whose own tests include a nominal-60-fps trace with missing/repeated frame IDs,
invalid fixtures, absent GPU telemetry, warmup resets and incomplete runs.

At minimum, compare three 60-second samples after warmup for each changed
scenario. Treat a repeatable CPU/GPU cost increase above 5%, or render-rate
decrease above 1%, as a regression requiring investigation. Those are comparison
triggers, not permission to miss required delivery: an unchanged 45 fps baseline
does not qualify a required 60 fps show. If measurements are noisy, investigate
or repeat; do not quietly widen thresholds until the run passes.

Fault-injection cases must declare bounded recovery and the allowed transient
behavior before execution. Record whether latency is command acceptance, action
execution, UI update or visible presentation; these are different milestones.
Define the scenario's A/V sync and input-latency limits before the run, rather
than invent a successful limit after seeing its result.

Windows UI sampling and `present()` submission counters do not prove physical
screen cadence. Missing/zero `on_screen` telemetry is unavailable evidence, not
zero hitches. Require presentation timestamps or independent frame-ID capture
appropriate to the claim; physical projector output still needs target-rig
verification. Network streaming can be tested against a local receiver without
sending test content to a production service.

## Safe live diagnosis and ownership of test runs

Use the user's current authorization. During live use, observe before changing
picture or audio. A permitted A/B change has one variable, a recorded prior
state, a short limit and verified restoration, including on failure. Prefer
explicit set-state commands; poll for a fresh matching state with a deadline.
An accepted command or an immediate old snapshot is not the final state. Do not
retry toggles blindly or invent consent from elapsed time.

Own the process you start: verify API-port ownership, retain its PID, collect
logs, progress cadence, timeout, exit status, teardown and final summary. Kill
only the test process on timeout. A test that logs every minute is not hung at
20 seconds of silence. A machine/app interruption or tool quota failure must
leave an incomplete status, never a pass or an assertion of a product deadlock.
Resume from recorded evidence and do not leave unmonitored qualification jobs
or promise later polling after ending the turn.

## Artifact promotion and agent handoff

Package the exact measured executable, verify its hash in the payload, and
smoke-test startup with a clean environment, browser compatibility, encode,
probe and decode. Record what reused runtime components were verified. These
checks supplement, and do not replace, delivery and combined-load gates.

Keep a production hotfix and unrelated decoder/scheduler experiments separately
reviewable. If a candidate includes both, name both and qualify both; do not
present the bundle as the minimal hotfix. Rebuilding after qualification creates
a different artifact and requires the appropriate checks again. Freeze the
qualified rig/show/runtime sufficiently ahead of a paid event for rehearsal and
rollback; test changes in scratch workspaces rather than making the operator's
live job the first integrated trial.

Each handoff/release record must state: running/installed artifact hash; source
revision/patches and build profile; scenario/configuration and fixture validity;
tests actually executed with pass/fail/ignored counts; distinct-frame and timing
results; interruption/recovery evidence; comparison/rollback artifact; unresolved
risks, missing gates and the next executable test. Include exact commands with
portable path parameters, not a dependency on one maintainer's ignored `target/`
scripts. Preserve private show data locally and publish sanitized evidence.

The next automation work is QUAL-01/02 and REL-01 in the incident report:
strict frame-delivery evaluation, Windows end-to-end presentation evidence,
and a promotion manifest checked by the Windows release path. Their status is
**not implemented**, except for the partial regressions and fixture checks
explicitly recorded in the repair evidence. This documentation does not add
new CI jobs or silently claim those gates are automated.
