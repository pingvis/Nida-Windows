# FFmpeg 9.1 enum conversions

Source: crates.io ffmpeg-next 9.0.0, WTFPL (see LICENSE).

Add bidirectional conversions for the new sample, pixel, frame side data,
packet side data and codec enum variants. The patched ffmpeg-sys-next exports
`has_av_*` metadata by inspecting the bindings generated from the actual SDK.
The existing ffmpeg-next build script propagates that metadata into cfg flags,
so older SDKs retain their original enum surface. Preserve new values rather
than mapping them to None, panicking or hiding variants from bindgen.

`scripts/ci/test-ffmpeg-enums.py` compiles the new declarations and conversion
arms from these sources both with and without availability flags, and checks
the round trips. The Windows workflow then builds the full real SDK bindings.
Remove this patch once upstream supports these SDK values.
