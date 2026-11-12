"""Measure the real Release process group; no GUI injection or renderer mocks.

Startup is an upper bound measured when the actual editor and native window hooks
have initialized and the opt-in ready marker reaches disk. Fresh-profile launches
are reported separately; they are not claimed to be OS-reboot cold starts.
"""
import argparse, hashlib, json, math, os, pathlib, platform, sqlite3, subprocess, sys, time, uuid
import psutil

ROOT = pathlib.Path(__file__).resolve().parents[1]
EXE = ROOT / 'src-tauri/target/x86_64-pc-windows-msvc/release/mypad.exe'
JOB = ROOT / 'output/jobs/mypad-implementation-20261111'
MIB = 1024 * 1024

def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2), encoding='utf-8')

def seed(directory, fixture):
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / 'mypad.sqlite'
    if path.exists(): return
    c = sqlite3.connect(path)
    c.executescript('CREATE TABLE documents(id TEXT PRIMARY KEY, version INTEGER NOT NULL, data TEXT NOT NULL); CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);')
    ids = []
    for i in range(30 if fixture == 'thirty' else 1):
        identity = str(uuid.uuid4()); ids.append(identity)
        text = '' if fixture == 'blank' else f'Draft {i:02d}\n' + 'sample text\n' * 5000
        if fixture == 'thirty': text = text[:50*1024].ljust(50*1024, ' ')
        if fixture == 'markdown':
            paragraph = 'This is a local Markdown paragraph with **bold** and `inline code`. ' * 5 + '\n\n'
            text = '# MyPad benchmark\n\n| Item | State |\n| --- | --- |\n| Local text | Ready |\n\n'
            text = (text + paragraph * 1000)[:200*1024].ljust(200*1024, ' ')
        d = {'id':identity,'text':text,'customTitle':f'Draft {i:02d}' if text else '', 'mode':'markdown' if fixture=='markdown' else 'text','path':None,'encoding':'UTF-8','bom':False,'lineEnding':'CRLF','mixed':False,'fingerprint':None,'version':1,'savedText':'','modifiedAt':int(time.time()*1000),'pinned':False,'deletedAt':None,'cursor':0,'large':False,'displayTitle':f'Draft {i:02d}' if text else '未命名'}
        c.execute('INSERT INTO documents VALUES(?,?,?)', (identity,1,json.dumps(d,ensure_ascii=False)))
    session = {'tabs':ids,'active':ids[0],'sidebar':False,'theme':'light','wrap':True,'lineNumbers':False,'fontSize':15,'recent':[]}
    c.execute('INSERT INTO settings VALUES(?,?)', ('session',json.dumps(session))); c.commit(); c.close()

