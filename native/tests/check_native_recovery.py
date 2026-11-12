"""Owned-process crash tests with independent SQLite body checks."""
import hashlib,json,os,pathlib,sqlite3,subprocess,time
ROOT=pathlib.Path(__file__).resolve().parents[2];EXE=ROOT/'native/bin/mypad.exe'
def read(path):
    try:return json.loads(path.read_text(encoding='utf-8'))
    except (FileNotFoundError,PermissionError,json.JSONDecodeError):return None
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'recovery-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();result={'state':'running','exe_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'cases':[]}
    try:
        for case in ['acknowledged','streaming']:
            data=run/case;data.mkdir();(data/'.mypad-test-profile').write_text('mypad-isolated-tests-v1');report=data/'progress.json';env=dict(os.environ,MYPAD_DATA_DIR=str(data),MYPAD_NATIVE_CASE=case,MYPAD_NATIVE_REPORT=str(report));process=subprocess.Popen([str(EXE)],env=env,creationflags=subprocess.CREATE_NO_WINDOW);deadline=time.monotonic()+12
            try:
                while True:
                    value=read(report);assert process.poll()is None
                    if value and value['state']=='ready'and(case=='acknowledged'or(value['step']>=220 and(data/'confirmed.jsonl').exists())):break
                    assert time.monotonic()<deadline;time.sleep(.01)
                process.kill();process.wait(timeout=5)
            finally:
                if process.poll()is None:process.kill();process.wait()
            with sqlite3.connect(data/'mypad.sqlite')as db:
                assert db.execute('PRAGMA integrity_check').fetchone()[0]=='ok';stored=json.loads(db.execute('SELECT data FROM documents WHERE id=?',(value['id'],)).fetchone()[0])
            row={'case':case,'pid':process.pid,'terminated_by_parent':True,'committed_version':stored['version'],'body_sha256':hashlib.sha256(stored['text'].encode()).hexdigest()}
            if case=='acknowledged':assert stored['text']==value['text']and stored['version']==value['version']and stored['cursor']==value['cursor']
            else:
                confirmations=[json.loads(line)for line in(data/'confirmed.jsonl').read_text(encoding='utf-8').splitlines()];confirmed=[item for item in confirmations if item['id']==value['id']];assert confirmed
                last=confirmed[-1];assert stored['version']>=last['version']and stored['text'].startswith(last['data']['text'])
                lines=stored['text'].splitlines();assert stored['text']==''.join(f'step {index} 中文😀\n'for index in range(1,len(lines)+1));row.update(observed_input_steps=value['step'],committed_steps=len(lines),last_acknowledged_version=last['version'],observed_unconfirmed_steps=max(0,value['step']-len(lines)))
            restore=data/'restore.json';env.update(MYPAD_NATIVE_CASE='restore',MYPAD_NATIVE_REPORT=str(restore));reopened=subprocess.Popen([str(EXE)],env=env,creationflags=subprocess.CREATE_NO_WINDOW)
            try:assert reopened.wait(timeout=10)==0
            finally:
                if reopened.poll()is None:reopened.kill();reopened.wait()
            restored=read(restore);assert restored['state']=='passed'and restored['active']==value['id']and restored['nativeText']==stored['text'];row['native_reopen_exact']=True;result['cases'].append(row)
        result['state']='passed'
    except Exception as error:result.update(state='failed',error=repr(error));raise
    finally:(run/'result.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps({'state':result['state'],'report':str(run/'result.json'),'cases':result['cases']}))
if __name__=='__main__':main()
