"""Exercise the actual release DLL through its C ABI in a disposable profile."""
import ctypes,datetime,hashlib,json,pathlib,sqlite3,time
ROOT=pathlib.Path(__file__).resolve().parents[2]
DLL=ROOT/'native/target/x86_64-pc-windows-msvc/release/mypad_core.dll'
def main():
    run=ROOT/'output/jobs/native-migration-20261112'/f'abi-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir();data=run/'data';data.mkdir();(data/'.mypad-test-profile').write_text('mypad-isolated-tests-v1')
    library=ctypes.CDLL(str(DLL));request=library.mypad_core_request;request.argtypes=[ctypes.c_void_p,ctypes.c_size_t];request.restype=ctypes.c_void_p;release=library.mypad_core_free;release.argtypes=[ctypes.c_void_p];release.restype=None
    def call(value):
        body=json.dumps(value,ensure_ascii=False).encode('utf-8');pointer=request(body,len(body));assert pointer
        try:return json.loads(ctypes.string_at(pointer).decode('utf-8'))
        finally:release(pointer)
    def ok(value):
        response=call(value);assert response['ok'],response;return response['result']
    checks=[];handle=None;result={'state':'running','dll_sha256':hashlib.sha256(DLL.read_bytes()).hexdigest(),'checks':checks,'profile':str(data)}
    try:
        pointer=request(None,1)
        try:assert json.loads(ctypes.string_at(pointer))['ok']is False
        finally:release(pointer)
        release(None);checks.append('Null/malformed ABI request returns an owned error response; null free is safe')
        opened=ok({'op':'open','directory':str(data)});handle=opened['handle'];assert not opened['alreadyRunning'];assert ok({'op':'open','directory':str(data/'..'/'data')})['alreadyRunning'];checks.append('Same-workspace alias is rejected without a second writer')
        body='Native 中文😀\nunsaved buffer';document={'id':'native-draft','version':3,'text':body,'savedText':'','customTitle':'','mode':'text','encoding':'UTF-8','bom':False,'lineEnding':'CRLF','path':None,'cursor':7,'pinned':False,'deletedAt':None}
        session={'tabs':['native-draft'],'active':'native-draft','theme':'dark','fontSize':17}
        ok({'op':'persist','handle':handle,'records':[{'id':document['id'],'version':3,'data':document}],'session':session})
        with sqlite3.connect(data/'mypad.sqlite')as db:
            assert db.execute('PRAGMA integrity_check').fetchone()[0]=='ok';assert json.loads(db.execute('SELECT data FROM documents').fetchone()[0])['text']==body
        checks.append('Successful ABI commit independently matches SQLite UTF-8 body and integrity')
        metadata=ok({'op':'workspace','handle':handle})['documents'][0]['data'];assert metadata['loaded']is False and metadata['text']=='';metadata['pinned']=True;metadata['version']=4
        ok({'op':'persist','handle':handle,'records':[{'id':document['id'],'version':4,'data':metadata}],'session':session});assert ok({'op':'load','handle':handle,'id':document['id']})['text']==body;checks.append('Metadata-only update preserves the native draft body')
        original=run/'中文路径😀.txt';original.write_text('ORIGINAL',encoding='utf-8');fingerprint=ok({'op':'fingerprint','handle':handle,'path':str(original)})
        save={'op':'save_file','handle':handle,'path':str(original),'text':body,'encoding':'UTF-16LE','bom':True,'lineEnding':'CRLF','expected':fingerprint}
        assert not call(dict(save,expected='stale'))['ok']and original.read_text()=='ORIGINAL';ok(save);assert original.read_bytes().startswith(b'\xff\xfe')and original.read_text(encoding='utf-16')==body
        assert ok({'op':'read_file','handle':handle,'path':str(original)})['text']==body;checks.append('Unicode file path, conflict preservation and UTF-16 BOM roundtrip through DLL')
        old_limit=ok({'op':'test_limit','handle':handle});large=dict(document,version=5,text='R'*2097152)
        payload={'op':'persist','handle':handle,'records':[{'id':document['id'],'version':5,'data':large}],'session':session};assert not call(payload)['ok'];assert ok({'op':'load','handle':handle,'id':document['id']})['text']==body
        ok({'op':'test_limit','handle':handle,'maxPages':old_limit});ok(payload);assert ok({'op':'load','handle':handle,'id':document['id']})['text']==large['text'];checks.append('Real SQLite capacity failure rolls back; restored limit permits exact retry')
        ok({'op':'backup','handle':handle});backup=list((data/'backups').glob('*.sqlite'));assert len(backup)==1
        with sqlite3.connect(backup[0])as db:assert json.loads(db.execute('SELECT data FROM documents').fetchone()[0])['text']==large['text']
        checks.append('DLL online backup is a readable committed snapshot')
        old_handle=handle;ok({'op':'close','handle':handle});handle=None;assert not call({'op':'load','handle':old_handle,'id':document['id']})['ok'];handle=ok({'op':'open','directory':str(data)})['handle'];assert handle!=old_handle
        restored=ok({'op':'load','handle':handle,'id':document['id']});assert restored['text']==large['text']and restored['version']==5;assert ok({'op':'workspace','handle':handle})['session']==session;checks.append('Closed handle is rejected; reopen restores committed text/session with a fresh handle')
        result.update(state='passed',body_sha256=hashlib.sha256(restored['text'].encode()).hexdigest())
    except Exception as error:result.update(state='failed',error=str(error));raise
    finally:
        if handle is not None:ok({'op':'close','handle':handle})
        (run/'result.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps({'state':result['state'],'checks':len(checks),'report':str(run/'result.json')}))
if __name__=='__main__':main()
