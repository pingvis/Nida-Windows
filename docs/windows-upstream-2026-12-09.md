# December 9 upstream integration

This source integration starts at Windows main `5695c545fd7e31aef8e26098767d9dec792ba4ee` and imports upstream main `39123db9615b2c4927e1695b4e07698b91cc0949`. The previous import and common ancestor are `2cbf8185c5faf0476b25ceed16c7dfc3b764a839`. The upstream delta is one commit. The latest published tag and the package version are both 0.9.9.

| Area | Integration decision | Evidence required before changing the retained Windows behavior |
| --- | --- | --- |
| File video | Adopt the shared colour helper. Retain the current file decoder, seek generations, D3D12 fence waits and three-slot pool. | Distinct-frame playback and pool/fallback checks on Windows. |
| Streams and RTSP | Use upstream packet timing and 10-bit plane delivery. Feed it the Windows hardware decoder’s reused download frame. Keep a handle to each Windows stream child for bounded quit cleanup. | Local receive/send, fallback, reconnect and quit tests. |
| Cameras and DeckLink | Adopt v210 plane handling with the Windows SDK’s native capability type, mode conversions and 8-bit fallback. Retain the background discovery path. | Physical device capture, format changes and missing-device recovery. |
| Preview and output | Adopt upstream queue-completion and presentation gating, timing diagnostics and output-cover controls. Retain independent preview consumption, Windows browser input and the gated DX12 diagnostic path. | Held-engine preview test, repeated optimized delivery comparisons and physical presentation evidence. |
| Effects and green screen | Integrate the key’s sampling and preview with background effect builds and the existing colour picker. | Reference pixels, effect lifecycle and copied-show checks. |

The installed executable observed on this PC has SHA-256 `88C6C5024BC533B78C11467C9F2ADFE3CE8300AE35A6CA9B66D7E752AB66D913`. Its hash matches the earlier [installed-build record](qualification/lag-check-installed-2026-12-07.md), which identifies source `715c470`. That evidence is specific to the earlier build. The source rollback point for this integration is `5695c54`.

Windows checks use Rust 1.99.1, the native MSVC toolchain, the local FFmpeg 9 SDK and the existing native Windows AEC3 library. The test target can be compiled with:

```powershell
cargo fmt --all -- --check
cargo check --locked --no-default-features --features screen-capture,windows-browser --all-targets
cargo clippy --locked --no-default-features --features screen-capture,windows-browser --all-targets -- -D warnings
cargo test --locked --no-default-features --features screen-capture,windows-browser --lib --no-run
```

This is a source candidate for Windows evaluation. Optimized baseline/candidate delivery comparisons, an isolated copy of the representative show, physical presentation, simultaneous encoding and network load, endurance and installer qualification are separate gates. See the [live-production qualification contract](live-production-qualification.md).
