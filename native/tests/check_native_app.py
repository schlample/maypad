"""Exercise the compiled native app in a marked profile without activation/input."""
import ctypes,hashlib,json,os,pathlib,sqlite3,subprocess,time
ROOT=pathlib.Path(__file__).resolve().parents[2]
EXE=ROOT/'native/bin/mypad.exe'
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'app-drafts-{time.strftime("%Y%m%dT%H%M%S")}'
    run.mkdir();profile=run/'data';profile.mkdir();(profile/'.mypad-test-profile').write_text('mypad-isolated-tests-v1')
    checks=[];result={'state':'running','exe_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'checks':checks,'runs':[]}
    user=ctypes.WinDLL('user32',use_last_error=True);user.GetForegroundWindow.restype=ctypes.c_void_p
    user.GetWindowThreadProcessId.argtypes=[ctypes.c_void_p,ctypes.POINTER(ctypes.c_ulong)]
    def execute(case):
        report=run/f'{case}.json';env=dict(os.environ,MYPAD_DATA_DIR=str(profile),MYPAD_NATIVE_CASE=case,MYPAD_NATIVE_REPORT=str(report))
        process=subprocess.Popen([str(EXE)],env=env,creationflags=subprocess.CREATE_NO_WINDOW)
        started=time.monotonic();foreground=False
        while process.poll()is None and time.monotonic()-started<45:
            pid=ctypes.c_ulong();user.GetWindowThreadProcessId(user.GetForegroundWindow(),ctypes.byref(pid))
            foreground|=pid.value==process.pid;time.sleep(.025)
        if process.poll()is None:
            process.kill();process.wait();raise AssertionError(f'{case}: owned test process exceeded 45 seconds')
        result['runs'].append({'case':case,'pid':process.pid,'exit_code':process.returncode,'foreground_observed':foreground,'elapsed_ms':(time.monotonic()-started)*1000})
        assert process.returncode==0 and not foreground,result['runs'][-1]
        value=json.loads(report.read_text(encoding='utf-8'));assert value['state']=='passed',value;return value
    try:
        first=execute('drafts');ids=first['documentIds'];assert len(ids)==30 and len(set(ids))==30
        with sqlite3.connect(profile/'mypad.sqlite')as db:
            assert db.execute('PRAGMA integrity_check').fetchone()[0]=='ok'
            rows={row[0]:json.loads(row[1])for row in db.execute('SELECT id,data FROM documents')}
        for index,key in enumerate(ids):assert rows[key]['text']==f'Native draft {index}\n中文😀\n',(index,rows[key])
        checks.append('Thirty native buffers committed exact independently-read Unicode bodies')
        assert first['nativeText']==rows[first['active']]['text'];checks.append('Actual active Scintilla buffer matches its committed document')
        second=execute('restore');assert second['active']==first['active']and second['nativeText']==first['nativeText']and second['cursor']==first['cursor']
        assert second['session']['tabs'][-30:]==ids;checks.append('Normal close/reopen restores all thirty tab identities, active body and cursor')
        fixture=profile/'中文😀.txt';fixture.write_bytes('ORIGINAL 中文\n'.encode('utf-8'));original=fixture.read_bytes()
        unsaved=execute('file_unsaved');assert fixture.read_bytes()==original and unsaved['dirty']
        with sqlite3.connect(profile/'mypad.sqlite')as db:assert json.loads(db.execute('SELECT data FROM documents WHERE id=?',(unsaved['id'],)).fetchone()[0])['text']==unsaved['nativeText']
        checks.append('Native recovery commit leaves the original disk bytes unchanged')
        saved=execute('file_save');assert saved['id']==unsaved['id'];assert fixture.read_bytes().startswith(b'\xff\xfe')and fixture.read_text(encoding='utf-16')==saved['nativeText']
        checks.append('Actual native Save keeps the document identity and writes UTF-16 BOM text')
        searched=execute('search');assert len(searched['checks'])>=7
        checks.extend(searched['checks'])
        import base64
        (profile/'red.png').write_bytes(base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg=='))
        source='# 中文😀 heading\n\n**bold** and `code`\n\n|A|B|\n|---|---|\n|1|2|\n\n![local](red.png)\n\n![remote](http://127.0.0.1:9/not-loaded.png)\n'
        (profile/'preview.md').write_text(source,encoding='utf-8');markdown=execute('markdown');assert markdown['nativeText']==source
        checks.extend(markdown['checks'])
        for case in ['cross_search','zero_navigation','cache','trash']:
            extended=execute(case);checks.extend(extended['checks'])
        full=execute('full_database');checks.extend(full['checks'])
        with sqlite3.connect(profile/'mypad.sqlite')as db:assert json.loads(db.execute('SELECT data FROM documents WHERE id=?',(full['id'],)).fetchone()[0])['text']=='L'*(2*1024*1024)
        (profile/'conflict.txt').write_text('Original fixture',encoding='utf-8');conflict=execute('file_conflict');checks.extend(conflict['checks']);assert (profile/'conflict.txt').read_bytes()==b'External replacement'
        with sqlite3.connect(profile/'mypad.sqlite')as db:assert json.loads(db.execute('SELECT data FROM documents WHERE id=?',(conflict['id'],)).fetchone()[0])['text']==conflict['nativeText']
        (profile/'large.txt').write_bytes(b'x'*(10*1024*1024))
        with (profile/'too-large.txt').open('wb')as fixture:fixture.truncate(51*1024*1024)
        large=execute('large_file');checks.extend(large['checks'])
        checks.append('All owned test processes exited normally; 25 ms sampling observed no foreground acquisition')
        result['state']='passed'
    except Exception as error:result.update(state='failed',error=repr(error));raise
    finally:(run/'result.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps({'state':result['state'],'checks':len(checks),'report':str(run/'result.json')}))
if __name__=='__main__':main()
