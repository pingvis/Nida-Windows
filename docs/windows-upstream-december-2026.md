# December upstream integration on Windows 0.9.9

Source: upstream Nida `2cbf8185c5faf0476b25ceed16c7dfc3b764a839`
(December 1, 2026), merged onto Windows `b86f20c`.
The package version remains 0.9.9.

Includes upstream clip/show synchronization, loop predecoding, bus inputs,
filtered scaling and frames, show backups and persistence, shader warming,
snapshots, UI and audio changes. macOS-specific implementations remain gated
to macOS.

Windows integration retains GPU-resident decoding and colour conversion,
frame readiness and seek-generation protection, native interruptible waits,
browser geometry and frame rate persistence, equalizer settings, asynchronous
effect loading, recording controls and Windows application identity.
Decoded lookahead now uses the upstream queue while preserving Windows GPU
frame delivery and software fallback. Async effects acquire the new coded-copy
resource when compilation completes.

The local installer is assembled from a fresh release application and current
shaders. The unchanged browser host and runtime can be reused from installed
0.9.9 after checking the original payload hashes and verifying that browser
host/protocol sources have not changed. Its build manifest records both source
revisions and every packaged file hash.

For this expedited build, the full Rust test suite, long GPU playback soaks,
and installer install/upgrade/uninstall cycle are omitted. Payload startup,
browser-host and bundled H.264/AAC encode/probe/decode smoke checks are retained.
