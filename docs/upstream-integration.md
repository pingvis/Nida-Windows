# Upstream integration plan

1. **Create the overlap inventory.** Pin the fork tip, upstream tip and common
   ancestor. Compare shared behavior and tests by subsystem. For each fork
   patch, record upstream overlap, disposition, owner, evidence and the
   condition for retiring it. Record proposal, merge and release status
   separately when verified.
2. **Choose the upstream base.** Use a public development branch if upstream
   identifies one as suitable. Otherwise use a pinned public main revision.
   Record the previous import and compare behavior through squashed commits.
3. **Integrate a small batch on a branch off Windows main.** Adopt upstream
   behavior by default. Preserve Windows backends and regression coverage.
   Keep urgent Windows hotfixes independently releasable. Separate shared
   upstream submissions from Windows changes that the fork will maintain.
4. **Resolve overlaps against explicit contracts.** For playback, keep one
   shared scheduling policy and verify Windows GPU residency, interruptible
   waits, fence completion and seek ordering. Retire a fork implementation once
   the upstream replacement passes its applicable Windows regression cases.
5. **Qualify the result on Windows.** Run affected shared and Windows
   regressions, compare frozen optimized builds and exercise the copied show.
   Use the [qualification contract](live-production-qualification.md) for
   applicable presentation, streaming, recovery and release checks.
6. **Promote the qualified revision and update the register.** Record the
   imported upstream commit, retained Windows patches, artifact hashes,
   qualification limits and rollback revision. Repeat in small batches.

The [overlap inventory](upstream-overlap-inventory.md) records the first pass.
