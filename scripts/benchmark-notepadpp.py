"""Read-only resource comparison using the existing Notepad++ installation.

Dedicated settings, no session restore or plugins; generated fixtures only.
No UI automation and no claim to have visited every tab or timed editor readiness.
"""
import hashlib,importlib.util,json,os,pathlib,struct,subprocess,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
EXE=pathlib.Path(r'C:\Program Files (x86)\Notepad++\notepad++.exe')
spec=importlib.util.spec_from_file_location('bench',ROOT/'scripts/benchmark-native.py');bench=importlib.util.module_from_spec(spec);spec.loader.exec_module(bench)
def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def dump(path,value):path.write_text(json.dumps(value,ensure_ascii=False,indent=2),encoding='utf-8')
def main():
    run=ROOT/'output/jobs/mypad-implementation-20261111'/f'notepadpp-comparison-{time.strftime("%Y%m%dT%H%M%S")}';run.mkdir()
    profile=pathlib.Path(os.environ['LOCALAPPDATA'])/'MyPadValidation'/run.name;profile.mkdir()
    user=pathlib.Path(os.environ['APPDATA'])/'Notepad++';protected={name:digest(user/name)for name in ['config.xml','session.xml','shortcuts.xml','userDefineLang.xml']if(user/name).exists()}
    pe=EXE.read_bytes();header=struct.unpack_from('<I',pe,0x3c)[0];machine=struct.unpack_from('<H',pe,header+4)[0]
    result={'state':'running','executable':str(EXE),'executable_sha256':digest(EXE),'pe_machine':hex(machine),'architecture':'x86'if machine==0x14c else 'x64'if machine==0x8664 else 'unknown','settings_root':str(profile),'protected_profile_before':protected,'scenarios':{},'method':'10 seconds after process launch; full owned process group; PDH private working set; no editor-ready/physical-input claim','limitations':['Notepad++ x86 versus MyPad x64','30 generated files supplied at launch; tab-by-tab visitation is not automated','No Markdown plugin loaded; rendering memory is not comparable']};dump(run/'result.json',result)
    try:
        for case,count in [('blank',0),('thirty',30),('markdown-source',1)]:
            files=[];settings=profile/case;settings.mkdir()
            for i in range(count):
                path=settings/(f'draft-{i:02d}.md'if case=='markdown-source'else f'draft-{i:02d}.txt')
                body=(('# Heading\n\n| A | B |\n| --- | --- |\n| local | text |\n\n'*5000)[:200*1024]if case=='markdown-source'else(f'Draft {i:02d}\n'+'sample text\n'*5000)[:50*1024].ljust(50*1024,' '))
                path.write_text(body,encoding='utf-8',newline='');files.append(path)
            originals={str(p):digest(p)for p in files};args=[str(EXE),'-multiInst','-nosession','-noPlugin',f'-settingsDir={settings}',*[str(p)for p in files]]
            process=subprocess.Popen(args,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            try:
                time.sleep(10);assert process.poll()is None,'Comparison process exited early';memory=bench.memory(process.pid)
                assert all(digest(pathlib.Path(p))==value for p,value in originals.items());result['scenarios'][case]={'pid':process.pid,'fixture_count':count,'fixture_bytes':sum(p.stat().st_size for p in files),'memory':memory,'original_fixtures_unchanged':True};dump(run/'result.json',result)
                print(json.dumps({'case':case,'private_working_set_mib':memory['private_working_set_mib'],'private_commit_mib':memory['private_commit_mib']}),flush=True)
            finally:bench.stop(process)
        after={name:digest(user/name)for name in protected};assert after==protected;result.update(state='passed',protected_profile_after=after,protected_profile_files_unchanged=True)
    except Exception as error:result.update(state='failed',error=str(error));raise
    finally:dump(run/'result.json',result)
    print(json.dumps({'report':str(run/'result.json')}),flush=True)
if __name__=='__main__':main()
