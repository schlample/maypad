"""Validate the sampler against several same-named owned processes."""
import importlib.util,json,os,pathlib,subprocess,sys
path=pathlib.Path(__file__).with_name('windows_memory.py')
spec=importlib.util.spec_from_file_location('windows_memory',path);counter=importlib.util.module_from_spec(spec);spec.loader.exec_module(counter)
children=[]
try:
    for _ in range(3):children.append(subprocess.Popen([sys.executable,'-c','import time;time.sleep(30)'],creationflags=subprocess.CREATE_NO_WINDOW))
    pids={os.getpid(),*(p.pid for p in children)};rows=counter.read(pids)
    assert {r['IDProcess']for r in rows}==pids and all(r['WorkingSetPrivate']>0 and r['PrivateBytes']>0 for r in rows)
    print(json.dumps({'state':'passed','processes':len(rows),'rows':rows}))
finally:
    for process in children:
        if process.poll() is None:process.terminate()
        process.wait(timeout=5)
