async(page)=>{
  const prefix=`CACHE-${Date.now()}`,checks=[];
  const editor=page.getByRole('textbox',{name:'文本编辑区'});
  await page.goto('http://127.0.0.1:1420');await page.getByRole('button',{name:'新建标签',exact:true}).click();
  await editor.fill(`${prefix} v1`);await page.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='草稿已保留');
  await page.evaluate(prefix=>new Promise((resolve,reject)=>{
    const request=indexedDB.open('mypad-workspace',1);request.onsuccess=()=>{
      const db=request.result,tx=db.transaction('documents','readwrite'),store=tx.objectStore('documents');window.__mypadHold=true;window.__mypadCachePut=IDBObjectStore.prototype.put;
      IDBObjectStore.prototype.put=function(value,...args){if(value?.text===`${prefix} v3 中文😀`)throw new DOMException('Injected newer-version failure','QuotaExceededError');return window.__mypadCachePut.call(this,value,...args);};
      const keep=()=>{if(window.__mypadHold)store.get('__keep_alive__').onsuccess=keep;};keep();tx.oncomplete=()=>db.close();resolve();
    };request.onerror=()=>reject(request.error);
  }),prefix);
  try{
    await editor.fill(`${prefix} v2`);await page.waitForTimeout(450);
    await editor.fill(`${prefix} v3 中文😀`);
    for(let i=0;i<16;i++){await page.getByRole('button',{name:'新建标签',exact:true}).click();await editor.fill(`pressure-${prefix}-${i}`);}
    await page.evaluate(()=>window.__mypadHold=false);
    await page.waitForFunction(()=>document.querySelector('#save-status')?.textContent?.includes('保留失败'));
    await page.getByRole('button',{name:`${prefix} v3 中文😀`,exact:true}).click();
    if(await editor.innerText()!==`${prefix} v3 中文😀`)throw new Error('Stale commit or cache eviction replaced newer body');
    checks.push('delayed older commit cannot evict newer unsaved content under cache pressure');
  }finally{await page.evaluate(()=>{window.__mypadHold=false;IDBObjectStore.prototype.put=window.__mypadCachePut;delete window.__mypadCachePut;});}
  await editor.press('End');await editor.press('!');await page.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='草稿已保留');
  await page.reload();await page.waitForFunction(prefix=>document.querySelector('.cm-content')?.textContent===`${prefix} v3 中文😀!`,prefix);
  checks.push('newer Unicode content persists exactly after storage recovery and reload');
  return {passed:checks.length,checks};
}
