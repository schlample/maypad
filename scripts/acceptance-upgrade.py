"""Install actual 0.1.0, produce native drafts, upgrade, compare persisted data.

Uses the dedicated workspace test installation and isolated app profile only.
No Windows UI input is injected; installer automation uses its documented /S.
"""
import hashlib,json,pathlib,sqlite3,subprocess,sys,time
from importlib.util import spec_from_file_location,module_from_spec
ROOT=pathlib.Path(__file__).resolve().parents[1]
JOB=ROOT/'output/jobs/mypad-implementation-20261111'
spec=spec_from_file_location('native_benchmark',ROOT/'scripts/benchmark-native.py');bench=module_from_spec(spec);spec.loader.exec_module(bench)
def dump(path,value):path.write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding='utf-8')
def snapshot(profile):
    with sqlite3.connect(profile/'data/mypad.sqlite') as db:
        assert db.execute('PRAGMA integrity_check').fetchone()[0]=='ok'
        return {'documents':{identity:json.loads(value) for identity,value in db.execute('SELECT id,data FROM documents')},'session':json.loads(db.execute("SELECT value FROM settings WHERE key='session'").fetchone()[0])}
def install(installer,directory):
    result=subprocess.run([str(installer),'/S',f'/D={directory}'],timeout=120,check=True)
    assert (directory/'mypad.exe').exists();return result.returncode
def main():
    run=JOB/f'native-upgrade-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();directory=JOB/'installed'
    old=JOB/'upgrade-old-0.1.0-setup.exe';new=ROOT/'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/MyPad_0.1.1_x64-setup.exe'
    for process in bench.psutil.process_iter(['exe']):
        if process.info['exe'] and pathlib.Path(process.info['exe']).resolve()==(directory/'mypad.exe').resolve():raise RuntimeError('Test installation is already running; preserve it rather than close an unknown process')
    status={'state':'running','old_installer_sha256':hashlib.sha256(old.read_bytes()).hexdigest(),'new_installer_sha256':hashlib.sha256(new.read_bytes()).hexdigest(),'installation':str(directory)};dump(run/'status.json',status)
    try:
        status['old_install_exit']=install(old,directory);old_exe_hash=hashlib.sha256((directory/'mypad.exe').read_bytes()).hexdigest()
        produced=subprocess.run([sys.executable,str(ROOT/'scripts/acceptance-native.py'),'--scenario','roundtrip','--executable',str(directory/'mypad.exe')],cwd=ROOT,capture_output=True,text=True,encoding='utf-8',timeout=240,check=True)
        (run/'old-app.log').write_text(produced.stdout,encoding='utf-8');result=json.loads(produced.stdout.strip().splitlines()[-1]);producer=json.loads(pathlib.Path(result['report']).read_text(encoding='utf-8'));assert producer['state']=='passed'
        profile=pathlib.Path(producer['profile']);before=snapshot(profile);assert len(before['documents'])>=5
        # Nondefault fixture preferences are then loaded and saved by real 0.1.0.
        with sqlite3.connect(profile/'data/mypad.sqlite') as db:
            session=before['session'];session.update(theme='dark',fontSize=17,sidebar=True,lineNumbers=True,wrap=False)
            for i,(identity,document) in enumerate(before['documents'].items()):
                document['cursor']=min(7,len(document['text']));document['pinned']=i==1
                if i==0:document['customTitle']='Upgrade retained 中文😀';document['deletedAt']=123456789;session['tabs']=[x for x in session['tabs'] if x!=identity]
                db.execute('UPDATE documents SET data=? WHERE id=?',(json.dumps(document,ensure_ascii=False),identity))
            db.execute("UPDATE settings SET value=? WHERE key='session'",(json.dumps(session),));db.commit()
        bench.EXE=directory/'mypad.exe';process,_=bench.launch(profile,'blank',run/'old-ready.json')
        try:time.sleep(1);before=snapshot(profile)
        finally:bench.stop(process)
        dump(run/'before.json',before);status['profile']=str(profile);status['old_executable_sha256']=old_exe_hash
        status['new_install_exit']=install(new,directory);status['new_executable_sha256']=hashlib.sha256((directory/'mypad.exe').read_bytes()).hexdigest();assert status['new_executable_sha256']!=old_exe_hash
        assert snapshot(profile)==before,'Installer changed persisted documents or settings'
        process,_=bench.launch(profile,'blank',run/'new-ready.json')
        try:
            time.sleep(1);after=snapshot(profile);ready=json.loads((run/'new-ready.json').read_text(encoding='utf-8'))['frontend'];assert ready['activeDocument']==before['session']['active'];assert ready['cursor']==before['documents'][before['session']['active']]['cursor']
        finally:bench.stop(process)
        dump(run/'after.json',after);assert after==before,'New application changed recovered text, file formats, trash, cursor, tabs or preferences'
        status.update(state='passed',document_count=len(after['documents']),producer_report=result['report'],checks=['Actual 0.1.0 produced the native file/draft/error-recovery dataset','Preferences and cursor fixture loaded by actual old app','Actual 0.1.1 installer completed over the existing installation','All document fields and nondefault session settings unchanged before and after new-app startup'])
    except Exception as error:status.update(state='failed',error=str(error));raise
    finally:dump(run/'result.json',status)
    print(json.dumps({'passed':True,'report':str(run/'result.json'),'checks':status['checks']}),flush=True)
if __name__=='__main__':main()
