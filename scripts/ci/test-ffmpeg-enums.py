"""Compile and round-trip the added conversions with and without new SDK enums."""
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SOURCES = [
    ('util/format/sample.rs', 'Sample', 'AVSampleFormat'),
    ('util/format/pixel.rs', 'Pixel', 'AVPixelFormat'),
    ('util/frame/side_data.rs', 'Type', 'AVFrameSideDataType'),
    ('codec/packet/side_data.rs', 'Type', 'AVPacketSideDataType'),
    ('codec/id.rs', 'Id', 'AVCodecID'),
]


def main():
    modules = []
    flags = []
    build = (ROOT / 'vendor/ffmpeg-sys-next/build.rs').read_text()
    for index, (path, ty, ffi) in enumerate(SOURCES):
        source = (ROOT / 'vendor/ffmpeg-next/src' / path).read_text()
        entries = re.findall(r'#\[cfg\(feature = "(has_[^"]+)"\)\]\s*([^\n]+)', source)
        declarations, forward, reverse = [], [], []
        checks = [f"assert_eq!({ty}::Legacy, {ty}::from({ffi}::from({ty}::Legacy))); "]
        for flag, line in entries:
            attr = f'#[cfg(feature = "{flag}")]'
            if '=>' not in line:
                name = line.rstrip(',')
                declarations.append(f'{attr} {name},')
                c_variant = flag.removeprefix('has_').upper()
                assert f'"{c_variant}"' in build, f'Missing bindgen metadata: {flag}'
                flags.append(flag)
                checks.append(f'{attr} assert_eq!({ty}::{name}, {ty}::from({ffi}::from({ty}::{name})));')
            elif line.startswith(ty + '::'):
                reverse.append(f'{attr} {line}')
            else:
                forward.append(f'{attr} {line}')
        assert len(declarations) == len(forward) == len(reverse) > 0
        ffi_declarations = '\n'.join(f'#[cfg(feature = "{flag}")] {flag.removeprefix("has_").upper()},' for flag, line in entries if '=>' not in line)
        modules.append(f'''mod case_{index} {{
            #[derive(Debug, PartialEq)] enum {ty} {{ Legacy, {''.join(declarations)} }}
            #[allow(non_camel_case_types)] enum {ffi} {{ Legacy, {ffi_declarations} }}
            use {ffi}::*;
            impl From<{ffi}> for {ty} {{ fn from(value: {ffi}) -> Self {{ match value {{
                {ffi}::Legacy => {ty}::Legacy, {''.join(forward)}
            }} }} }}
            impl From<{ty}> for {ffi} {{ fn from(value: {ty}) -> Self {{ match value {{
                {ty}::Legacy => {ffi}::Legacy, {''.join(reverse)}
            }} }} }}
            pub fn check() {{ {''.join(checks)} }}
        }}''')
    program = '#![allow(unused_imports, non_camel_case_types)]\n' + '\n'.join(modules)
    program += '\nfn main() {' + ''.join(f'case_{i}::check();' for i in range(len(SOURCES))) + '}'
    with tempfile.TemporaryDirectory(prefix='nida-ffmpeg-enums-') as directory:
        source = Path(directory) / 'check.rs'
        source.write_text(program)
        for enabled in (False, True):
            binary = Path(directory) / ('check.exe' if __import__('os').name == 'nt' else 'check')
            command = ['rustc', '--edition=2024', '-Dwarnings', str(source), '-o', str(binary)]
            if enabled:
                for flag in flags:
                    command += ['--cfg', f'feature="{flag}"']
            subprocess.run(command, check=True)
            subprocess.run([str(binary)], check=True)
    print(f'FFmpeg enum compatibility: {len(flags)} new values round-trip; legacy SDK compiles')


if __name__ == '__main__':
    main()
