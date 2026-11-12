"""Read-only Windows PDH counters. No UI/input APIs or system changes.

Use English counter paths so the sampler also works on localized Windows.
"""
import argparse,ctypes as c,json,os
DWORD=c.c_uint32;HANDLE=c.c_void_p
class Number(c.Union):_fields_=[('large',c.c_int64),('double',c.c_double),('string',c.c_wchar_p)]
class Value(c.Structure):_fields_=[('status',DWORD),('number',Number)]
class Item(c.Structure):_fields_=[('name',c.c_wchar_p),('value',Value)]
def read(pids):
    dll=c.WinDLL('pdh');open_query=dll.PdhOpenQueryW;open_query.argtypes=[c.c_wchar_p,c.c_size_t,c.POINTER(HANDLE)];open_query.restype=DWORD
    add=dll.PdhAddEnglishCounterW;add.argtypes=[HANDLE,c.c_wchar_p,c.c_size_t,c.POINTER(HANDLE)];add.restype=DWORD
    collect=dll.PdhCollectQueryData;collect.argtypes=[HANDLE];collect.restype=DWORD
    array=dll.PdhGetFormattedCounterArrayW;array.argtypes=[HANDLE,DWORD,c.POINTER(DWORD),c.POINTER(DWORD),c.c_void_p];array.restype=DWORD
    close=dll.PdhCloseQuery;close.argtypes=[HANDLE];close.restype=DWORD
    def check(code,operation):
        if code:raise OSError(f'{operation}: PDH 0x{code:08x}')
    def values(counter):
        size=DWORD();count=DWORD();code=array(counter,0x400,c.byref(size),c.byref(count),None)
        if code!=0x800007d2:check(code,'counter array size')
        buffer=c.create_string_buffer(size.value);check(array(counter,0x400,c.byref(size),c.byref(count),buffer),'counter array')
        # Wildcard formatted arrays may repeat szName for same-named processes.
        # A dict keyed by name silently discarded all but the last WebView child.
        rows=c.cast(buffer,c.POINTER(Item));occurrences={};result={}
        for i in range(count.value):
            name=rows[i].name;occurrence=occurrences.get(name,0);occurrences[name]=occurrence+1
            if rows[i].value.status in [0,1]:result[(name,occurrence)]=int(rows[i].value.number.large)
        return result
    query=HANDLE();check(open_query(None,0,c.byref(query)),'open query')
    try:
        pid_counter=HANDLE();memory_counter=HANDLE();commit_counter=HANDLE()
        for name,counter in [('ID Process',pid_counter),('Working Set - Private',memory_counter),('Private Bytes',commit_counter)]:check(add(query,'\\Process(*)\\'+name,0,c.byref(counter)),'add '+name)
        check(collect(query),'collect');ids=values(pid_counter);memory=values(memory_counter);commits=values(commit_counter)
        result=[{'IDProcess':pid,'WorkingSetPrivate':memory[name],'PrivateBytes':commits[name]}for name,pid in ids.items()if pid in pids and name in memory and name in commits]
        if {r['IDProcess']for r in result}!=pids:raise RuntimeError(f'PDH process coverage mismatch; wanted={sorted(pids)}, found={sorted(r["IDProcess"]for r in result)}')
        return result
    finally:close(query)
if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--pids',default=str(os.getpid()));args=parser.parse_args();print(json.dumps(read({int(x)for x in args.pids.split(',')})))
