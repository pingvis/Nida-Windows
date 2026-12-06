# Review of the December upstream merge (2008918)

Static review on 2026-12-06 of merge `2008918` (Windows `b86f20c` + upstream
`2cbf818`, merge base `6f1b4d7`), against `main` at `0e7559b`.

## Method

The merge was redone in a scratch worktree. Files git merged without conflict
were compared with the committed result after `rustfmt` on both sides: all but
two differed only in formatting, and those two (`panels/playlist.rs`,
`deck/loading.rs`) are intended API adaptations. The 21 conflicted source
files were read hunk by hunk against both parents. No function present on
either side was lost by name.

## Findings and fixes (branch `claude/project-thread-2nfhux`)

| Severity | Finding | Fix |
| --- | --- | --- |
| Medium | The `transport.rs` conflict dropped the fork's playlist branch: a playlist deck lost its clip name and showed In/Out/×/Loop controls its deck ignores. | Restored, adapted to upstream's `compact: Option<f32>`. |
| Medium | `gpu_windows.rs` held `frame.clone()` to keep the decoder surface alive during a copy. `Video::clone` cannot reference a D3D12 frame (CPU allocation fails, only properties are copied), so a retired copy did not retain the surface. | `av_frame_clone` reference held in `InFlightCopy`. |
| Low–medium | A failed submit or timed-out copy took the completion event with it, leaving every later copy on 1 ms sleep polling. | Event made anew after a failed copy unless polling was chosen for tests. |
| Low | A copy executed but not signalled left its retire thread polling forever. | Retire re-signals once, then leaks the holder (never frees in-use resources) after failure or 60 s, and ends the thread. |
| Low | Short forward scrubs (Windows retained-seek path) kept the previous `early` setting; upstream resets it on every seek. | Reset on both seek paths. |
| Cosmetic | "Nida — Starting…" title lost; 18 double-encoded dashes in `deck/effect.rs` comments. | Restored; comments re-decoded. |

## Regressions

`src/internal/video/gpu_windows/tests.rs` adds GPU-free tests for the copy
recovery paths: the retained frame shares the decoder's buffer (and
`Video::clone` does not), retirement ends after a failed re-signal, waits for
a re-signalled copy, is bounded when a copy never completes, and a failed
copy regains event-based waiting.

## Not done here

No build or test ran: the review container could not download the FFmpeg 9
SDK, and the GPU-copy changes are Windows-only. Before release use, run the
Windows `cargo clippy -D warnings`, `internal::video::` tests, GPU playback
qualification including a forced copy failure, and a playlist transport check
in the UI. These changes are experimental until then.
