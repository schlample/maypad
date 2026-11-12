async(page)=>{
  const prefix=`VLIST-${Date.now()}`,checks=[];
  const assert=(condition,name)=>{if(!condition)throw new Error(name);checks.push(name);};
  await page.goto('http://127.0.0.1:1420');await page.waitForSelector('.cm-content');
  await page.waitForFunction(()=>document.querySelector('#save-status').textContent.includes('已保留'));
  await page.evaluate(prefix=>new Promise((resolve,reject)=>{
    const request=indexedDB.open('mypad-workspace',1);request.onsuccess=()=>{
      const db=request.result,tx=db.transaction(['documents','settings'],'readwrite'),ids=[];
      for(let i=0;i<500;i++){const id=crypto.randomUUID();ids.push(id);tx.objectStore('documents').put({id,text:`${prefix}-${i}\nbody-${i} 中文😀`,customTitle:'',mode:'text',path:null,encoding:'UTF-8',bom:false,lineEnding:'CRLF',mixed:false,fingerprint:null,version:1,savedText:'',modifiedAt:Date.now()-i,pinned:false,deletedAt:null,cursor:0,large:false});}
      const settings=tx.objectStore('settings'),get=settings.get('session');get.onsuccess=()=>settings.put({...get.result,tabs:[ids[0]],active:ids[0],sidebar:true},'session');
      tx.oncomplete=()=>{db.close();resolve();};tx.onerror=()=>reject(tx.error);
    };request.onerror=()=>reject(request.error);
  }),prefix);
  await page.reload();await page.waitForSelector('.cm-content');
  await page.getByRole('searchbox',{name:'搜索临时文档'}).fill(prefix);
  await page.waitForFunction(()=>document.querySelector('#scratch-list [aria-setsize="500"]'));
  assert(await page.locator('#scratch-list .scratch-item').count()<30,'500 drafts render a bounded visible row set');
  await page.locator('#scratch-list').evaluate(el=>{el.scrollTop=el.scrollHeight;});
  const last=page.locator('.scratch-open').filter({hasText:`${prefix}-499`});await last.waitFor({state:'visible'});
  await last.click();await page.waitForFunction(prefix=>document.querySelector('.cm-content')?.textContent?.includes(`${prefix}-499`),prefix);
  assert((await page.getByRole('textbox',{name:'文本编辑区'}).innerText()).includes('body-499 中文😀'),'draft beyond the former 200-row limit opens with exact Unicode body');
  await page.getByRole('searchbox',{name:'搜索临时文档'}).fill('body-357');
  await page.locator('.scratch-open').filter({hasText:`${prefix}-357`}).waitFor({state:'visible'});
  assert(await page.locator('#scratch-list .scratch-item').count()===1,'scratch full-text search reaches an unloaded draft beyond row 200');
  await page.getByRole('button',{name:'删除',exact:true}).click();
  await page.getByRole('button',{name:'回收站',exact:true}).click();
  await page.getByRole('button',{name:'恢复',exact:true}).click();
  await page.getByRole('button',{name:'草稿',exact:true}).click();
  await page.locator('.scratch-open').filter({hasText:`${prefix}-357`}).waitFor({state:'visible'});checks.push('offscreen draft deletion and trash restoration preserve access');
  await page.screenshot({path:'output/playwright/virtual-list.png'});
  return {passed:checks.length,checks};
}
