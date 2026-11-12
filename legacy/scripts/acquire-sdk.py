"""Acquire the official Windows SDK NuGet packages into this workspace, without elevation."""
import concurrent.futures, pathlib, urllib.request, zipfile
ROOT = pathlib.Path(__file__).resolve().parents[1] / 'output' / 'toolchain'
VERSION = '10.0.26100.9457'
def acquire(name):
    ROOT.mkdir(parents=True, exist_ok=True)
    archive = ROOT / (name + '.nupkg')
    if not archive.exists():
        with urllib.request.urlopen(f'https://api.nuget.org/v3-flatcontainer/{name}/{VERSION}/{name}.{VERSION}.nupkg', timeout=90) as response, archive.with_suffix('.partial').open('wb') as f:
            while chunk := response.read(1024 * 1024): f.write(chunk)
        archive.with_suffix('.partial').rename(archive)
    destination = ROOT / name
    if not (destination / '.complete').exists():
        with zipfile.ZipFile(archive) as z:
            for member in z.infolist():
                target = (destination / member.filename).resolve()
                if not target.is_relative_to(destination.resolve()): raise ValueError('Unsafe package member')
            z.extractall(destination)
        (destination / '.complete').write_text(VERSION)
    return {'package': name, 'bytes': archive.stat().st_size, 'path': str(destination)}
if __name__ == '__main__':
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        for result in pool.map(acquire, ['microsoft.windows.sdk.cpp', 'microsoft.windows.sdk.cpp.x64']): print(result, flush=True)
