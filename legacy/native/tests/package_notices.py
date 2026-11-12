"""Collect exact locally built dependency notices; no package/network mutation."""
import json,os,pathlib,subprocess
ROOT=pathlib.Path(__file__).resolve().parents[2]
def main():
    env=dict(os.environ,RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-msvc')
    value=subprocess.run(['cargo','metadata','--manifest-path',str(ROOT/'native/Cargo.toml'),'--format-version','1','--locked','--offline','--filter-platform','x86_64-pc-windows-msvc'],env=env,check=True,capture_output=True,text=True,encoding='utf-8')
    data=json.loads(value.stdout);included={node['id']for node in data['resolve']['nodes']};parts=['MyPad native 0.2.0 third-party notices\n\nThis candidate uses system Win32/RichEdit and includes the dependencies below.\n'];missing=[]
    for path in [ROOT/'native/vendor/scintilla/LICENSE.txt',ROOT/'native/vendor/nlohmann/LICENSE.MIT']:
        parts.append(f'\n==== {path.parent.name} ====\n'+path.read_text(encoding='utf-8'))
    for package in sorted(data['packages'],key=lambda item:item['name']):
        if package['id']not in included or package['name']=='mypad-native-core':continue
        folder=pathlib.Path(package['manifest_path']).parent;files=set()
        if package.get('license_file'):files.add(folder/package['license_file'])
        for pattern in ['LICENSE*','COPYING*','quickjs/LICENSE','quickjs/LICENSE*']:
            files.update(path for path in folder.glob(pattern)if path.is_file())
        if not files and package['name']=='rquickjs-core':
            sibling=folder.parent/f'rquickjs-{package["version"]}'
            current_vcs=json.loads((folder/'.cargo_vcs_info.json').read_text())['git']['sha1']
            root_vcs=json.loads((sibling/'.cargo_vcs_info.json').read_text())['git']['sha1']
            if current_vcs==root_vcs and package['license']=='MIT':
                files.add(sibling/'LICENSE')
                parts.append(f'Workspace-root license verified at the same source commit {root_vcs}.\n')
        parts.append(f'\n==== {package["name"]} {package["version"]} | {package.get("license")} ====\n')
        if not files:missing.append(package['name'])
        for file in sorted(files):parts.append(f'\n-- {file.name} --\n'+file.read_text(encoding='utf-8',errors='replace'))
    if missing:raise RuntimeError('Missing bundled license text: '+', '.join(missing))
    (ROOT/'native/bin/THIRD-PARTY-NOTICES.txt').write_text('\n'.join(parts),encoding='utf-8')
    print(json.dumps({'dependency_packages':len(included)-1,'notice_bytes':(ROOT/'native/bin/THIRD-PARTY-NOTICES.txt').stat().st_size}))
if __name__=='__main__':main()
