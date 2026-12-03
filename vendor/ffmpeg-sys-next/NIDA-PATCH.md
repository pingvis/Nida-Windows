# FFmpeg 9.1 CUDA array headers

Source: crates.io ffmpeg-sys-next 9.0.0 (WTFPL), unchanged except
`hwcontext_wrapper.h`.

FFmpeg 9.1 adds CUarray and an embedded CUDA_ARRAY3D_DESCRIPTOR to its public
CUDA hardware contexts. The upstream wrapper suppresses cuda.h and only
provides CUcontext/CUstream, causing bindgen to fail in both Windows build
workflows. Add the array handle and descriptor declarations with the layout
from FFmpeg/nv-codec-headers `include/ffnvcodec/dynlink_cuda.h`. No CUDA toolkit
or runtime dependency is introduced. Existing hardware context bindings remain.

`scripts/ci/test-ffmpeg-cuda-headers.py` compiles the wrapper against both header
shapes and checks x64 ABI sizes and offsets. The shared Windows build workflow
runs it before building the real SDK bindings. Remove this patch when upstream
ships equivalent declarations.
