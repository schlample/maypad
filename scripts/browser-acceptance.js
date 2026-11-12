async (page) => {
  const wait = async (...args) => {
    try { return await page.waitForFunction(...args); }
    catch (error) { throw new Error(`${error.message}; condition=${String(args[0])}; state=${JSON.stringify(await page.evaluate(() => ({count:document.querySelector('#search-count')?.textContent,status:document.querySelector('#save-status')?.textContent,position:document.querySelector('#position')?.textContent})))}`); }
  };
  const checks = [], prefix = String(Date.now());
  const assert = (value, name) => { if (!value) throw new Error(name); checks.push(name); };
  await page.goto('http://127.0.0.1:1420');
  const editor = page.getByRole('textbox', { name: '文本编辑区' });
  await page.getByRole('button', { name: '新建标签', exact: true }).click();
  await editor.fill(`committed-${prefix}`);
  await wait(() => document.querySelector('#save-status')?.textContent === '草稿已保留');
  await page.evaluate(() => {
    window.__mypadOriginalPut = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function () { throw new DOMException('Injected capacity exhaustion', 'QuotaExceededError'); };
  });
  try {
    await editor.fill(`uncommitted-${prefix} 中文😀`);
    await wait(() => document.querySelector('#save-status')?.textContent.includes('保留失败'));
    assert((await editor.innerText()).includes(`uncommitted-${prefix}`), 'quota failure is visible and retains the edit buffer');
  } finally {
    await page.evaluate(() => { IDBObjectStore.prototype.put = window.__mypadOriginalPut; delete window.__mypadOriginalPut; });
  }
  await editor.press('End'); await editor.press('!');
  await wait(() => document.querySelector('#save-status')?.textContent === '草稿已保留');
  await page.reload();
  await wait(prefix => document.querySelector('.cm-content')?.textContent?.includes(`uncommitted-${prefix}`), prefix);
  checks.push('persistence retries after capacity recovery and reload keeps Unicode');

  await editor.fill('outer alpha\ninside alpha\nouter alpha');
  await editor.press('Control+Home'); await editor.press('ArrowDown'); await editor.press('Shift+End');
  await page.keyboard.press('Control+h');
  await page.getByRole('textbox', { name: '查找内容' }).fill('alpha');
  await page.getByRole('textbox', { name: '替换内容' }).fill('beta');
  await page.getByRole('combobox', { name: '查找模式' }).selectOption('literal');
  await page.getByRole('checkbox', { name: '选区内', exact: true }).check();
  await wait(() => document.querySelector('#search-count').textContent === '1 处匹配');
  await page.getByRole('button', { name: '全部替换 · 当前文档', exact: true }).click();
  await wait(() => document.querySelector('.cm-content')?.textContent?.includes('inside beta'));
  assert((await editor.innerText()) === 'outer alpha\ninside beta\nouter alpha', 'selection replacement preserves text outside selection');
  await editor.focus(); await page.keyboard.press('Control+z');
  assert((await editor.innerText()) === 'outer alpha\ninside alpha\nouter alpha', 'selection replacement is one undo transaction');
  await page.keyboard.press('Escape');
  await editor.press('Control+Home'); await editor.press('ArrowDown');
  await page.keyboard.press('Control+f'); await page.getByRole('textbox', { name: '查找内容' }).fill('alpha');
  await wait(() => document.querySelector('#search-count').textContent === '3 处匹配');
  await page.keyboard.press('Shift+F3'); await wait(() => document.querySelector('#position')?.textContent?.startsWith('1:'));
  await page.keyboard.press('Shift+F3'); await wait(() => document.querySelector('#position')?.textContent?.startsWith('3:'));
  checks.push('reverse search uses caret and wraps to the last match');
  await page.keyboard.press('Escape');

  const count = await page.getByRole('tab').count();
  await editor.evaluate(node => node.dispatchEvent(new KeyboardEvent('keydown', { key:'n',ctrlKey:true,isComposing:true,bubbles:true })));
  assert(await page.getByRole('tab').count() === count, 'IME composition does not accidentally trigger Ctrl+N (synthetic event contract)');
  const needle = `needle-${prefix}`;
  await page.getByRole('button', { name:'新建标签',exact:true }).click(); await editor.fill(`LEFT-${prefix}\n${needle} 中文`);
  await page.getByRole('button', { name:'新建标签',exact:true }).click(); await editor.fill(`RIGHT-${prefix}\n${needle} 😀`);
  await page.keyboard.press('Control+Shift+f');
  await page.getByRole('combobox', { name:'查找模式' }).selectOption('literal');
  await page.getByRole('textbox', { name:'查找内容' }).fill(needle);
  await wait(() => document.querySelector('#search-count').textContent === '2 处匹配', {timeout:60000});
  assert(await page.locator('.search-result').count()===2, 'all-open search finds both in-memory documents');
  await page.locator('.search-result').filter({hasText:`LEFT-${prefix}`}).click();
  await wait(prefix=>document.querySelector('.cm-content')?.textContent?.includes(`LEFT-${prefix}`),prefix);
  checks.push('global result opens the correct document and matching line');
  await page.keyboard.press('Escape');
  if(!await page.getByRole('searchbox',{name:'搜索临时文档'}).isVisible()) await page.getByRole('button',{name:'展开临时区'}).click();
  await page.getByRole('searchbox',{name:'搜索临时文档'}).fill(`LEFT-${prefix}`);
  await page.locator('.scratch-item').filter({hasText:`LEFT-${prefix}`}).getByRole('button',{name:'删除',exact:true}).click();
  await page.getByRole('button',{name:'回收站',exact:true}).click();
  await page.locator('.scratch-item').filter({hasText:`LEFT-${prefix}`}).getByRole('button',{name:'恢复',exact:true}).click();
  await page.getByRole('button',{name:'草稿',exact:true}).click();
  await page.locator('.scratch-open').filter({hasText:`LEFT-${prefix}`}).click();
  await wait(prefix=>document.querySelector('.cm-content')?.textContent?.includes(`LEFT-${prefix}`),prefix);
  checks.push('explicit draft deletion is recoverable through the recycle area');
  return {checks,count:checks.length,limitations:['Synthetic composition is not a physical Windows IME test.','IndexedDB fault injection is the shared frontend failure contract, not a native disk-full UI test.']};
}
