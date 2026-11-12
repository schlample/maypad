"""Interrupt actual continuous edits, validate native restoration and writer lock.

Runs only explicitly marked disposable profiles. The locked case intentionally
blocks SQLite commits; it is reported separately from normal autosave behavior.
"""
import argparse,hashlib,json,os,pathlib,sqlite3,subprocess,time
from importlib.util import module_from_spec,spec_from_file_location
ROOT=pathlib.Path(__file__).resolve().parents[1];JOB=ROOT/'output/jobs/mypad-implementation-20261111';EXE=ROOT/'src-tauri/target/x86_64-pc-windows-msvc/release/mypad.exe'
spec=spec_from_file_location('native_benchmark',ROOT/'scripts/benchmark-native.py');bench=module_from_spec(spec);spec.loader.exec_module(bench)
BASELINE='CONFIRMED 中文😀\n'
def dump(path,value):path.write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding='utf-8')
def wait_report(process,path,phase,children,timeout=30):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        if process.poll() is None:
            for child in bench.group(process.pid)[1:]:children[child.pid]=child
        try:
            report=json.loads(path.read_text(encoding='utf-8'))
            if report.get('phase')=='failed':raise RuntimeError(report.get('error','App scenario failed'))
            if report.get('phase')==phase:return report
        except (FileNotFoundError,PermissionError,json.JSONDecodeError):pass
        if process.poll() is not None:raise RuntimeError(f'Application exited before {phase}: {process.returncode}')
        time.sleep(.01)
    raise TimeoutError(f'Missing native report: {phase}; last report: {path.read_text(encoding="utf-8") if path.exists() else "absent"}')
def run_case(run,locked):
    name=f'interruption-{int(locked)}-{time.time_ns()}';profile=pathlib.Path(os.environ['LOCALAPPDATA'])/'MyPadValidation'/name;data=profile/'data';data.mkdir(parents=True);(data/'.mypad-test-profile').write_text('mypad-isolated-tests-v1');report=profile/'report.json'
    env=dict(os.environ,MYPAD_DATA_DIR=str(data),WEBVIEW2_USER_DATA_FOLDER=str(profile/'webview'),MYPAD_ACCEPTANCE_CASE='interruption',MYPAD_ACCEPTANCE_REPORT=str(report));env.pop('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS',None)
    process=subprocess.Popen([str(EXE)],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);children={};lock=None;duplicate=None
    result={'locked_storage':locked,'profile':str(profile),'pid':process.pid}
    try:
        baseline=wait_report(process,report,'interrupt-start',children)
        alias=data/'..'/'data';duplicate_marker=profile/'duplicate-ready.json';duplicate_env=dict(env,MYPAD_DATA_DIR=str(alias),MYPAD_BENCHMARK_FILE=str(duplicate_marker));duplicate_env.pop('MYPAD_ACCEPTANCE_CASE',None)
        duplicate=subprocess.Popen([str(EXE)],env=duplicate_env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        assert duplicate.wait(timeout=10)==0 and not duplicate_marker.exists(),'A second process initialized the same workspace'
        assert process.poll() is None,'The original writer exited';result['duplicate_alias_writer_rejected']=True
        if locked:lock=sqlite3.connect(data/'mypad.sqlite');lock.execute('BEGIN IMMEDIATE')
        (profile/'continue-interrupt-start').write_text(str(process.pid));started=time.monotonic()
        # A background WebView may throttle the test's 20 ms timers. Keep an
        # explicit bound and record actual renderer timestamps rather than
        # assuming that 75 asynchronous steps always finish in 1.5 seconds.
        latest=wait_report(process,report,'interrupt-kill',children,timeout=100);input_seconds=time.monotonic()-started
        dump(run/f'input-locked-{str(locked).lower()}.json',latest)
        assert latest['recordCount']==75 and latest['currentVersion']>baseline['currentVersion']
        assert latest['currentVersion']-baseline['currentVersion']==75,'Input/version mapping changed; do not infer confirmation from record counts'
        killed=time.monotonic();bench.stop(process);result['interruption_stop_seconds']=time.monotonic()-killed
        if lock:lock.rollback();lock.close();lock=None
        with sqlite3.connect(data/'mypad.sqlite') as db:
            assert db.execute('PRAGMA integrity_check').fetchone()[0]=='ok';rows=db.execute('SELECT version,data FROM documents').fetchall();assert len(rows)==1
            version,value=rows[0];document=json.loads(value);assert version==document['version'] and version>=latest['acknowledgedVersion'];text=document['text'];assert text.startswith(BASELINE)
            count=len(text[len(BASELINE):].splitlines());assert text==BASELINE+''.join(f'INPUT {i} 中文😀\n' for i in range(count));assert 0<=count<=75
            confirmed_count=latest['acknowledgedVersion']-baseline['currentVersion'];assert 0<=confirmed_count<=count and version-baseline['currentVersion']==count
            confirmed_body=BASELINE+''.join(f'INPUT {i} 中文😀\n'for i in range(confirmed_count));assert text.startswith(confirmed_body)
            if locked:assert text==BASELINE,'A blocked transaction unexpectedly replaced the confirmed body'
        expected_hash=hashlib.sha256(text.encode('utf-8')).hexdigest();ticks=latest['inputTimesMs'];assert len(ticks)==75 and all(b>=a for a,b in zip(ticks,ticks[1:]));result.update(confirmed_version=version,last_reported_ack_version=latest['acknowledgedVersion'],confirmed_body_sha256=hashlib.sha256(confirmed_body.encode('utf-8')).hexdigest(),generated_records=75,recovered_records=count,unconfirmed_records_lost=75-count,input_seconds=input_seconds,loss_window_estimate_seconds=(75-count)*input_seconds/75,lost_input_span_ms=ticks[-1]-ticks[count] if count<75 else 0,last_input_to_report_ms=latest['reportTimeMs']-ticks[-1],body_sha256=expected_hash)
        env['MYPAD_ACCEPTANCE_CASE']='recovery-verify';process=subprocess.Popen([str(EXE)],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);children={}
        restored=wait_report(process,report,'complete',children);assert restored['textSha256']==expected_hash and restored['recordCount']==count
        assert process.wait(timeout=10)==0;_,alive=bench.psutil.wait_procs(list(children.values()),timeout=10);assert not alive
        result.update(state='passed',native_editor_restored_exact_body=True,restart_normal_close_and_children_exit=True,integrity_check='ok')
    finally:
        if lock:lock.rollback();lock.close()
        if duplicate and duplicate.poll() is None:bench.stop(duplicate)
        if process.poll() is None:bench.stop(process)
    return result
def main():
    global EXE
    parser=argparse.ArgumentParser();parser.add_argument('--executable',type=pathlib.Path);parser.add_argument('--case',choices=['both','normal','locked'],default='both');args=parser.parse_args()
    if args.executable:EXE=args.executable.resolve()
    run=JOB/f'native-recovery-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();result={'state':'running','executable_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'cases':[],'scope':'Programmatic continuous native editor edits and process termination; not physical power loss or Windows IME'};dump(run/'status.json',result)
    try:
        for locked in ([False,True] if args.case=='both' else [args.case=='locked']):result['cases'].append(run_case(run,locked));dump(run/'result.json',result);print(json.dumps(result['cases'][-1]),flush=True)
        result['state']='passed'
    except Exception as error:result.update(state='failed',error=str(error));raise
    finally:dump(run/'result.json',result)
    print(json.dumps({'passed':True,'report':str(run/'result.json')}),flush=True)
if __name__=='__main__':main()
