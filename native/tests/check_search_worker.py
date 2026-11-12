"""Private worker process integration, including bounded regex termination."""
import hashlib,json,pathlib,queue,subprocess,threading,time
ROOT=pathlib.Path(__file__).resolve().parents[2];EXE=ROOT/'native/target/x86_64-pc-windows-msvc/release/mypad_search.exe'
class Worker:
    def __init__(self):self.process=subprocess.Popen([str(EXE)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,creationflags=subprocess.CREATE_NO_WINDOW)
    def run(self,body,query,timeout=2,replace=False):
        request={'id':1,'text':body,'query':{'text':'','replacement':'X','mode':'literal','caseSensitive':False,'wholeWord':False,**query},'replace':replace}
        self.process.stdin.write((json.dumps(request,ensure_ascii=False)+'\n').encode('utf-8'));self.process.stdin.flush();result=queue.Queue()
        thread=threading.Thread(target=lambda:result.put(self.process.stdout.readline()),daemon=True);thread.start()
        try:raw=result.get(timeout=timeout)
        except queue.Empty:
            self.process.kill();self.process.wait(timeout=5);thread.join(timeout=5);raise TimeoutError('private worker deadline reached')
        thread.join(timeout=5);assert raw,'Worker exited without a response';return json.loads(raw)
    def close(self):
        if self.process.poll()is None:self.process.stdin.close();assert self.process.wait(timeout=5)==0
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'search-worker-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();checks=[];worker=Worker();result={'state':'running','worker_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),'checks':checks,'scope':'Private helper process only; native UI cancellation controller not yet integrated'}
    try:
        r=worker.run('😀a',{'text':'(?=.)','replacement':'|','mode':'regex'},replace=True);assert r['result']['output']=='|😀|a';checks.append('Actual helper preserves zero-length Unicode replacement')
        body='prefix-12 '*2505;r=worker.run(body,{'text':'(?<=prefix-)(\\d+)','replacement':'$1!','mode':'regex','navigation':{'cursor':20009,'direction':1,'selection':{'from':20007,'to':20009}}});assert r['result']['navigation']['replacement']=='12!'and r['result']['navigationIndex']==2000;checks.append('Lookbehind/captures and navigation beyond1000 work through process JSON')
        body=('line 0123456789 中文😀\n'*100000)[:1024*1024];samples=[]
        for _ in range(5):
            started=time.perf_counter();r=worker.run(body,{'text':'0123456789'},timeout=10);samples.append((time.perf_counter()-started)*1000);assert r['result']['total']==body.count('0123456789')
        result['one_mib_helper_roundtrip_ms']=samples;checks.append('One-Mi-character fixture returns exact literal count across5 helper requests')
        started=time.perf_counter()
        try:
            r=worker.run('a'*35000+'!',{'text':'^(a+)+$','mode':'regex'},timeout=1.5);result['pathological_regex_outcome']='bounded_response';assert 'error'in r or r['result']['total']==0
        except TimeoutError:result['pathological_regex_outcome']='parent_terminated_owned_worker';assert worker.process.poll()is not None
        result['pathological_wall_seconds']=time.perf_counter()-started;checks.append('Pathological regex response or owned-process termination is bounded')
        worker.close();worker=Worker();r=worker.run('restarted 中文😀',{'text':'中文😀'});assert r['result']['total']==1;checks.append('Fresh helper searches correctly after the exceptional operation')
        result['state']='passed'
    except Exception as error:result.update(state='failed',error=str(error));raise
    finally:
        worker.close();(run/'result.json').write_text(json.dumps(result,indent=2),encoding='utf-8')
    print(json.dumps({'state':result['state'],'checks':len(checks),'regex_outcome':result['pathological_regex_outcome'],'helper_search_max_ms':max(samples),'report':str(run/'result.json')}))
if __name__=='__main__':main()
