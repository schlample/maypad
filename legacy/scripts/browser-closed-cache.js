async(page)=>{
  const prefix=`CLOSED-${Date.now()}`,body=`${prefix}\n真实草稿 中文😀`,editor=page.getByRole('textbox',{name:'文本编辑区'});
  await page.goto('http://127.0.0.1:1420');await page.getByRole('button',{name:'新建标签',exact:true}).click();await editor.fill(body);
  for(let i=0;i<17;i++){await page.getByRole('button',{name:'新建标签',exact:true}).click();await editor.fill(`pressure-${i}-${prefix}`);}
  await page.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='草稿已保留');
  await page.getByRole('button',{name:`关闭 ${prefix}`,exact:true}).click();
  if(!await page.getByRole('searchbox',{name:'搜索临时文档'}).isVisible())await page.getByRole('button',{name:'展开临时区',exact:true}).click();
  await page.getByRole('searchbox',{name:'搜索临时文档'}).fill('真实草稿');const row=page.locator('.scratch-open').filter({hasText:prefix}).filter({hasNotText:'pressure-'});await row.waitFor({state:'visible',timeout:5000});await row.click();
  await page.waitForFunction(prefix=>document.querySelector('.cm-content')?.textContent?.includes('真实草稿 中文😀')&&document.querySelector('.cm-content')?.textContent?.includes(prefix),prefix);
  return {passed:1,checks:['closing an inactive evicted draft keeps it reachable without restarting the app']};
}
