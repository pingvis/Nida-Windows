# Maintainer guidance for agents

This fork is used for paid live production. The maintainer agent owns finding
regressions, reproducing failures, validating artifacts and reporting limits;
the operator is not the regression-test system.

Read before playback, preview, output, camera, streaming, recording or release work:

- [December 2026 paid-show incident](docs/incidents/2026-12-live-show-performance.md)
- [Live-production qualification contract](docs/live-production-qualification.md)
- [Upstream integration plan](docs/upstream-integration.md)
- [Recorded preview repair and evidence](docs/preview-recovery.md), where present.

These are repository instructions and records, not proof that the checkout or a
download is qualified. Check the current branch, dirty files, main, artifact hash
and evidence. A fix in another worktree is not automatically on main or installed.

## Required working habits

1. Reproduce the reported workload and identify where delivery fails: source,
   decoder, mixer, UI sampling, screen presentation, encoder or network. A 60 fps
   render counter does not establish smooth preview, output or streaming.
2. Keep observations, hypotheses and confirmed defects distinct. A successful
   single-variable bypass proves that variable contributed under that load; it
   does not establish that the remaining problem is solved.
3. Add a regression for each real failure condition. Exercise contention, worker
   stalls, missing devices and recovery, rather than only happy-path counters.
   Use known frame IDs and assert expected delivery. A benchmark exit code is
   not a frame-delivery acceptance check.
4. Test isolated copies of shows on verified, separately owned API ports. Reject
   empty, misloaded, quarantined or unexpectedly bypassed fixtures. Preserve the
   operator's media, settings and secrets; never commit production stream keys.
5. Keep blocking discovery/driver calls off render/UI threads. Keep preview
   consumption independent of an engine snapshot borrow. Preserve bounded
   queues, ownership, seek generations, GPU residency and interruptible waits.
6. During live use, observe first. Follow the user's existing authorization for
   any picture-changing experiment; record and verify restoration. API command
   acceptance and a stale snapshot are not confirmation of the resulting state.
   Prefer idempotent setters; never blindly retry a toggle.
7. Freeze baseline and candidate binaries. Record hashes, build profiles, media,
   window sizes, GPU/driver/power state, warmup and competing processes. Debug
   measurements and single short runs do not qualify release performance.
8. Classify artifacts as experimental, locally qualified for named scenarios,
   or show-ready for a stated rig/workload. A quick build may omit long tests,
   but must retain the experimental label and list the missing gates. Packaging
   smoke tests do not establish live-production readiness. Keep unrelated
   scheduler experiments separate from a production hotfix where practical.
9. Own every launched test to a terminal outcome. Record PID, progress interval,
   timeout, exit status and results. Silence is not a hang; an interrupted run
   is not a pass. Do not promise continued monitoring after ending the turn.
10. Write results and unresolved checks into the repo before handoff. Follow
    CONTRIBUTING.md's checks; record pre-existing failures without calling a
    warning-producing run a strict lint pass. New agents must read evidence
    rather than repeat a diagnosis from a chat summary.

The qualification contract distinguishes existing tests from missing tooling.
Its manual release gates apply to readiness claims now; automated enforcement
is still work to implement. These instructions add no separate permission flow:
use the user's authorization and applicable task instructions.
