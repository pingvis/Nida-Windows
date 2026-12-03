"""Compile the CUDA wrapper against pre-array and FFmpeg 9.1 header shapes."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
WRAPPER = ROOT / 'vendor/ffmpeg-sys-next/hwcontext_wrapper.h'
DEVICE = '''
#ifndef CUDA_VERSION
#error The wrapper must not require the CUDA SDK
#endif
typedef struct AVCUDADeviceContext {
    CUcontext cuda_ctx;
    CUstream stream;
    void *internal;
} AVCUDADeviceContext;
'''
ARRAYS = '''
typedef struct AVCUDAArrayFrameDescriptor {
    CUarray array;
    intptr_t index;
} AVCUDAArrayFrameDescriptor;
typedef struct AVCUDAFramesContext {
    CUDA_ARRAY3D_DESCRIPTOR cuarray_desc;
    int cuarray_num_surfaces;
    CUarray *cuarray_surfaces;
} AVCUDAFramesContext;
'''
CHECKS = '''
_Static_assert(sizeof(CUarray) == sizeof(void *), "CUDA array handle ABI");
_Static_assert(sizeof(CUarray_format) == 4, "CUDA enum ABI");
_Static_assert(offsetof(CUDA_ARRAY3D_DESCRIPTOR, Format) == 3 * sizeof(size_t), "descriptor format offset");
_Static_assert(offsetof(CUDA_ARRAY3D_DESCRIPTOR, Flags) == 3 * sizeof(size_t) + 8, "descriptor flags offset");
_Static_assert(sizeof(CUDA_ARRAY3D_DESCRIPTOR) == 40, "x64 descriptor ABI");
_Static_assert(offsetof(AVCUDAFramesContext, cuarray_surfaces) == 48, "x64 frame context ABI");
'''


def main():
    compiler = shutil.which('cl' if os.name == 'nt' else 'cc')
    if compiler is None:
        raise SystemExit('A C compiler is required')
    with tempfile.TemporaryDirectory(prefix='nida-cuda-headers-') as directory:
        root = Path(directory)
        (root / 'libavutil').mkdir()
        for arrays in (False, True):
            (root / 'libavutil/hwcontext_cuda.h').write_text(
                '#include <stdint.h>\n' + DEVICE + (ARRAYS if arrays else ''))
            source = root / 'check.c'
            source.write_text(f'#include "{WRAPPER.as_posix()}"\n' + (CHECKS if arrays else ''))
            command = ([compiler, '/nologo', '/std:c11', '/Zs', f'/I{root}', str(source)]
                       if os.name == 'nt' else
                       [compiler, '-std=c11', '-Werror', '-fsyntax-only', '-I', str(root), str(source)])
            subprocess.run(command, check=True)
    print('FFmpeg CUDA headers: legacy and array contexts compile with matching x64 ABI')


if __name__ == '__main__':
    main()
