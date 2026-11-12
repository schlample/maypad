"""Install over retained 0.1.1 bytes in a marked directory; preserve real registry."""
import hashlib,json,os,pathlib,shutil,sqlite3,subprocess,time,winreg
ROOT=pathlib.Path(__file__).resolve().parents[2];CANDIDATE=ROOT/'output/releases/native-0.2.0-candidate'
def registry_snapshot():
    values={}
    for view in [winreg.KEY_WOW64_32KEY,winreg.KEY_WOW64_64KEY]:
        for path in [r'Software\mypad\MyPad',r'Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad']:
            key=f'{view}:{path}'
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER,path,0,winreg.KEY_READ|view)as handle:
                    values[key]=[];index=0
                    while True:
                        try:values[key].append(winreg.EnumValue(handle,index));index+=1
                        except OSError:break
            except FileNotFoundError:values[key]=None
    return values
def records(path):
    with sqlite3.connect(path)as db:return {row[0]:json.loads(row[1])for row in db.execute('SELECT id,data FROM documents')}
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'installer-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();installed=run/'installed';installed.mkdir();(installed/'.mypad-test-install').write_text('mypad-isolated-install-v1');profile=run/'data';profile.mkdir();(profile/'.mypad-test-profile').write_text('mypad-isolated-tests-v1')
    retained=ROOT/'output/jobs/mypad-implementation-20261111/native-upgrade-20261112T034103/result.json';previous=json.loads(retained.read_text(encoding='utf-8-sig'));source=pathlib.Path(previous['profile'])/'data/mypad.sqlite';assert source.is_file()
    with sqlite3.connect(source.as_uri()+'?mode=ro',uri=True)as origin,sqlite3.connect(profile/'mypad.sqlite')as target:origin.backup(target)
    before=records(profile/'mypad.sqlite')
    with sqlite3.connect(profile/'mypad.sqlite')as db:session=json.loads(db.execute("SELECT value FROM settings WHERE key='session'").fetchone()[0])
    legacy=ROOT/'output/jobs/mypad-implementation-20261111/installed/mypad.exe';assert hashlib.sha256(legacy.read_bytes()).hexdigest()=='646c6c78d87479edc10834e732bb03311c24a96940435d7f59b00fa624ae5590';shutil.copy2(legacy,installed/'mypad.exe');(installed/'unknown-user-file.txt').write_text('keep me')
    baseline=registry_snapshot();result={'state':'running','checks':[],'legacy_provenance':str(retained),'installer_sha256':hashlib.sha256((CANDIDATE/'MyPad_0.2.0_x64-native-setup.exe').read_bytes()).hexdigest()}
    try:
        command=[str(CANDIDATE/'MyPad_0.2.0_x64-native-setup.exe'),'/S','/TEST',f'/D={installed}'];process=subprocess.Popen(command,creationflags=subprocess.CREATE_NO_WINDOW)
        try:assert process.wait(timeout=30)==0
        finally:
            if process.poll()is None:process.kill();process.wait()
        manifest=json.loads((CANDIDATE/'manifest.json').read_text(encoding='utf-8-sig'))
        for name in ['mypad.exe','mypad_core.dll','mypad_search.exe','Scintilla.dll','THIRD-PARTY-NOTICES.txt']:
            expected=next(item['sha256']for item in manifest['files']if item['name']==name);assert hashlib.sha256((installed/name).read_bytes()).hexdigest()==expected
        assert registry_snapshot()==baseline and (installed/'unknown-user-file.txt').read_text()=='keep me'
        result['checks'].append('Actual NSIS candidate overwrites retained 0.1.1 executable; all installed hashes exact; real registry and unknown files unchanged')
        assert records(profile/'mypad.sqlite')==before;result['checks'].append('Installation preserves the copied historical app-produced database exactly')
        report=run/'restored.json';env=dict(os.environ,MYPAD_DATA_DIR=str(profile),MYPAD_NATIVE_CASE='restore',MYPAD_NATIVE_REPORT=str(report));native=subprocess.Popen([str(installed/'mypad.exe')],env=env,creationflags=subprocess.CREATE_NO_WINDOW)
        try:assert native.wait(timeout=15)==0
        finally:
            if native.poll()is None:native.kill();native.wait()
        restored=json.loads(report.read_text(encoding='utf-8'));assert restored['state']=='passed'and restored['active']==session['active']and restored['session']['tabs']==session['tabs'];assert restored['nativeText']==before[session['active']]['text']and restored['cursor']==before[session['active']]['cursor']
        after=records(profile/'mypad.sqlite');assert set(after)==set(before)
        for identity,old in before.items():
            for key in ['text','savedText','customTitle','mode','path','encoding','bom','lineEnding','pinned','deletedAt','cursor']:assert after[identity].get(key)==old.get(key),(identity,key)
        for key in ['theme','fontSize','wrap','lineNumbers','sidebar']:assert restored['session'][key]==session[key]
        result['checks'].append('Installed native app reopens all historical bodies, identities, active cursor, tab order and preferences')
        assert registry_snapshot()==baseline;result.update(state='passed',document_count=len(before),installed_exe_sha256=hashlib.sha256((installed/'mypad.exe').read_bytes()).hexdigest())
    except Exception as error:result.update(state='failed',error=repr(error));raise
    finally:(run/'result.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps({'state':result['state'],'report':str(run/'result.json'),'checks':len(result['checks'])}))
if __name__=='__main__':main()