def launch(directory, fixture, marker):
    seed(directory / 'data', fixture)
    marker.unlink(missing_ok=True)
    env = dict(os.environ, MYPAD_DATA_DIR=str(directory/'data'), WEBVIEW2_USER_DATA_FOLDER=str(directory/'webview'), MYPAD_BENCHMARK_FILE=str(marker))
    env.pop('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS', None)
    started = time.perf_counter()
    process = subprocess.Popen([str(EXE)], env=env, cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    deadline = started + 20
    while time.perf_counter() < deadline:
        if process.poll() is not None: raise RuntimeError(f'Application exited before readiness: {process.returncode}')
        if marker.exists():
            try:
                value=json.loads(marker.read_text())
                if value.get('pid') == process.pid: return process, round((time.perf_counter()-started)*1000,3)
            except (json.JSONDecodeError,PermissionError): pass
        time.sleep(.01)
    process.terminate(); process.wait(timeout=5)
    raise TimeoutError('Editor did not signal readiness within 20 seconds')

def group(pid):
    parent=psutil.Process(pid)
    return [parent,*parent.children(recursive=True)]

def memory(pid):
    rows=[]; errors=[]
    for p in group(pid):
        try:
            info=p.memory_full_info();row={'pid':p.pid,'name':p.name(),'uss_bytes':info.uss,'private_commit':info.private,'working_set':info.rss}
            try:row['executable']=p.exe()
            except psutil.Error:row['executable']=None
            rows.append(row)
        except psutil.NoSuchProcess: continue
        except psutil.Error as e: errors.append({'pid':p.pid,'error':str(e)})
    result={'uss_mib':None if errors else round(sum(r['uss_bytes'] for r in rows)/MIB,3),'private_commit_mib':None if errors else round(sum(r['private_commit'] for r in rows)/MIB,3),'processes':rows,'errors':errors}
    try:
        observed=subprocess.run([sys.executable,str(ROOT/'scripts/windows_memory.py'),'--pids',','.join(str(r['pid'])for r in rows)],capture_output=True,encoding='utf-8',timeout=10,check=True);counters=json.loads(observed.stdout)
        if {int(r['IDProcess'])for r in counters}!={r['pid']for r in rows}:raise RuntimeError('PDH process coverage mismatch')
        result.update(private_working_set_mib=round(sum(int(r['WorkingSetPrivate'])for r in counters)/MIB,3),windows_counters=counters,private_working_set_source='Windows PDH Process/Working Set - Private');return result
    except Exception as error:result['pdh_error']=str(error)
    try:
        condition=' OR '.join(f'IDProcess={r["pid"]}' for r in rows)
        command="$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new(); Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter '"+condition+"' | Select-Object IDProcess,WorkingSetPrivate,PrivateBytes | ConvertTo-Json -Compress"
        observed=subprocess.run(['powershell.exe','-NoProfile','-NonInteractive','-Command',command],capture_output=True,encoding='utf-8',errors='replace',timeout=15,check=True)
        counters=json.loads(observed.stdout.lstrip('\ufeff'));counters=counters if isinstance(counters,list) else [counters]
        if {int(r['IDProcess']) for r in counters}!={r['pid'] for r in rows}:raise RuntimeError('Process counter coverage mismatch')
        result['private_working_set_mib']=round(sum(int(r['WorkingSetPrivate']) for r in counters)/MIB,3)
        result['windows_counters']=counters;result['private_working_set_source']='Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate'
    except Exception as error:result['private_working_set_mib']=None;result['counter_error']=str(error)
    return result

def cpu_snapshot(pid):
    result={}
    for p in group(pid):
        try:
            t=p.cpu_times(); result[p.pid]=t.user+t.system
        except psutil.NoSuchProcess: pass
    return result

def stop(process):
    if process.poll() is not None: return
    children=group(process.pid)[1:]
    process.terminate(); process.wait(timeout=5)
    _,alive=psutil.wait_procs(children,timeout=5)
    alive=[p for p in alive if p.is_running()]
    if alive: raise RuntimeError(f'Owned WebView2 processes did not exit: {[p.pid for p in alive]}')

def main():
    global EXE
    parser=argparse.ArgumentParser();parser.add_argument('--mode',choices=['startup','memory'],required=True);parser.add_argument('--fixture',choices=['blank','thirty','markdown'],default='blank');parser.add_argument('--interactive',action='store_true');parser.add_argument('--cpu-seconds',type=int,default=0);parser.add_argument('--profile-root',type=pathlib.Path);parser.add_argument('--executable',type=pathlib.Path);parser.add_argument('--ui-window-seconds',type=int,default=0)
    args=parser.parse_args(); run=JOB/f"benchmark-{args.mode}-{args.fixture}-{time.strftime('%Y%m%dT%H%M%S')}";run.mkdir(parents=True)
    if args.executable: EXE=args.executable.resolve()
    profile_root = args.profile_root / run.name if args.profile_root else run
    profile_root.mkdir(parents=True,exist_ok=True)
    result={'mode':args.mode,'fixture':args.fixture,'executable_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'environment':{'windows':platform.win32_ver(),'cpu':platform.processor(),'logical_cpus':psutil.cpu_count(),'physical_cpus':psutil.cpu_count(logical=False),'ram_bytes':psutil.virtual_memory().total,'psutil':psutil.__version__},'startup_method':'actual editor/native-hook ready marker; parent detection is an upper bound','directory':str(run)}
    result['runtime_profile_root']=str(profile_root)
    if EXE.stem=='startup_probe':result['startup_method']='minimal textarea PageLoadEvent::Finished; diagnostic only, not product acceptance'
    write_json(run/'result.json',result)
    if args.mode=='startup':
        samples=[]
        for i in range(21):
            p,ms=launch(profile_root/'warm','blank',run/'ready.json')
            try: time.sleep(.6)
            finally: stop(p)
            samples.append(ms);write_json(run/'samples.json',samples);write_json(run/f'ready-{i:02d}.json',json.loads((run/'ready.json').read_text()));print(json.dumps({'sample':i,'ready_ms':ms}),flush=True)
        values=sorted(samples[1:]);result['initial_profile_ms']=samples[0];result['warm_samples_ms']=samples[1:];result['warm_p95_ms']=values[math.ceil(len(values)*.95)-1]
        fresh=[]
        for i in range(5):
            p,ms=launch(profile_root/f'fresh-{i}','blank',run/'ready.json')
            try: time.sleep(.6)
            finally: stop(p)
            fresh.append(ms)
        result['fresh_profile_samples_ms']=fresh;result['os_reboot_cold_start']='not measured'
    else:
        p,ms=launch(profile_root,args.fixture,run/'ready.json');write_json(run/'live-process.json',{'pid':p.pid,'ready_ms':ms,'interaction_marker':str(run/'interactions-done')});print(json.dumps({'pid':p.pid,'run':str(run),'ready_ms':ms}),flush=True)
        try:
            if args.interactive:
                end=time.monotonic()+240
                while not (run/'interactions-done').exists():
                    if p.poll() is not None: raise RuntimeError('Application exited during interaction')
                    if time.monotonic()>end: raise TimeoutError('Interactions were not verified within 240 seconds')
                    time.sleep(.2)
                result['interactions_verified']=json.loads((run/'interactions-done').read_text())
            time.sleep(10);result['memory']=memory(p.pid);print(json.dumps({'memory':result['memory']}),flush=True)
            if args.cpu_seconds:
                baseline=cpu_snapshot(p.pid);latest=dict(baseline);started=time.monotonic()
                while time.monotonic()-started<args.cpu_seconds:
                    time.sleep(1);latest.update(cpu_snapshot(p.pid))
                elapsed=time.monotonic()-started;cpu=sum(value-baseline.get(pid,0) for pid,value in latest.items())
                result['idle_cpu']={'seconds':elapsed,'machine_normalized_percent':cpu/elapsed/psutil.cpu_count()*100,'group_cpu_seconds':cpu}
            if args.ui_window_seconds:
                complete=run/'ui-complete.json';session={'pid':p.pid,'completion_file':str(complete),'profile':str(profile_root)};write_json(run/'ui-session.json',session);print(json.dumps({'ui_session_ready':session}),flush=True)
                end=time.monotonic()+args.ui_window_seconds
                while p.poll() is None and not complete.exists() and time.monotonic()<end:time.sleep(.2)
                result['ui_outcome']=json.loads(complete.read_text(encoding='utf-8')) if complete.exists() else {'state':'not_verified','reason':'UI observation interval ended'}
        finally: stop(p)
    write_json(run/'result.json',result);print(json.dumps({'completed':str(run/'result.json'),'summary':{k:result[k] for k in ['warm_p95_ms','initial_profile_ms','fresh_profile_samples_ms','memory','idle_cpu'] if k in result}}),flush=True)

if __name__=='__main__':main()
