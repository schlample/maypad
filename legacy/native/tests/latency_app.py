import hashlib,json,math,os,pathlib,subprocess,time
ROOT=pathlib.Path(__file__).resolve().parents[2];EXE=ROOT/'native/bin/mypad.exe'
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'latency-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();data=run/'data';data.mkdir();(data/'.mypad-test-profile').write_text('mypad-isolated-tests-v1');report=run/'raw.json';env=dict(os.environ,MYPAD_DATA_DIR=str(data),MYPAD_NATIVE_CASE='latency',MYPAD_NATIVE_REPORT=str(report));process=subprocess.Popen([str(EXE)],env=env,creationflags=subprocess.CREATE_NO_WINDOW)
    try:assert process.wait(timeout=90)==0
    finally:
        if process.poll()is None:process.kill();process.wait()
    raw=json.loads(report.read_text(encoding='utf-8'));assert raw['state']=='passed',raw
    def p95(values):return sorted(values)[math.ceil(len(values)*.95)-1]
    result={'state':'measured','exe_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'scope':raw['scope'],'cached_switch_p95_ms':p95(raw['cached_switch_ms']),'scripted_edit_p95_ms':p95(raw['scripted_edit_and_paint_ms']),'literal_search_ms':raw['literal_search_first_batch_and_total_ms'],'raw':str(report),'overall_acceptance':False};(run/'result.json').write_text(json.dumps(result,indent=2));print(json.dumps(dict(result,report=str(run/'result.json'))))
if __name__=='__main__':main()
