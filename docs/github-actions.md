# GitHub Actions in the Windows fork

The fork maintains four workflows:

| Workflow | Trigger | Purpose |
| --- | --- | --- |
| Windows portable and installer | Manual, version tags, selected main changes and packaging pull requests | Build and verify the portable ZIP and installer; save artifacts. |
| Windows build and upload release | Manual | Call the packaging workflow, then replace release downloads or create a draft release. |
| Code checks | Relevant pull requests to main, weekly on main, or manual | Rust formatting, Windows Clippy using the shipped feature set, and the Linux application suite with software Vulkan. |
| Component checks | Pull requests to main, pushes to main, or manual | Select DeckLink, NDI loader, PowerPoint and browser tests using changed files. Manual runs select every component. |

The release workflows share one build implementation. The packaging workflow
also tests CEF extraction/cache handling, real browser pixels, bundled codecs,
and installer install/upgrade/uninstall behavior.

Component checks preserve the isolated browser manager/transport tests and build
their real CEF helper. DeckLink and NDI retain Windows and Linux checks; macOS
jobs and the inherited macOS release workflow have been removed for this fork.
PowerPoint checks run on Windows.

`scripts/ci/component-changes.py` contains the component path filters. It uses
the full Git diff (the merge-base diff for pull requests), so deleted files,
renames and large changes are covered. Documentation-only changes run the small
selector job and skip all component jobs. Dependency and selector changes select
every component. Older workflow names may still appear in GitHub run history.

The consolidation preserves existing formatting and application test gates;
it does not waive pre-existing source failures. Run Code checks manually to
check main without opening a pull request.

## Caches

Measured on the 2026-12-03 release run (47194194250, 37 min job) and the
2026-12-06 Code checks runs, before the caching changes below:

| Step | Time | Cached? |
| --- | --- | --- |
| FFmpeg SDK and libclang download | ~10 s | No: small, and the FFmpeg build floats on BtbN `latest`. |
| Native AEC3 build (380 C++ objects) | ~3 min, every Windows job | Now cached (`.github/actions/windows-build-tools`). |
| CEF SDK | ~6 s | Already cached (`.github/actions/windows-cef`). |
| Release rust-cache restore / save | ~1 min / ~1.5 min (1.1 GB) | Already cached, key `windows-release-browser`. |
| Release dependencies | ~1.5 min on a cache hit | Already cached. |
| Release `varda` crate | ~18.5 min | Cannot be cached: it changes every build. |
| Code checks dependency build | ~14 min | Was never cached; see below. |

- **AEC3.** `build-windows-aec.py` verifies a restored library against its
  inputs (vendored archives, wrapper, recipe, `cl.exe` hash, Meson/Ninja pins)
  and rebuilds on any mismatch. The cache key carries the same inputs, so a new
  runner compiler saves a fresh entry and a stale one only costs a rebuild.
- **Code checks.** rust-cache did not save when the job failed, and the job
  failed on every recent pull request, so each run found `No cache found` and
  rebuilt every dependency. It now saves on failure. Pull-request caches are
  scoped to their branch, so a weekly run on main gives new pull requests a
  shared starting cache. Run Code checks manually on main to refresh it sooner,
  for example after a `Cargo.lock` update pushed with `[skip ci]`.
- **Toolchain identity.** rust-cache hashes every installed Rust toolchain.
  Hosted images ship an extra stable Rust (1.100.1 in December 2026) that
  changes with image updates. `scripts/ci/prune-rust-toolchains.ps1` removes it
  before rust-cache computes its key, in every job that uses rust-cache.
- **Release crate time.** Most of a release build is the single `varda` crate
  under `codegen-units = 1` and thin LTO on four runner cores. That is a
  production-performance setting, not a cache problem, and is unchanged.
