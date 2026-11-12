async(page)=>{
  const checks=[],editor=page.getByRole('textbox',{name:'文本编辑区'}),body='# Slow Preview\n\n中文😀 unchanged';
  await page.goto('http://127.0.0.1:1420');await page.getByRole('button',{name:'新建标签',exact:true}).click();await editor.fill(body);await page.waitForTimeout(350);const before=await editor.innerText();
  let release,seen;const hold=new Promise(resolve=>release=resolve),requested=new Promise(resolve=>seen=resolve);
  await page.route('**/src/preview.ts*',async route=>{seen();await hold;await route.continue();});
  try{
    await page.keyboard.press('Control+Shift+v');await Promise.race([requested,new Promise((_,reject)=>setTimeout(()=>reject(new Error('Lazy preview module was not requested')),5000))]);
    await editor.focus();await editor.press('Control+Home');await editor.press('ArrowRight');release();await page.locator('#preview h1').waitFor({state:'visible'});
    if(await editor.innerText()!==before)throw new Error('Preview changed the source');checks.push('cursor movement during first lazy import does not leave a blank preview');
  }finally{release();await page.unroute('**/src/preview.ts*');}
  await page.keyboard.press('Control+Shift+v');await page.waitForFunction(()=>document.querySelector('#editor')?.hidden===true);
  await page.getByRole('button',{name:'新建标签',exact:true}).click();if(!await editor.isVisible()||!await page.locator('#preview').isHidden())throw new Error('New text tab retained the old preview layout');
  checks.push('new text tab becomes editable immediately after preview-only mode');
  return {passed:checks.length,checks};
}
