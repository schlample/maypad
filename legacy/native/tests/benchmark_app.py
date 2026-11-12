"""Full native app measurements. No keyboard/mouse injection or foreground APIs."""
import ctypes,hashlib,importlib.util,json,math,os,pathlib,platform,subprocess,time
import psutil
ROOT=pathlib.Path(__file__).resolve().parents[2];EXE=ROOT/'native/bin/mypad.exe'
spec=importlib.util.spec_from_file_location('native_metrics',ROOT/'scripts/benchmark-native.py');metrics=importlib.util.module_from_spec(spec);spec.loader.exec_module(metrics)
def dump(path,value):path.write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding='utf-8')
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'full-native-benchmark-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir()
    result={'state':'running','scope':'Full native UI, Rust SQLite core and actual native Markdown; startup endpoint is automated control readiness, physical keyboard/IME/reboot-cold remain unverified','exe_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'environment':{'windows':platform.win32_ver(),'logical_cpus':psutil.cpu_count(),'physical_cpus':psutil.cpu_count(logical=False),'ram_bytes':psutil.virtual_memory().total},'startup_ms':[],'memory':{},'exits':[]};dump(run/'result.json',result)
    tick=ctypes.WinDLL('kernel32').GetTickCount64;tick.restype=ctypes.c_ulonglong
    user=ctypes.WinDLL('user32');user.GetForegroundWindow.restype=ctypes.c_void_p;user.GetWindowThreadProcessId.argtypes=[ctypes.c_void_p,ctypes.POINTER(ctypes.c_ulong)]
    def observe(process):
        pid=ctypes.c_ulong();user.GetWindowThreadProcessId(user.GetForegroundWindow(),ctypes.byref(pid));assert pid.value!=process.pid,'Owned no-activation app became foreground'
    def launch(case,index,profile=None):
        profile=profile or run/f'{case}-{index}-data';profile.mkdir(exist_ok=True);(profile/'.mypad-test-profile').write_text('mypad-isolated-tests-v1');report=run/f'{case}-{index}.json'
        env=dict(os.environ,MYPAD_DATA_DIR=str(profile),MYPAD_NATIVE_CASE=case,MYPAD_NATIVE_REPORT=str(report));start=tick();process=subprocess.Popen([str(EXE)],env=env,creationflags=subprocess.CREATE_NO_WINDOW)
        end=time.monotonic()+25
        while time.monotonic()<end:
            observe(process)
            if report.exists():
                try:
                    value=json.loads(report.read_text(encoding='utf-8'))
                    assert value['state']in['passed','ready'],value
                    if value.get('pid')==process.pid:return process,value['readyTick']-start
                except (PermissionError,json.JSONDecodeError):pass
            if process.poll()is not None:raise RuntimeError(f'{case}: exited before readiness ({process.returncode})')
            time.sleep(.01)
        process.kill();process.wait();raise TimeoutError(case)
    def exited(process,timeout=20):
        assert process.wait(timeout=timeout)==0;result['exits'].append(process.pid)
    try:
        for index in range(21):
            process,ms=launch('startup',index,run/'warm-data');exited(process);result['startup_ms'].append(ms);dump(run/'result.json',result)
        samples=sorted(result['startup_ms'][1:]);result['automated_warm_p95_ms']=samples[math.ceil(.95*len(samples))-1];print(json.dumps({'stage':'startup','p95_ms':result['automated_warm_p95_ms']}),flush=True)
        for case in ['blank','thirty','markdown']:
            process,ms=launch('benchmark_'+case,0);print(json.dumps({'stage':'memory','case':case,'pid':process.pid,'run':str(run)}),flush=True);dump(run/'live-process.json',{'case':case,'pid':process.pid,'run':str(run)})
            try:
                until=time.monotonic()+10
                while time.monotonic()<until:observe(process);assert process.poll()is None;time.sleep(.05)
                result['memory'][case]=metrics.memory(process.pid);assert result['memory'][case]['private_working_set_mib']is not None;dump(run/'result.json',result)
                if case=='blank':
                    before=metrics.cpu_snapshot(process.pid);start=time.monotonic()
                    while time.monotonic()-start<60:observe(process);assert process.poll()is None;time.sleep(.1)
                    elapsed=time.monotonic()-start;after=metrics.cpu_snapshot(process.pid);cpu=sum(after.get(pid,previous)-previous for pid,previous in before.items());result['idle_cpu']={'seconds':elapsed,'normalized_percent':cpu/elapsed/psutil.cpu_count()*100};dump(run/'result.json',result)
                exited(process,25)
            finally:
                if process.poll()is None:process.kill();process.wait();raise AssertionError('Owned benchmark required forced cleanup')
            print(json.dumps({'stage':'measured','case':case,'memory':result['memory'][case]}),flush=True)
        result['state']='measured';result['overall_acceptance']=False
    except Exception as error:result.update(state='failed',error=repr(error));raise
    finally:dump(run/'result.json',result)
    print(json.dumps({'report':str(run/'result.json'),'p95_ms':result['automated_warm_p95_ms'],'memory':{key:{metric:value[metric]for metric in ['private_working_set_mib','private_commit_mib']}for key,value in result['memory'].items()},'idle_cpu':result['idle_cpu']}),flush=True)
if __name__=='__main__':main()
