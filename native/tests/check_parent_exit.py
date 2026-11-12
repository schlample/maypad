"""Verify the product's Windows job actually kills a CPU-active helper on crash."""
import ctypes,hashlib,json,os,pathlib,subprocess,time
import psutil
ROOT=pathlib.Path(__file__).resolve().parents[2];EXE=ROOT/'native/bin/mypad.exe'
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'parent-exit-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();data=run/'data';data.mkdir();(data/'.mypad-test-profile').write_text('mypad-isolated-tests-v1');report=run/'ready.json';env=dict(os.environ,MYPAD_DATA_DIR=str(data),MYPAD_NATIVE_CASE='busy_parent_exit',MYPAD_NATIVE_REPORT=str(report));parent=subprocess.Popen([str(EXE)],env=env,creationflags=subprocess.CREATE_NO_WINDOW);result={'state':'running','exe_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest()};helper=None
    try:
        end=time.monotonic()+10
        while time.monotonic()<end:
            assert parent.poll()is None
            try:value=json.loads(report.read_text(encoding='utf-8'))
            except (FileNotFoundError,PermissionError,json.JSONDecodeError):time.sleep(.01);continue
            assert value['state']=='ready',value;pid=value['helper']['last_pid'];helper=psutil.Process(pid);assert helper.ppid()==parent.pid;break
        assert helper is not None
        baseline=sum(helper.cpu_times()[:2]);deadline=time.monotonic()+.8
        while sum(helper.cpu_times()[:2])-baseline<.03:
            assert time.monotonic()<deadline;time.sleep(.01)
        result.update(parent_pid=parent.pid,helper_pid=helper.pid,observed_helper_cpu_seconds=sum(helper.cpu_times()[:2])-baseline)
        kernel=ctypes.WinDLL('kernel32',use_last_error=True);kernel.OpenProcess.argtypes=[ctypes.c_ulong,ctypes.c_int,ctypes.c_ulong];kernel.OpenProcess.restype=ctypes.c_void_p;kernel.WaitForSingleObject.argtypes=[ctypes.c_void_p,ctypes.c_ulong];kernel.CloseHandle.argtypes=[ctypes.c_void_p]
        owned=kernel.OpenProcess(0x100000,False,helper.pid);assert owned
        try:
            parent.kill();parent.wait(timeout=5);assert kernel.WaitForSingleObject(owned,5000)==0
        finally:kernel.CloseHandle(owned)
        helper.wait(timeout=5);assert not helper.is_running()
        result.update(state='passed',parent_terminated_by_test=True,helper_exited_via_job=True)
    except Exception as error:result.update(state='failed',error=repr(error));raise
    finally:
        if parent.poll()is None:parent.kill();parent.wait()
        if helper is not None and helper.is_running():helper.kill();helper.wait(timeout=5);result['forced_helper_cleanup']=True
        (run/'result.json').write_text(json.dumps(result,indent=2))
    print(json.dumps(dict(result,report=str(run/'result.json'))))
if __name__=='__main__':main()
