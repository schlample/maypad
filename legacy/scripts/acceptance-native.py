"""Collect real Release integration results in a marked disposable profile.

The app executes a fixed built-in scenario. This collector does not inject GUI
input or arbitrary JavaScript, and it independently checks SQLite/files afterwards.
"""
import argparse, base64, hashlib, json, os, pathlib, socket, sqlite3, stat, subprocess, time
import psutil
from importlib.util import module_from_spec,spec_from_file_location
ROOT=pathlib.Path(__file__).resolve().parents[1]
JOB=ROOT/'output/jobs/mypad-implementation-20261111'
EXE=ROOT/'src-tauri/target/x86_64-pc-windows-msvc/release/mypad.exe'
spec=spec_from_file_location('native_benchmark',ROOT/'scripts/benchmark-native.py');benchmark=module_from_spec(spec);spec.loader.exec_module(benchmark)
def dump(path,value):path.write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding='utf-8')
def main():
    global EXE
    p=argparse.ArgumentParser();p.add_argument('--scenario',choices=['roundtrip','performance','large-files','bulk-drafts','offline'],required=True);p.add_argument('--memory-stages',action='store_true');p.add_argument('--executable',type=pathlib.Path);args=p.parse_args()
    if args.executable:EXE=args.executable.resolve()
    name=f'native-acceptance-{args.scenario}-{time.strftime("%Y%m%dT%H%M%S")}'
    evidence=JOB/name;evidence.mkdir(parents=True)
    profile=pathlib.Path(os.environ['LOCALAPPDATA'])/'MyPadValidation'/name
    data=profile/'data';data.mkdir(parents=True);(data/'.mypad-test-profile').write_text('mypad-isolated-tests-v1')
    fixtures=profile/'fixtures';fixtures.mkdir();readonly=fixtures/'readonly.txt';readonly.write_text('protected fixture',encoding='utf-8');readonly.chmod(stat.S_IREAD)
    fixture_hashes={}
    if args.scenario=='large-files':
        header='中文😀\n'.encode('utf-8')
        for name,size,pattern in [('短行10MiB.txt',10*1024*1024,b'line 0123456789\n'),('长行10MiB.txt',10*1024*1024,b'L'),('中文12MiB.txt',12*1024*1024,'中文\n'.encode('utf-8'))]:
            body=header+pattern*((size-len(header))//len(pattern));body+=b' '*(size-len(body));path=fixtures/name;path.write_bytes(body);fixture_hashes[name]=hashlib.sha256(body).hexdigest()
        with (fixtures/'超界50MiB.txt').open('wb') as handle:handle.seek(50*1024*1024);handle.write(b'!')
    report=profile/'report.json';env=dict(os.environ,MYPAD_DATA_DIR=str(data),WEBVIEW2_USER_DATA_FOLDER=str(profile/'webview'),MYPAD_BENCHMARK_FILE=str(profile/'ready.json'),MYPAD_ACCEPTANCE_CASE=args.scenario,MYPAD_ACCEPTANCE_REPORT=str(report));env.pop('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS',None)
    env['MYPAD_DIAGNOSTIC_STAGES']='1' if args.memory_stages else '0'
    if args.scenario=='offline':env['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']='--proxy-server=http://127.0.0.1:9 --disable-background-networking'
    if args.scenario=='offline':
        with socket.socket() as probe:
            probe.settimeout(.5);assert probe.connect_ex(('127.0.0.1',9))!=0,'Offline proxy test port is unexpectedly in use'
    process=subprocess.Popen([str(EXE)],env=env,cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    status={'pid':process.pid,'profile':str(profile),'evidence':str(evidence),'executable_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'state':'running','diagnostic_pauses':args.memory_stages,'scope':'real native app model/editor/IPC/storage integration; no OS picker or physical IME automation'}
    dump(evidence/'status.json',status);print(json.dumps(status),flush=True)
    last='';memory={};finished=None;deadline=time.monotonic()+240;children={};race_replaced=False;offline_proxy_observed=False
    try:
        while time.monotonic()<deadline:
            if process.poll() is None:
                for child in benchmark.group(process.pid)[1:]:
                    children[child.pid]=child
                    if args.scenario=='offline' and '--proxy-server=http://127.0.0.1:9' in child.cmdline():offline_proxy_observed=True
            if not report.exists():
                if process.poll() is not None:raise RuntimeError(f'App exited before integration completed: {process.returncode}')
                time.sleep(.1);continue
            try:r=json.loads(report.read_text(encoding='utf-8'))
            except (json.JSONDecodeError,PermissionError):time.sleep(.1);continue
            phase=r.get('phase')
            if phase!=last:print(json.dumps({'phase':phase,'checks':len(r.get('checks',[]))}),flush=True);last=phase;dump(evidence/'app-report.json',r)
            if phase=='watcher-race' and not race_replaced:
                target=fixtures/'watcher-race.txt';end=time.monotonic()+5
                while time.monotonic()<end:
                    try:
                        if target.read_text(encoding='utf-8')=='LOCAL_RACE 中文😀':break
                    except OSError:pass
                    time.sleep(.002)
                else:raise RuntimeError('Did not observe own save for immediate external replacement')
                replacement=fixtures/'external-replacement.tmp';replacement.write_text('EXTERNAL_RACE',encoding='utf-8');os.replace(replacement,target)
                race_replaced=True
            if phase in ['thirty-memory','after-edits','after-search','markdown-memory','markdown-closed'] and phase not in memory:
                time.sleep(10)
                current=json.loads(report.read_text(encoding='utf-8'))
                if current.get('phase')!=phase:raise RuntimeError('Memory fixture changed before collection')
                memory[phase]=benchmark.memory(process.pid)
                dump(evidence/f'memory-{phase}-raw.json',memory[phase])
                if json.loads(report.read_text(encoding='utf-8')).get('phase')!=phase:raise RuntimeError('Memory fixture changed during collection')
                dump(evidence/'memory.json',memory)
                (profile/f'continue-{phase}').write_text(str(process.pid),encoding='utf-8')
            if phase=='failed':raise RuntimeError(r.get('error','App integration failed'))
            if phase=='complete':finished=r;break
            time.sleep(.1)
        if not finished:raise TimeoutError('Native integration did not complete within 240 seconds')
        exit_code=process.wait(timeout=10)
        if exit_code!=0:raise RuntimeError(f'Native close ended with code {exit_code}')
        _,alive=psutil.wait_procs(list(children.values()),timeout=10)
        if alive:raise RuntimeError(f'Owned children remained after normal close: {[p.pid for p in alive]}')
        c=sqlite3.connect(data/'mypad.sqlite');integrity=c.execute('PRAGMA integrity_check').fetchone()[0]
        rows=c.execute('SELECT id,version,data FROM documents').fetchall();records=[(identity,version,json.loads(value))for identity,version,value in rows]
        assert integrity=='ok';assert all(d['id']==identity and d['version']==version for identity,version,d in records)
        independent={'integrity_check':integrity,'document_count':len(records),'record_versions_match':True,'normal_close_exit':exit_code,'owned_children_exited':True}
        if args.scenario=='roundtrip':
            assert (fixtures/'原始文本.txt').read_bytes().startswith(b'\xff\xfe')
            assert '本地修改😀' in (fixtures/'原始文本.txt').read_text(encoding='utf-16')
            assert (fixtures/'另存为.md').read_text(encoding='utf-8')=='external content'
            assert readonly.read_text(encoding='utf-8')=='protected fixture'
            if (fixtures/'watcher-race.txt').exists():assert (fixtures/'watcher-race.txt').read_text(encoding='utf-8')=='EXTERNAL_RACE'
            assert any(d['text']=='Q'*(1024*1024)+' recovered' for _,_,d in records)
            independent.update(native_file_bytes_verified=True,external_content_preserved=True,readonly_original_preserved=True,post_capacity_retry_exact=True)
        elif args.scenario=='large-files':
            assert all(hashlib.sha256((fixtures/name).read_bytes()).hexdigest()==digest for name,digest in fixture_hashes.items())
            file_records=[d for _,_,d in records if d.get('path')];assert len(file_records)==3 and all(d['text'].endswith('RECOVERED中文😀') for d in file_records)
            independent.update(large_originals_unchanged=True,three_large_recovery_copies_verified=True)
        elif args.scenario=='offline':
            expected='# Offline\n\n| 项目 | 状态 |\n| --- | --- |\n| 本地 | 中文😀 |\n\n- [ ] 核对\n';assert (fixtures/'offline.txt').read_text(encoding='utf-8')==expected and finished['networkUnavailable'] is True
            assert offline_proxy_observed and any(d['text']==expected and d.get('path','').endswith('offline.txt') for _,_,d in records);independent.update(external_http_unavailable=True,browser_proxy_argument_verified=True,local_file_and_sqlite_verified=True,scope='Process-scoped unusable proxy; system network settings were not changed; not a physical adapter-disconnect test')
        elif args.scenario=='bulk-drafts':
            ids=set(finished['documentIds']);drafts=[d for identity,_,d in records if identity in ids];assert len(ids)==500 and len(drafts)==500
            assert {d['text']for d in drafts}=={'\t   \n \t',*(f'NATIVE-BULK-{i}\nÄPFEL-{i}\n中文😀'for i in range(1,500))};independent['five_hundred_native_bodies_verified']=True
            before_restart_session=json.loads(c.execute("SELECT value FROM settings WHERE key='session'").fetchone()[0]);initial_id=next(identity for identity,_,_ in records if identity not in ids);assert before_restart_session['tabs']==[initial_id,*finished['documentIds'][1:],finished['documentIds'][0]]
        else:
            ids=set(finished['documentIds']);assert len(ids)==30
            drafts=[d for identity,_,d in records if identity in ids];assert len(drafts)==30 and all(len(d['text'])==50*1024 for d in drafts)
            independent['thirty_50k_drafts_verified']=True
        c.close();status.update(state='passed',independent=independent,app_report=finished,memory=memory)
        if args.scenario=='bulk-drafts':
            env['MYPAD_ACCEPTANCE_CASE']='bulk-verify';process=subprocess.Popen([str(EXE)],env=env,cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);children={};end=time.monotonic()+30
            while time.monotonic()<end:
                if process.poll() is None:
                    for child in benchmark.group(process.pid)[1:]:children[child.pid]=child
                try:restarted=json.loads(report.read_text(encoding='utf-8'))
                except (json.JSONDecodeError,PermissionError):time.sleep(.02);continue
                if restarted.get('scenario')=='bulk-verify' and restarted.get('phase')=='failed':raise RuntimeError(restarted.get('error','Bulk restart failed'))
                if restarted.get('scenario')=='bulk-verify' and restarted.get('phase')=='complete':break
                if process.poll() is not None:raise RuntimeError('Bulk restart exited before verification')
                time.sleep(.02)
            else:raise TimeoutError('Bulk restart did not complete')
            assert process.wait(timeout=10)==0;_,alive=psutil.wait_procs(list(children.values()),timeout=10);assert not alive;status['restart_report']=restarted;independent['native_metadata_only_restart_verified']=True
            with sqlite3.connect(data/'mypad.sqlite') as restored_db:assert json.loads(restored_db.execute("SELECT value FROM settings WHERE key='session'").fetchone()[0])==before_restart_session
            independent['tab_order_and_session_restored']=True
        if args.scenario=='performance':
            measured={'thirty_memory_mib':memory['thirty-memory']['private_working_set_mib'],'markdown_memory_mib':memory['markdown-memory']['private_working_set_mib'],'cached_switch_p95_ms':finished['metrics']['cached_switch_ms']['p95'],'programmatic_edit_p95_ms':finished['metrics']['edit_to_frame_ms']['p95'],'literal_search_max_ms':finished['metrics']['literal_search_ms']['max']}
            limits={'thirty_memory_mib':220,'markdown_memory_mib':280,'cached_switch_p95_ms':100,'programmatic_edit_p95_ms':50,'literal_search_max_ms':300}
            status['performance_gates']={name:{'actual':value,'limit':limits[name],'passed':value is not None and value<=limits[name]}for name,value in measured.items()};status['performance_budgets_passed']=all(gate['passed']for gate in status['performance_gates'].values());status['input_limit']='Programmatic metric only; physical Windows IME remains a separate acceptance gate'
        dump(evidence/'result.json',status);print(json.dumps({'integration_passed':True,'performance_budgets_passed':status.get('performance_budgets_passed'),'report':str(evidence/'result.json'),'checks':len(finished['checks'])}),flush=True)
    except Exception as error:
        status.update(state='failed',error=str(error));dump(evidence/'result.json',status);raise
    finally:
        readonly.chmod(stat.S_IREAD|stat.S_IWRITE)
        if process.poll() is None:benchmark.stop(process)
        dump(evidence/'status.json',status)
if __name__=='__main__':main()
