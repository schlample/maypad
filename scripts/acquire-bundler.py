"""Prepare the same verified NSIS toolset used by the Tauri bundler, locally."""
from pathlib import Path
import hashlib, urllib.request, zipfile
ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT / 'src-tauri' / 'target' / '.tauri' / 'NSIS'
ZIP = ROOT / 'output' / 'toolchain' / 'nsis-3.13.zip'
ARCHIVE_HASH = 'db14f8af2ea346b786c6ae19343f61aaf5e09b8e'
PLUGIN_HASH = '75197fee3c6a814fe035788d1c34ead39349b860'
def verify(path, expected):
    if hashlib.sha1(path.read_bytes()).hexdigest() != expected: raise ValueError(f'Hash mismatch: {path.name}')
if __name__ == '__main__':
    verify(ZIP, ARCHIVE_HASH)
    CACHE.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(ZIP) as z:
        for member in z.infolist():
            relative = Path(*Path(member.filename).parts[1:])
            target = (CACHE / relative).resolve()
            if not target.is_relative_to(CACHE.resolve()): raise ValueError('Unsafe archive member')
            if member.is_dir(): target.mkdir(parents=True, exist_ok=True)
            else: target.parent.mkdir(parents=True, exist_ok=True); target.write_bytes(z.read(member))
    plugin = CACHE / 'Plugins' / 'x86-unicode' / 'additional' / 'nsis_tauri_utils.dll'
    plugin.parent.mkdir(parents=True, exist_ok=True)
    if not plugin.exists():
        with urllib.request.urlopen('https://github.com/tauri-apps/nsis-tauri-utils/releases/download/nsis_tauri_utils-v0.5.3/nsis_tauri_utils.dll', timeout=60) as r: plugin.write_bytes(r.read())
    verify(plugin, PLUGIN_HASH)
    print(f'Verified NSIS and Tauri plugin: {CACHE}', flush=True)
