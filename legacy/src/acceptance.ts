// Fixed integration scenarios for explicitly marked, empty native test profiles.
// No external code is loaded. This is not an end-user scripting interface.
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { EditorView } from '@codemirror/view';
import { dirty, type Document, type Session } from './model';
import { readFile, fingerprint } from './storage';
import { SearchClient } from './search-client';
interface Configuration { scenario:string; fixtures:string; memoryStages?:boolean }
interface Driver {
  current:()=>Document; docs:Map<string,Document>; session:Session; editor:EditorView;
  newDocument:()=>Promise<Document>; switchTo:(id:string)=>Promise<void>; save:(as?:boolean,path?:string)=>Promise<boolean>;
  flush:()=>Promise<void>; openPath:(path:string,encoding?:string)=>Promise<void>; togglePreview:()=>void|Promise<void>; closeTab:(id:string)=>Promise<void>;
  diagnostics:()=>Record<string,number>;
}
const delay=(ms:number)=>new Promise<void>(resolve=>setTimeout(resolve,ms));
async function waitFor(predicate:()=>boolean,timeout=8000){const end=performance.now()+timeout;while(!predicate()){if(performance.now()>end)throw new Error('Acceptance wait timed out');await delay(20);}}
const frame=()=>new Promise<void>((resolve,reject)=>{const timer=setTimeout(()=>reject(new Error('No animation frame within 2 seconds')),2000);requestAnimationFrame(()=>{clearTimeout(timer);resolve();});});
const p95=(values:number[])=>[...values].sort((a,b)=>a-b)[Math.ceil(values.length*.95)-1];
export async function runAcceptance(config:Configuration,api:Driver){
  const checks:string[]=[];const metrics:Record<string,unknown>={};
  const memoryStages:Record<string,unknown>={};metrics.memoryStages=memoryStages;
  const report=async(phase:string,extra:Record<string,unknown>={})=>invoke('report_acceptance',{report:{phase,scenario:config.scenario,scope:'in-process real native integration; OS file picker and physical IME are NOT exercised',checks,metrics,...extra}});
  const assert=(condition:unknown,name:string)=>{if(!condition)throw new Error(name);checks.push(name);};
  const snapshot=()=>{const heap=(performance as Performance & {memory?:{usedJSHeapSize:number;totalJSHeapSize:number}}).memory;return {...api.diagnostics(),domNodes:document.querySelectorAll('*').length,usedJSHeapBytes:heap?.usedJSHeapSize??null,totalJSHeapBytes:heap?.totalJSHeapSize??null};};
  const memoryCheckpoint=async(phase:string)=>{const stage={beforeIdle:snapshot(),afterIdle:{} as Record<string,unknown>};memoryStages[phase]=stage;await report(phase);await invoke('acceptance_checkpoint',{checkpoint:phase});stage.afterIdle=snapshot();};
  const replaceText=(text:string)=>api.editor.dispatch({changes:{from:0,to:api.editor.state.doc.length,insert:text}});
  const clickModal=async(text:string)=>{await waitFor(()=>Boolean(document.querySelector<HTMLDialogElement>('#modal')?.open));const button=[...document.querySelectorAll<HTMLButtonElement>('#modal button')].find(b=>b.textContent===text);if(!button)throw new Error(`Missing modal action: ${text}`);button.click();};
  try {
    if(!['recovery-verify','bulk-verify'].includes(config.scenario))assert(api.docs.size===1&&!api.current().text&&!api.current().path,'test profile was empty before integration');
    await report('started');
    if(config.scenario==='offline'){
      let blocked=false;try{await fetch('https://example.com/',{mode:'no-cors',signal:AbortSignal.timeout(5000)});}catch{blocked=true;}assert(blocked,'external HTTPS is unavailable in the process-scoped proxy test');
      const body='# Offline\n\n| 项目 | 状态 |\n| --- | --- |\n| 本地 | 中文😀 |\n\n- [ ] 核对\n';replaceText(body);await api.flush();
      const search=new SearchClient();assert((await search.run(body,{text:'中文',replacement:'',mode:'literal',wholeWord:false,caseSensitive:false})).total===1,'native search worker works without external HTTP');
      const mode=document.querySelector<HTMLSelectElement>('#document-mode')!;mode.value='markdown';mode.dispatchEvent(new Event('change'));await api.togglePreview();assert(Boolean(document.querySelector('#preview table')),'lazy Markdown modules render without external HTTP');
      assert(await api.save(true,`${config.fixtures}/offline.txt`)&&(await readFile(`${config.fixtures}/offline.txt`)).text===body,'native file save and reload work without external HTTP');
      await api.flush();const stored=await invoke<Document>('load_document',{id:api.current().id});assert(stored.text===body,'native draft commit works without external HTTP');await report('complete',{success:true,networkUnavailable:true});
    }else if(config.scenario==='bulk-drafts'){
      const ids:string[]=[];for(let i=0;i<500;i++){const d=await api.newDocument();replaceText(i===0?'\t   \n \t':`NATIVE-BULK-${i}\nÄPFEL-${i}\n中文😀`);ids.push(d.id);if(i%10===0)await frame();}await api.flush();
      const target=api.docs.get(ids[100])!;assert(target.loaded===false,'native bulk search target was evicted from the body cache');
      document.querySelector<HTMLButtonElement>('[data-action="sidebar"]')!.click();await waitFor(()=>Boolean(document.querySelector('#scratch-list [aria-setsize="500"]')));
      assert(document.querySelectorAll('#scratch-list .scratch-item').length<30,'native 500-draft sidebar renders a bounded visible set');
      const search=document.querySelector<HTMLInputElement>('#scratch-search')!;search.value='äpfel-100';search.dispatchEvent(new Event('input'));await waitFor(()=>Boolean([...document.querySelectorAll('.scratch-open')].find(b=>b.textContent?.includes('NATIVE-BULK-100'))));
      [...document.querySelectorAll<HTMLButtonElement>('.scratch-open')].find(b=>b.textContent?.includes('NATIVE-BULK-100'))!.click();await waitFor(()=>api.current().id===target.id&&target.text==='NATIVE-BULK-100\nÄPFEL-100\n中文😀');
      assert(true,'native Unicode search finds and hydrates an unloaded draft beyond the old 200-row limit');
      await api.closeTab(ids[0]);assert(api.docs.has(ids[0])&&!api.session.tabs.includes(ids[0]),'closing an unloaded whitespace draft keeps its metadata');search.value='';search.dispatchEvent(new Event('input'));await waitFor(()=>Boolean(document.querySelector('#scratch-list [aria-setsize="500"]')));const list=document.querySelector<HTMLElement>('#scratch-list')!;list.scrollTop=list.scrollHeight;await waitFor(()=>Boolean([...document.querySelectorAll('.scratch-open')].find(b=>b.textContent?.includes('未命名'))));
      [...document.querySelectorAll<HTMLButtonElement>('.scratch-open')].find(b=>b.textContent?.includes('未命名'))!.click();await waitFor(()=>api.current().id===ids[0]&&api.current().text==='\t   \n \t');assert(true,'native whitespace-only draft reopens immediately without an app restart');await api.switchTo(ids[100]);await api.flush();await report('complete',{success:true,documentIds:ids});
    }else if(config.scenario==='bulk-verify'){
      assert(api.docs.size===501&&api.current().text==='NATIVE-BULK-100\nÄPFEL-100\n中文😀','native 500-draft restart restores the active Unicode document');
      assert(api.diagnostics().loadedDocuments===1,'native restart loads metadata and only the active body');await waitFor(()=>Boolean(document.querySelector('#scratch-list [aria-setsize="500"]')));assert(document.querySelectorAll('#scratch-list .scratch-item').length<30,'native virtual list remains bounded after restart');await report('complete',{success:true});
    }else if(config.scenario==='recovery-verify'){
      const text=api.editor.state.doc.toString(),baseline='CONFIRMED 中文😀\n';assert(text.startsWith(baseline),'native restart displays the confirmed Unicode prefix');
      const rows=text.slice(baseline.length).split('\n').filter(Boolean);assert(rows.every((row,i)=>row===`INPUT ${i} 中文😀`),'native restart has complete ordered input records without duplicates');
      const digest=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(text));const sha256=Array.from(new Uint8Array(digest),n=>n.toString(16).padStart(2,'0')).join('');
      await report('complete',{success:true,textSha256:sha256,recordCount:rows.length,...api.diagnostics()});
    }else if(config.scenario==='interruption'){
      replaceText('CONFIRMED 中文😀\n');await api.flush();await report('interrupt-start',{...api.diagnostics()});await invoke('acceptance_checkpoint',{checkpoint:'interrupt-start'});
      await report('interrupt-input-start',{...api.diagnostics()});
      const inputTimesMs:number[]=[];for(let i=0;i<75;i++){api.editor.dispatch({changes:{from:api.editor.state.doc.length,insert:`INPUT ${i} 中文😀\n`}});inputTimesMs.push(performance.now());await delay(20);}
      await report('interrupt-kill',{recordCount:75,inputTimesMs,reportTimeMs:performance.now(),...api.diagnostics()});await invoke('acceptance_checkpoint',{checkpoint:'interrupt-kill'});throw new Error('Collector did not interrupt at the requested checkpoint');
    }else if(config.scenario==='roundtrip'){
      const source=`${config.fixtures}/原始文本.txt`,other=`${config.fixtures}/另存为.md`,readonly=`${config.fixtures}/readonly.txt`;
      const original='原始中文😀\nalpha alpha';
      const originalHash=await invoke<string>('save_file',{path:source,text:original,encoding:'UTF-8',bom:false,lineEnding:'CRLF',expected:null});
      await api.openPath(source);assert(api.current().path&&api.editor.state.doc.toString()===original,'native open binds the document and editor');
      const id=api.current().id;api.editor.dispatch({changes:{from:api.editor.state.doc.length,insert:'\n本地修改😀'}});await api.flush();
      assert(await fingerprint(source)===originalHash,'automatic recovery does not overwrite original file');
      const recovery=await invoke<Document>('load_document',{id});assert(recovery.text===api.current().text,'native SQLite recovery contains the current editor text');
      assert(await api.save(),'native save succeeds');assert((await readFile(source)).text===api.current().text&&!dirty(api.current()),'native save writes exact text and clears dirty state');
      const encoding=document.querySelector<HTMLSelectElement>('#encoding')!;encoding.value='UTF-16LE';encoding.dispatchEvent(new Event('change'));
      assert(dirty(api.current()),'format-only change is unsaved');assert(await api.save(),'format-only save succeeds');
      const utf16=await readFile(source);assert(utf16.encoding==='UTF-16LE'&&utf16.bom&&utf16.text===api.current().text,'UTF-16 format and Unicode roundtrip through native APIs');
      await api.newDocument();const newID=api.current().id;replaceText('另存为正文😀\nsecond line');assert(await api.save(true,other),'save-as common pipeline succeeds at a supplied test path');
      assert(api.current().id===newID&&Boolean(api.current().path),'save-as binds the same scratch document identity');
      const before=api.docs.size;await api.openPath(other);assert(api.current().id===newID&&api.docs.size===before,'reopening a bound file does not duplicate its document');
      const expected=api.current().fingerprint;api.editor.dispatch({changes:{from:api.editor.state.doc.length,insert:' local edit'}});await api.flush();
      await invoke('save_file',{path:other,text:'external content',encoding:'UTF-8',bom:false,lineEnding:'LF',expected});
      await waitFor(()=>document.querySelector<HTMLDialogElement>('#modal')?.open===true&&document.querySelector('#modal p')?.textContent?.includes('已被外部修改')===true);
      await clickModal('保留当前内容');assert(api.current().text.includes('local edit'),'native file notification prompts without focus change and keeps local edits');
      const conflicted=api.save();await clickModal('取消');assert(await conflicted===false,'external conflict can cancel saving');
      assert((await readFile(other)).text==='external content'&&api.current().text.includes('local edit'),'conflict cancellation preserves external file and local buffer');
      await api.openPath(readonly);api.editor.dispatch({changes:{from:api.editor.state.doc.length,insert:' attempted edit'}});await api.flush();
      assert(await api.save()===false,'read-only target reports save failure');assert((await readFile(readonly)).text==='protected fixture'&&dirty(api.current()),'read-only failure preserves original and recoverable local edit');
      await report('before-quota');const oldLimit=await invoke<number>('test_storage_limit',{maxPages:null});
      try {
        await api.newDocument();replaceText('Q'.repeat(1024*1024));
        await waitFor(()=>document.querySelector('#save-status')?.textContent?.includes('保留失败')===true);
        assert(api.current().text.length===1024*1024,'actual SQLite capacity failure retains in-memory body');
      } finally {await invoke('test_storage_limit',{maxPages:oldLimit});}
      api.editor.dispatch({changes:{from:api.editor.state.doc.length,insert:' recovered'}});await api.flush();
      await waitFor(()=>document.querySelector('#save-status')?.textContent?.includes('已保留')===true);
      const restored=await invoke<Document>('load_document',{id:api.current().id});assert(restored.text===api.current().text,'capacity recovery retries and commits exact native body');
      await api.newDocument();replaceText('a'.repeat(29)+'😀 boundary');await api.flush();const boundary=await invoke<Document>('load_document',{id:api.current().id});assert(boundary.displayTitle==='a'.repeat(29)+'😀'&&boundary.text===api.current().text,'emoji at title boundary persists through native JSON and SQLite');
      await api.newDocument();replaceText('BASELINE_RACE');assert(await api.save(true,`${config.fixtures}/watcher-race.txt`),'watcher race target is bound');replaceText('LOCAL_RACE 中文😀');
      await report('watcher-race');assert(await api.save(),'application save completes before or during immediate external replacement');
      await waitFor(()=>document.querySelector<HTMLDialogElement>('#modal')?.open===true&&document.querySelector('#modal p')?.textContent?.includes('已被外部修改')===true);await clickModal('保留当前内容');
      assert(api.current().text==='LOCAL_RACE 中文😀'&&(await readFile(`${config.fixtures}/watcher-race.txt`)).text==='EXTERNAL_RACE','own-save suppression retains immediate external replacement notification and both contents');
      assert(dirty(api.current()),'keeping the old buffer after external replacement is not falsely reported as a saved file');
      await api.newDocument();replaceText('编码原文');const formatPath=`${config.fixtures}/format-watch.txt`;assert(await api.save(true,formatPath),'format-change recovery target is bound');const formatHash=api.current().fingerprint;
      const pendingEncoding=document.querySelector<HTMLSelectElement>('#encoding')!;pendingEncoding.value='GBK';pendingEncoding.dispatchEvent(new Event('change'));await api.flush();
      await invoke('save_file',{path:formatPath,text:'外部中文',encoding:'UTF-8',bom:false,lineEnding:'LF',expected:formatHash});await waitFor(()=>document.querySelector<HTMLDialogElement>('#modal')?.open===true);await clickModal('重新载入');await waitFor(()=>api.current().text==='外部中文'&&api.current().encoding==='UTF-8');
      assert([...api.docs.values()].some(d=>d.path===null&&d.text==='编码原文'&&d.encoding==='GBK'),'reload detects actual UTF-8 and preserves the pending codec in the recovery draft');
      const trashDraft=await api.newDocument();replaceText('TRASH_NATIVE 中文😀');await api.flush();if(!api.session.sidebar)document.querySelector<HTMLButtonElement>('.side-switch')!.click();const scratch=document.querySelector<HTMLInputElement>('#scratch-search')!;scratch.value='TRASH_NATIVE';scratch.dispatchEvent(new Event('input'));
      await waitFor(()=>Boolean([...document.querySelectorAll('.scratch-open')].find(b=>b.textContent?.includes('TRASH_NATIVE'))));const row=[...document.querySelectorAll('.scratch-item')].find(r=>r.textContent?.includes('TRASH_NATIVE'))!;[...row.querySelectorAll<HTMLButtonElement>('button')].find(b=>b.textContent==='删除')!.click();await waitFor(()=>Boolean(trashDraft.deletedAt)&&!api.session.tabs.includes(trashDraft.id));
      document.querySelector<HTMLButtonElement>('#trash-toggle')!.click();await waitFor(()=>Boolean([...document.querySelectorAll('#scratch-list button')].find(b=>b.textContent==='恢复')));[...document.querySelectorAll<HTMLButtonElement>('#scratch-list button')].find(b=>b.textContent==='恢复')!.click();await waitFor(()=>trashDraft.deletedAt===null);await api.flush();const recoveredTrash=await invoke<Document>('load_document',{id:trashDraft.id});assert(recoveredTrash.text==='TRASH_NATIVE 中文😀'&&recoveredTrash.deletedAt===null,'native trash delete and restore preserve the Unicode body');
      await report('complete',{success:true,documentIds:[...api.docs.keys()],fixturePaths:[source,other,readonly]});
    } else if(config.scenario==='large-files'){
      const filenames=['短行10MiB.txt','长行10MiB.txt','中文12MiB.txt'];const timings:Record<string,number>={};
      for(const filename of filenames){
        const started=performance.now();await api.openPath(`${config.fixtures}/${filename}`);await frame();timings[filename]=performance.now()-started;
        assert(api.current().path?.endsWith(filename)&&api.current().text.startsWith('中文😀\n'),'native large-file open preserves the Unicode header: '+filename);
        assert(api.current().text.length>=1024*1024&&document.querySelectorAll('.cm-line').length<1000,'large file uses bounded editor DOM: '+filename);
        if(filename!=='短行10MiB.txt')assert(api.current().large&&!document.querySelector('.cm-lineWrapping'),'large or long-line input disables wrapping: '+filename);
        const length=api.editor.state.doc.length;api.editor.dispatch({changes:{from:length,insert:'\nRECOVERED中文😀'}});await frame();await api.flush();
        assert(api.current().text.endsWith('RECOVERED中文😀'),'large file remains editable and recoverable: '+filename);
        if(filename==='长行10MiB.txt'){
          document.querySelector<HTMLButtonElement>('[data-action="undo"]')!.click();assert(!api.current().text.endsWith('RECOVERED中文😀'),'long-line edit can be undone');document.querySelector<HTMLButtonElement>('[data-action="redo"]')!.click();await api.flush();
          const id=api.current().id,other=[...api.docs.keys()].find(x=>x!==id)!;await api.switchTo(other);await api.switchTo(id);assert(api.current().text.endsWith('RECOVERED中文😀')&&api.current().large&&!document.querySelector('.cm-lineWrapping'),'long-line text and degraded mode survive cache eviction and reload');
        }
        if(filename==='中文12MiB.txt')assert(api.current().large,'editing a multibyte large file does not turn off large-file mode');
      }
      const active=api.current().id,count=api.docs.size;await api.openPath(`${config.fixtures}/超界50MiB.txt`);
      assert(api.current().id===active&&api.docs.size===count&&document.querySelector('#toast')?.textContent?.includes('50 MiB'),'oversized native file is rejected without replacing the current editor');
      metrics.open_to_frame_ms=timings;await report('complete',{success:true,documentIds:[...api.docs.keys()]});
    } else {
      const ids:string[]=[];
      for(let i=0;i<30;i++){const d=await api.newDocument();replaceText((`Draft ${i}\n`+'text sample\n'.repeat(5000)).slice(0,50*1024));ids.push(d.id);}
      await api.flush();for(const id of ids)await api.switchTo(id);await api.flush();
      assert(ids.every(id=>api.docs.has(id)),'30 real native draft models were visited');
      await memoryCheckpoint('thirty-memory');
      const cached=ids.slice(-10);for(const id of cached)await api.switchTo(id);const switches:number[]=[];
      for(let i=0;i<100;i++){const t=performance.now();await api.switchTo(cached[i%cached.length]);await frame();switches.push(performance.now()-t);}
      metrics.cached_switch_ms={samples:switches,p95:p95(switches)};
      await api.newDocument();replaceText(('line 0123456789 中文😀\n'.repeat(100000)).slice(0,1024*1024));await api.flush();
      const edits:number[]=[];for(let i=0;i<100;i++){const t=performance.now();api.editor.dispatch({changes:{from:0,insert:'x'}});await frame();edits.push(performance.now()-t);}
      metrics.edit_to_frame_ms={samples:edits,p95:p95(edits),method:'programmatic EditorView edit to next native WebView frame; excludes OS keyboard/IME delivery'};
      if(config.memoryStages){await api.flush();await memoryCheckpoint('after-edits');}
      const search=new SearchClient(),searchTimes:number[]=[];for(let i=0;i<5;i++){const t=performance.now();const r=await search.run(api.current().text,{text:'0123456789',replacement:'x',mode:'literal',caseSensitive:true,wholeWord:false});searchTimes.push(performance.now()-t);assert(r.total>0,`native search worker run ${i+1} returned results`);}metrics.literal_search_ms={samples:searchTimes,max:Math.max(...searchTimes)};
      if(config.memoryStages)await memoryCheckpoint('after-search');
      await api.newDocument();const paragraph='Local Markdown **text** and `code`. '.repeat(10)+'\n\n';replaceText(('# Markdown\n\n| Item | State |\n| --- | --- |\n| Editor | Ready |\n\n'+paragraph.repeat(1000)).slice(0,200*1024));
      await api.togglePreview();assert(Boolean(document.querySelector('#preview table'))&&!document.querySelector<HTMLElement>('#preview')!.hidden,'native Markdown preview rendered the table');
      await api.flush();await memoryCheckpoint('markdown-memory');
      const originalText=api.current().text;await api.togglePreview();assert(api.current().text===originalText,'native Markdown view changes preserve text');await api.togglePreview();
      if(config.memoryStages)await memoryCheckpoint('markdown-closed');
      await report('complete',{success:true,documentIds:ids});
    }
    await getCurrentWindow().close();
  }catch(error){await report('failed',{success:false,error:String(error)});}
}
