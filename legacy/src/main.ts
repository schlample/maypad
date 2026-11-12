import './style.css';
import { EditorState, Compartment, StateEffect, StateField } from '@codemirror/state';
import { EditorView, keymap, lineNumbers, highlightActiveLine, drawSelection, Decoration, type DecorationSet } from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, indentWithTab, undo, redo, isolateHistory } from '@codemirror/commands';
import { defaultHighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { invoke } from '@tauri-apps/api/core';
import { createDocument, defaultSession, title, dirty, pathKey, fileFormat, type Document, type Session } from './model';
import { loadWorkspace, persistWorkspace, loadDocument, searchDocuments, isTauri, readFile, writeFile, fingerprint } from './storage';
import { SearchClient } from './search-client';
import type { Query, Match } from './search';
import { DocumentLoader } from './hydration';
import { VirtualList } from './virtual-list';
const startupTimings: Record<string, number | string> = { moduleStart: performance.now(), timeOrigin: performance.timeOrigin, visibility: document.visibilityState };

const root = document.querySelector<HTMLDivElement>('#app')!;
root.innerHTML = `
  <header class="topbar"><span class="brand"><span class="brand-icon">M</span> MyPad</span><nav aria-label="主菜单">
  <details><summary>文件</summary><div class="menu"><button data-action="new">新建临时文档 <kbd>Ctrl N</kbd></button><button data-action="open">打开文件… <kbd>Ctrl O</kbd></button><button data-action="save">保存 <kbd>Ctrl S</kbd></button><button data-action="saveAs">另存为… <kbd>Ctrl Shift S</kbd></button><hr><button data-action="close">关闭标签 <kbd>Ctrl W</kbd></button><button data-action="reopen">重新打开关闭项</button><button data-action="recent">最近文件…</button></div></details>
  <details><summary>编辑</summary><div class="menu"><button data-action="undo">撤销 <kbd>Ctrl Z</kbd></button><button data-action="redo">重做 <kbd>Ctrl Y</kbd></button><hr><button data-action="duplicateLine">复制当前行</button><button data-action="deleteLine">删除当前行</button><button data-action="moveUp">当前行上移</button><button data-action="moveDown">当前行下移</button><button data-action="trim">去除行尾空白</button><button data-action="goto">跳转行… <kbd>Ctrl G</kbd></button></div></details>
  <details><summary>搜索</summary><div class="menu"><button data-action="find">查找 <kbd>Ctrl F</kbd></button><button data-action="replace">替换 <kbd>Ctrl H</kbd></button><button data-action="findAll">在打开文档中查找 <kbd>Ctrl Shift F</kbd></button><button data-action="next">下一个 <kbd>F3</kbd></button><button data-action="previous">上一个 <kbd>Shift F3</kbd></button></div></details>
  <details><summary>视图</summary><div class="menu"><button data-action="sidebar">临时区 <kbd>Ctrl B</kbd></button><button data-action="wrap">切换自动换行</button><button data-action="lines">切换行号</button><button data-action="preview">Markdown 预览 <kbd>Ctrl Shift V</kbd></button><button data-action="theme">切换浅色 / 深色 / 跟随系统</button><button data-action="resetFont">恢复字号</button></div></details>
  <details><summary>帮助</summary><div class="menu"><button data-action="help">快捷键…</button><button data-action="about">关于 MyPad</button></div></details></nav><span class="local-badge">本地保存</span></header>
  <div class="workspace"><aside id="sidebar" hidden><div class="side-heading"><strong>临时区</strong><button data-action="new" title="新建临时文档" aria-label="新建临时文档">＋</button></div><input id="scratch-search" type="search" placeholder="搜索标题或正文" aria-label="搜索临时文档"><div class="side-tabs"><button id="scratch-toggle" class="selected">草稿</button><button id="trash-toggle">回收站</button></div><div id="scratch-list"></div><div class="side-footer">草稿自动保留 · 关闭不删除</div></aside>
  <main><div class="tab-row"><button class="side-switch" data-action="sidebar" title="临时区 Ctrl+B" aria-label="展开临时区">☰</button><div id="tabs" role="tablist"></div><button class="new-tab" data-action="new" title="新建 Ctrl+N" aria-label="新建标签">＋</button></div>
  <section id="search-panel" hidden aria-label="查找替换"><div class="search-row"><textarea id="query" rows="1" placeholder="查找内容" aria-label="查找内容"></textarea><select id="search-mode" aria-label="查找模式"><option value="literal">普通文字</option><option value="escaped">转义字符</option><option value="regex">正则表达式</option></select><button data-action="previous" title="上一个 Shift+F3">↑</button><button data-action="next" title="下一个 F3">↓</button><button data-action="hideSearch" aria-label="关闭查找">×</button></div>
  <div class="search-options"><label><input type="checkbox" id="case">区分大小写</label><label><input type="checkbox" id="whole">全词</label><label><input type="checkbox" id="selection">选区内</label><select id="scope" aria-label="查找范围"><option value="current">当前文档</option><option value="open">所有打开文档</option></select><span id="search-count" role="status"></span><button data-action="cancelSearch">取消搜索</button></div>
  <div id="replace-row" class="search-row" hidden><textarea id="replacement" rows="1" placeholder="替换为" aria-label="替换内容"></textarea><button data-action="replaceOne">替换</button><button data-action="replaceAll">全部替换 · 当前文档</button></div></section>
  <div id="content"><div id="editor"></div><article id="preview" class="markdown-body" hidden></article></div><div id="search-results" hidden></div>
  <footer><span id="save-status" role="status">正在加载…</span><span class="status-spacer"></span><span id="position"></span><select id="encoding" aria-label="文本编码"><option>UTF-8</option><option>UTF-8 BOM</option><option>UTF-16LE</option><option>UTF-16BE</option><option>GBK</option></select><select id="line-ending" aria-label="换行符"><option>CRLF</option><option>LF</option></select><select id="document-mode" aria-label="文档模式"><option value="text">纯文本</option><option value="markdown">Markdown</option></select><button id="view-mode" data-action="preview" hidden>预览</button></footer>
  </main></div><div id="toast" role="status" hidden></div><dialog id="modal"></dialog>`;

const el = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const docs = new Map<string, Document>(); const states = new Map<string, EditorState>(); const ack = new Map<string, number>();
let session: Session = defaultSession(); let editor: EditorView; let restoring = false; let trash = false;
let previewMode: 'source' | 'split' | 'preview' = 'source'; let previewTimer: ReturnType<typeof setTimeout>;
let renderedPreviewId='',renderedPreviewText='',renderedPreviewPath:string|null=null;
let debounce: ReturnType<typeof setTimeout> | undefined, deadline: ReturnType<typeof setTimeout> | undefined;
let persistence: Promise<void> = Promise.resolve(), persistFailed = false, closing = false, previousSession = '';
let scratchTimer: ReturnType<typeof setTimeout>, toastTimer: ReturnType<typeof setTimeout>;
let nativeEventsReady=false, watchedFileKey='', watchRevision=0, watchPromise:Promise<void>=Promise.resolve();
let externalTimer:ReturnType<typeof setTimeout>, externalCheckRunning=false;
const pendingExternal=new Set<string>(),savingPaths=new Set<string>(),externalAcknowledged=new Map<string,string>();
const wrapConfig = new Compartment(), linesConfig = new Compartment(), languageConfig = new Compartment();
const searchClient = new SearchClient(); let searchSequence = 0, searchTimer: ReturnType<typeof setTimeout>;
let matches: Match[] = [], matchIndex = -1, matchDocument = '', matchText = '';
let globalSearchPage=0,navigationMatch:Match|null=null,navigationKey='';
const setHighlights = StateEffect.define<Match[]>();
const highlights = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, transaction) {
    if (transaction.docChanged) value = Decoration.none;
    for (const effect of transaction.effects) if (effect.is(setHighlights)) value = Decoration.set(effect.value.filter(m => m.to > m.from).map(m => Decoration.mark({ class: 'search-highlight' }).range(m.from, m.to)), true);
    return value;
  },
  provide: field => EditorView.decorations.from(field)
});
let searchSelection: { from: number; to: number } | null = null;
const current = () => docs.get(session.active)!;
const message = (text: string) => { el('toast').textContent = text; el('toast').hidden = false; clearTimeout(toastTimer); toastTimer = setTimeout(() => el('toast').hidden = true, 5000); };
function bump(d: Document) { d.version++; d.modifiedAt = Date.now(); schedulePersist(); }
function schedulePersist() {
  el('save-status').textContent = '正在保留…'; clearTimeout(debounce); debounce = setTimeout(() => void flush().catch(reportPersistence), 300);
  deadline ??= setTimeout(() => void flush().catch(reportPersistence), 1000);
}
function reportPersistence(error: unknown) { persistFailed = true; el('save-status').textContent = '保留失败 · 请另存为'; el('save-status').classList.add('error'); message(`草稿保留失败：${error}`); }
function flush(): Promise<void> {
  clearTimeout(debounce); clearTimeout(deadline); debounce = undefined; deadline = undefined;
  const run = async () => {
    const changed = [...docs.values()].filter(d => ack.get(d.id) !== d.version).map(d => structuredClone(d));
    const snapshot = structuredClone(session), serialized = JSON.stringify(snapshot);
    if (!changed.length && serialized === previousSession && !persistFailed) return;
    await persistWorkspace(changed, snapshot);
    for (const d of changed) ack.set(d.id, d.version); previousSession = serialized; persistFailed = false; limitCache();
    el('save-status').classList.remove('error'); updateStatus();
    if (isTauri() && changed.some(d=>Boolean(d.path||d.text||d.customTitle||(d.loaded===false&&d.displayTitle&&d.displayTitle!=='未命名')))) void invoke('backup_workspace').catch(e => message(`草稿已保留，但备份失败：${e}`));
  };
  const result = persistence.catch(() => {}).then(run); persistence = result; return result;
}
const documentLoader = new DocumentLoader(loadDocument);
async function ensureLoaded(d: Document) {
  if (d.loaded !== false) return;
  if (ack.get(d.id) !== d.version) await flush();
  await documentLoader.load(d);
}
function limitCache() {
  let size = [...docs.values()].reduce((n, d) => n + (d.loaded === false ? 0 : 2 * (d.text.length + d.savedText.length)), 0);
  for (const [id, d] of docs) {
    if (id === session.active || d.loaded === false || ack.get(id) !== d.version) continue;
    if (size <= 16 * 1024 * 1024 && states.size <= 12) break;
    const bytes = 2 * (d.text.length + d.savedText.length); d.displayTitle = title(d); d.unloadedDirty = d.text!==d.savedText; d.loaded = false; d.text = ''; d.savedText = ''; states.delete(id); size -= bytes;
  }
}
function updateStatus() {
  if (!current() || persistFailed) return;
  const d = current(); el('save-status').textContent = ack.get(d.id) !== d.version ? '正在保留…' : dirty(d) ? '草稿已保留 · 文件未写回' : d.path ? '文件已保存' : '草稿已保留';
  const selection = editor.state.selection.main, line = editor.state.doc.lineAt(selection.head);
  el('position').textContent = `${line.number}:${selection.head - line.from + 1}${selection.empty ? '' : ` · 选中 ${selection.to - selection.from}`} · ${editor.state.doc.length} 字符`;
  document.title = `${title(d)}${dirty(d) ? ' •' : ''} — MyPad`;
}
function configure() {
  editor.dispatch({ effects: [wrapConfig.reconfigure(session.wrap && !current().large ? EditorView.lineWrapping : []), linesConfig.reconfigure(session.lineNumbers ? lineNumbers() : [])] });
  root.style.setProperty('--editor-font-size', `${session.fontSize}px`); root.dataset.theme = session.theme; applyLanguage();
}
let languageGeneration = 0;
function applyLanguage() {
  const id = session.active, generation = ++languageGeneration; const d = current();
  if (d.mode === 'markdown' && !d.large) void import('@codemirror/lang-markdown').then(({ markdown }) => { if (session.active === id && generation === languageGeneration) editor.dispatch({ effects: languageConfig.reconfigure([markdown(), syntaxHighlighting(defaultHighlightStyle)]) }); });
  else editor.dispatch({ effects: languageConfig.reconfigure([]) });
}
function makeState(d: Document) {
  return EditorState.create({ doc: d.text, selection: { anchor: Math.min(d.cursor, d.text.length) }, extensions: [history(), drawSelection(), highlightActiveLine(), highlights, keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]), wrapConfig.of(session.wrap && !d.large ? EditorView.lineWrapping : []), linesConfig.of(session.lineNumbers ? lineNumbers() : []), languageConfig.of([]), EditorView.contentAttributes.of({ 'aria-label': '文本编辑区', spellcheck: 'false' }), EditorView.updateListener.of(update => {
    if (restoring || !current()) return;
    if (update.docChanged) { const d = current(); d.text = update.state.doc.toString();const wasLarge=d.large; d.large ||= d.text.length > 10 * 1024 * 1024;if(d.large&&!wasLarge)queueMicrotask(()=>{if(current()===d){configure();syncControls();}}); bump(d); renderTabs(); queuePreview(); if (searchSelection) { searchSelection = null; el<HTMLInputElement>('selection').checked = false; el<HTMLInputElement>('selection').disabled = true; } if (!el('search-panel').hidden) queueSearch(); }
    if (update.selectionSet || update.docChanged) { const cursor = update.state.selection.main.head; if (current().cursor !== cursor) { current().cursor = cursor; if (!update.docChanged) bump(current()); } updateStatus(); }
  })] });
}
let switchGeneration = 0;
async function switchTo(id: string) {
  const next = docs.get(id); if (!next || next.deletedAt) return;
  const generation = ++switchGeneration;
  try { await ensureLoaded(next); } catch (error) { message(`无法载入草稿：${error}`); return; }
  if (generation !== switchGeneration || docs.get(id) !== next || next.deletedAt) return;
  if (editor && current()) { current().cursor = editor.state.selection.main.head; states.set(session.active, editor.state); }
  session.active = id; if (!session.tabs.includes(id)) session.tabs.push(id);
  restoring = true; editor.setState(states.get(id) ?? makeState(next)); restoring = false;
  configure(); renderTabs(); syncControls();clearTimeout(previewTimer);void updatePreview(); updateStatus(); schedulePersist(); editor.focus();
  limitCache();
  requestExternalCheck();
  if (!el('search-panel').hidden) { searchSelection = null; el<HTMLInputElement>('selection').checked = false; queueSearch(el<HTMLSelectElement>('scope').value!=='open'); }
}
async function newDocument() { const d = createDocument(); docs.set(d.id, d); await switchTo(d.id); renderScratch(); return d; }
function syncControls() {
  const d = current(); el<HTMLSelectElement>('document-mode').value = d.mode; el<HTMLSelectElement>('encoding').value = d.encoding === 'UTF-8' && d.bom ? 'UTF-8 BOM' : d.encoding;
  el<HTMLSelectElement>('line-ending').value = d.lineEnding; el('view-mode').hidden = d.mode !== 'markdown'; if (d.mode === 'text' || d.large) previewMode = 'source';
}
function renderTabs() {
  const container = el('tabs'); container.replaceChildren();
  for (const id of session.tabs) { const d = docs.get(id); if (!d || d.deletedAt) continue;
    const tab = document.createElement('div'); tab.className = `tab${id === session.active ? ' active' : ''}`; tab.setAttribute('role', 'tab'); tab.setAttribute('aria-selected', String(id === session.active)); tab.draggable = true;
    const name = document.createElement('button'); name.className = 'tab-name'; name.textContent = `${dirty(d) ? '• ' : ''}${title(d)}`; name.title = d.path || title(d); name.onclick = () => switchTo(id);
    const close = document.createElement('button'); close.className = 'tab-close'; close.textContent = '×'; close.setAttribute('aria-label', `关闭 ${title(d)}`); close.onclick = () => void closeTab(id);
    tab.append(name, close); tab.ondragstart = e => { e.dataTransfer?.setData('text/mypad-tab', id); }; tab.ondragover = e => e.preventDefault();
    tab.ondrop = e => { e.preventDefault(); const source = e.dataTransfer?.getData('text/mypad-tab'); if (source && source !== id) { session.tabs = session.tabs.filter(t => t !== source); session.tabs.splice(session.tabs.indexOf(id), 0, source); renderTabs(); schedulePersist(); } }; container.append(tab);
  }
  container.querySelector('.tab.active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  void syncWatchedFiles();
}
function syncWatchedFiles():Promise<void>{
  if(!nativeEventsReady)return Promise.resolve();
  const paths=[...new Set(session.tabs.map(id=>docs.get(id)?.path).filter((p):p is string=>Boolean(p)))].sort(),key=JSON.stringify(paths);
  if(key===watchedFileKey)return watchPromise;watchedFileKey=key;const revision=++watchRevision;
  return watchPromise=invoke<void>('watch_files',{paths,revision}).catch(error=>{if(revision===watchRevision)watchedFileKey='';message(`文件变更监听失败，仍会在聚焦和保存时复核：${error}`);});
}
function requestExternalCheck(paths?:string[]){
  if(!isTauri())return;
  for(const path of paths??(current()?.path?[current().path!]:[]))pendingExternal.add(pathKey(path));
  if(current()?.path&&pendingExternal.has(pathKey(current().path!))){clearTimeout(externalTimer);externalTimer=setTimeout(()=>void checkExternal(),180);}
}
let scratchGeneration = 0;
let scratchViewKey='';
const scratchList=new VirtualList<Document>(el('scratch-list'),78,d=>{
    const row = document.createElement('div'); row.className = 'scratch-item'; const button = document.createElement('button'); button.className = 'scratch-open';
    const name = document.createElement('strong'); name.textContent = `${d.pinned ? '⌖ ' : ''}${title(d)}`; const snippet = document.createElement('small'); snippet.textContent = d.loaded === false ? '点击继续编辑' : d.text.slice(0, 90).replace(/\n/g, ' '); button.append(name, snippet); button.onclick = () => { if (!trash) void switchTo(d.id); }; row.append(button);
    const options = document.createElement('div'); options.className = 'scratch-actions';
    const action = (label: string, handler: () => void) => { const b = document.createElement('button'); b.textContent = label; b.onclick = handler; options.append(b); };
    if (trash) action('恢复', () => { d.deletedAt = null; bump(d); renderScratch(); message('已恢复到临时区'); });
    else { action(d.pinned ? '取消置顶' : '置顶', () => { d.pinned = !d.pinned; bump(d); renderScratch(); }); action('命名', () => void rename(d)); action('删除', () => void deleteDraft(d)); }
    row.append(options);return row;
});
async function renderScratch() {
  el('sidebar').hidden = !session.sidebar; if (!session.sidebar) return;
  const generation = ++scratchGeneration; const q = el<HTMLInputElement>('scratch-search').value.toLocaleLowerCase();
  let ids = new Set<string>(); try { if (q) ids = new Set(await searchDocuments(q)); } catch (error) { message(`草稿搜索失败：${error}`); return; } if (generation !== scratchGeneration) return;
  const selected = [...docs.values()].filter(d => trash ? d.deletedAt : !d.deletedAt && !d.path && (d.text || d.customTitle || (d.loaded===false&&d.unloadedDirty) || (d.displayTitle && d.displayTitle !== '未命名'))).filter(d => !q || (d.loaded === false ? ids.has(d.id) || title(d).toLocaleLowerCase().includes(q) : `${title(d)}\n${d.text}`.toLocaleLowerCase().includes(q))).sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.modifiedAt - a.modifiedAt);
  const viewKey=JSON.stringify([trash,q]);scratchList.setItems(selected,trash?'回收站为空':'随手写下，稍后再整理。',viewKey!==scratchViewKey);scratchViewKey=viewKey;
  el('scratch-toggle').classList.toggle('selected', !trash); el('trash-toggle').classList.toggle('selected', trash);
}
async function ask(text: string, choices: string[], input?: string): Promise<{ choice: number; value: string }> {
  const modal = el<HTMLDialogElement>('modal'); if (modal.open) return { choice: -1, value: '' };
  modal.replaceChildren(); const heading = document.createElement('h2'); heading.textContent = 'MyPad'; const body = document.createElement('p'); body.textContent = text; modal.append(heading, body);
  let field: HTMLInputElement | undefined; if (input !== undefined) { field = document.createElement('input'); field.value = input; field.setAttribute('aria-label', '输入内容'); modal.append(field); }
  return new Promise(resolve => { const finish = (choice: number) => { modal.close(); modal.oncancel = null; resolve({ choice, value: field?.value ?? '' }); requestExternalCheck([]); };
    const buttons = document.createElement('div'); buttons.className = 'dialog-actions'; choices.forEach((label, i) => { const b = document.createElement('button'); b.textContent = label; if (!i) b.className = 'primary'; b.onclick = () => finish(i); buttons.append(b); }); modal.append(buttons); modal.oncancel = e => { e.preventDefault(); finish(-1); }; modal.showModal(); field?.focus(); field?.select(); });
}
async function rename(d: Document) { const r = await ask('为临时文档命名', ['确定', '取消'], title(d)); if (r.choice === 0) { d.customTitle = r.value.trim(); bump(d); renderScratch(); renderTabs(); } }
async function deleteDraft(d: Document) { await flush(); d.deletedAt = Date.now(); bump(d); session.tabs = session.tabs.filter(t => t !== d.id); states.delete(d.id); if (session.active === d.id) session.tabs.length ? await switchTo(session.tabs.at(-1)!) : await newDocument(); renderTabs(); renderScratch(); }
const recentlyClosed: string[] = [];
async function closeTab(id: string) {
  const d = docs.get(id); if (!d) return;
  try { if (dirty(d)) { const r = await ask(`“${title(d)}”有未写回文件的修改。`, ['保存并关闭', '保留草稿并关闭', '取消']); if (r.choice === 0) { await switchTo(id); if (!await save()) return; } else if (r.choice !== 1) return; }
    await flush(); if (d.text || d.customTitle || d.path || (d.loaded===false&&(d.unloadedDirty||d.displayTitle&&d.displayTitle!=='未命名'))) recentlyClosed.push(id); else docs.delete(id); session.tabs = session.tabs.filter(t => t !== id); states.delete(id);
    if (session.active === id) session.tabs.length ? await switchTo(session.tabs.at(-1)!) : await newDocument(); renderTabs(); renderScratch(); schedulePersist();
  } catch (error) { reportPersistence(error); }
}
async function openPath(path: string, encoding?: string) {
  const existing = [...docs.values()].find(d => d.path && pathKey(d.path) === pathKey(path) && !d.deletedAt); if (existing) { await switchTo(existing.id); return; }
  try { const data = await readFile(path, encoding); const d = { ...createDocument(data.text), ...data, savedText: data.text, mode: path.toLowerCase().endsWith('.md') ? 'markdown' : 'text' } as Document;
    d.savedFormat = fileFormat(d);
    const canonical = [...docs.values()].find(x => x.path && pathKey(x.path) === pathKey(data.path) && !x.deletedAt); if (canonical) return switchTo(canonical.id);
    docs.set(d.id, d); session.recent = [data.path, ...session.recent.filter(p => pathKey(p) !== pathKey(data.path))].slice(0, 30); await switchTo(d.id);await syncWatchedFiles();
    if (d.large) message('大文件或超长行模式：预览、语法分析与自动换行已关闭'); if (d.mixed) message('检测到混合换行，保存时会先确认统一格式');
  } catch (error) { if (String(error).includes('ENCODING:') && !encoding) { const r = await ask(String(error), ['按 GBK 打开', '取消']); if (r.choice === 0) await openPath(path, 'GBK'); } else message(String(error)); }
}
async function open() {
  if (isTauri()) { const { open } = await import('@tauri-apps/plugin-dialog'); const paths = await open({ multiple: true, filters: [{ name: '文本文件', extensions: ['txt', 'md', 'markdown', 'log', 'json', 'csv', 'xml', 'yaml', 'yml'] }, { name: '所有文件', extensions: ['*'] }] }); if (paths) for (const path of Array.isArray(paths) ? paths : [paths]) await openPath(path); }
  else { const input = document.createElement('input'); input.type = 'file'; input.multiple = true; input.onchange = async () => { for (const f of input.files ?? []) { if (f.size > 50 * 1024 * 1024) { message('文件超过 50 MiB'); continue; } const text = await f.text(); const d = createDocument(text.replace(/\r\n/g, '\n')); d.customTitle = f.name; d.mode = f.name.endsWith('.md') ? 'markdown' : 'text'; docs.set(d.id, d); switchTo(d.id); } }; input.click(); }
}
async function save(as = false, selectedPath?: string): Promise<boolean> {
  const d = current(); const snapshot = structuredClone(d);
  let savingPath:string|undefined;
  if (d.mixed && (await ask(`文件含混合换行，保存将统一为 ${d.lineEnding}。`, ['保存', '取消'])).choice !== 0) return false;
  if (!isTauri()) { const blob = new Blob([d.lineEnding === 'CRLF' ? d.text.replace(/\n/g, '\r\n') : d.text], { type: 'text/plain;charset=utf-8' }); const url = URL.createObjectURL(blob); const a = document.createElement('a'); a.href = url; a.download = `${title(d)}${/\.(txt|md)$/.test(title(d)) ? '' : d.mode === 'markdown' ? '.md' : '.txt'}`; a.click(); setTimeout(() => URL.revokeObjectURL(url), 1000); message('浏览器预览已导出 UTF-8 文件；原生文件保存需桌面版'); return true; }
  try { let path = selectedPath ?? (as ? null : d.path);
    if (!path) { const { save } = await import('@tauri-apps/plugin-dialog'); path = await save({ defaultPath: d.path ?? `${d.customTitle || '未命名'}.${d.mode === 'markdown' ? 'md' : 'txt'}`, filters: [{ name: d.mode === 'markdown' ? 'Markdown' : '纯文本', extensions: [d.mode === 'markdown' ? 'md' : 'txt'] }] }); if (!path) return false; }
    const other = [...docs.values()].find(x => x.id !== d.id && x.path && pathKey(x.path) === pathKey(path!) && !x.deletedAt); if (other) { message('该文件已在其他标签中打开，请切换到该标签'); return false; }
    savingPath=pathKey(path);savingPaths.add(savingPath);
    let expected = d.path && pathKey(path) === pathKey(d.path) ? d.fingerprint : null;
    try { const actual = await fingerprint(path); if (actual !== expected) { const r = await ask('目标文件已存在或被外部修改。覆盖会替换磁盘内容。', ['确认覆盖', '取消']); if (r.choice !== 0) {externalAcknowledged.set(savingPath,actual);return false;} expected = actual; } } catch (error) { if (expected) { message(`无法核对原文件：${error}；请另存为`); return false; } }
    const result = await writeFile(snapshot, path, expected); d.path = path; d.customTitle = ''; d.fingerprint = result; d.savedText = snapshot.text; d.savedFormat = fileFormat(snapshot); d.mixed = false;d.externalChanged=false; bump(d); await flush();
    session.recent = [path, ...session.recent.filter(p => pathKey(p) !== pathKey(path!))].slice(0, 30); renderTabs(); renderScratch(); updateStatus();queuePreview();await syncWatchedFiles(); return true;
  } catch (error) { message(`保存失败：${error}`); return false; }
  finally{if(savingPath)savingPaths.delete(savingPath);requestExternalCheck([]);}
}
async function checkExternal() {
  if (!isTauri() || !current()?.path || closing || externalCheckRunning || el<HTMLDialogElement>('modal').open) return;
  const d = current(),sourcePath=d.path!,key=pathKey(sourcePath);if(savingPaths.has(key)||!pendingExternal.has(key))return;
  pendingExternal.delete(key);externalCheckRunning=true;
  try { const latest = await fingerprint(sourcePath);if(current()!==d||pathKey(d.path??'')!==key){pendingExternal.add(key);return;} if (latest === d.fingerprint) {if(d.externalChanged){d.externalChanged=false;bump(d);updateStatus();}return;}if(externalAcknowledged.get(key)===latest)return;
    const result = await ask(`“${title(d)}”已被外部修改。${dirty(d) ? '重新载入前会保留当前修改的恢复副本。' : ''}`, ['重新载入', '保留当前内容', '另存为']);
    if (result.choice === 0) { await flush();const version=d.version;let data:Awaited<ReturnType<typeof readFile>>;
      try{data=await readFile(sourcePath);}catch(error){if(!String(error).includes('ENCODING:'))throw error;let known=d.encoding;try{if(d.savedFormat)known=JSON.parse(d.savedFormat)[0];}catch{}
        if(known!=='GBK'&&(await ask('外部文件不是有效 UTF-8，是否按 GBK 重新载入？',['按 GBK 重新载入','取消'])).choice!==0){d.externalChanged=true;bump(d);externalAcknowledged.set(key,latest);updateStatus();return;}data=await readFile(sourcePath,'GBK');}
      if(d.version!==version||pathKey(d.path??'')!==key){pendingExternal.add(key);message('读取期间本地内容发生变化，未覆盖编辑内容');return;}
      if (dirty(d)) { const recovery = createDocument(d.text);Object.assign(recovery,{mode:d.mode,encoding:d.encoding,bom:d.bom,lineEnding:d.lineEnding,cursor:d.cursor,large:d.large}); recovery.customTitle = `${title(d)}（重载前恢复）`; docs.set(recovery.id, recovery); }
      Object.assign(d, data, { savedText: data.text,externalChanged:false });externalAcknowledged.delete(key); d.savedFormat = fileFormat(d); bump(d); states.delete(d.id); if (session.active === d.id) { restoring = true; editor.setState(makeState(d)); restoring = false; configure(); syncControls(); queuePreview(); } await flush(); renderTabs(); }
    else if (result.choice === 2) {if(!await save(true)){d.externalChanged=true;bump(d);externalAcknowledged.set(key,latest);updateStatus();}}
    else {d.externalChanged=true;bump(d);externalAcknowledged.set(key,latest);renderTabs();updateStatus();}
  } catch (error) {if(docs.get(d.id)===d&&pathKey(d.path??'')===key&&!d.externalChanged){d.externalChanged=true;bump(d);updateStatus();} message(`无法检查文件状态：${error}`); }
  finally{externalCheckRunning=false;requestExternalCheck([]);}
}
function queuePreview() { clearTimeout(previewTimer); previewTimer = setTimeout(() => void updatePreview(), 300); }
async function updatePreview() {
  const d = current(); const article = el('preview'); const visible = d.mode === 'markdown' && previewMode !== 'source' && !d.large;
  article.hidden = !visible; el('editor').hidden = visible && previewMode === 'preview'; el('content').classList.toggle('split', visible && previewMode === 'split'); el('view-mode').textContent = previewMode === 'source' ? '预览' : previewMode === 'split' ? '仅预览' : '源码';
  if (!visible) { article.replaceChildren();renderedPreviewId='';renderedPreviewText='';renderedPreviewPath=null; return; } if (d.text.length > 1024 * 1024) { article.textContent = '内容超过 1 MiB，首版不提供预览。源码仍可编辑。';renderedPreviewId='';renderedPreviewText='';renderedPreviewPath=null; return; }
  const id = d.id,text=d.text,path=d.path;if(renderedPreviewId===id&&renderedPreviewText===text&&renderedPreviewPath===path)return;
  const { renderMarkdown } = await import('./preview'); if (session.active !== id || current().text!==text || current().path!==path || current().mode!=='markdown' || previewMode === 'source') return;
  if(renderedPreviewId===id&&renderedPreviewText===text&&renderedPreviewPath===path)return;
  article.replaceChildren(renderMarkdown(text));renderedPreviewId=id;renderedPreviewText=text;renderedPreviewPath=path;
  if (isTauri() && path) for (const image of article.querySelectorAll<HTMLImageElement>('img[data-local-src]')) {
    try { const src = await invoke<string>('read_image', { base: path, relative: decodeURIComponent(image.dataset.localSrc!) }); if (image.isConnected && session.active === id && current().text===text&&current().path===path) image.src = src; } catch (error) { image.alt += `（${error}）`; }
  }
}
el('preview').addEventListener('click', event => {
  const target = event.target as HTMLElement; const image = target.closest<HTMLImageElement>('img[data-remote-src]');
  if (image) { image.src = image.dataset.remoteSrc!; delete image.dataset.remoteSrc; image.title = ''; return; }
  const link = target.closest<HTMLAnchorElement>('a[href]'); if (!link) return;
  if (isTauri()) { event.preventDefault(); if (/^https?:\/\//i.test(link.href)) void invoke('open_external', { url: link.href }).catch(e => message(String(e))); else message('首版仅支持在系统浏览器打开 HTTP / HTTPS 链接'); }
});
function togglePreview() { if (current().large) return message('大文件模式不提供预览'); if (current().mode !== 'markdown') { current().mode = 'markdown'; bump(current()); applyLanguage(); syncControls(); } previewMode = previewMode === 'source' ? 'split' : previewMode === 'split' ? 'preview' : 'source'; return updatePreview(); }
function showSearch(replace = false, all = false) { el('search-panel').hidden = false; el('replace-row').hidden = !replace; el<HTMLSelectElement>('scope').value = all ? 'open' : 'current'; searchSelection = null; el<HTMLInputElement>('selection').checked = false;
  const sel = editor.state.selection.main; if (!sel.empty) { searchSelection = { from: sel.from, to: sel.to }; const text = editor.state.sliceDoc(sel.from, sel.to); if (!text.includes('\n')) el<HTMLTextAreaElement>('query').value = text; }
  el<HTMLInputElement>('selection').disabled = !searchSelection || all; el<HTMLTextAreaElement>('query').focus(); el<HTMLTextAreaElement>('query').select(); queueSearch(); }
function query(): Query { const selected = el<HTMLInputElement>('selection').checked && searchSelection; return { text: el<HTMLTextAreaElement>('query').value, replacement: el<HTMLTextAreaElement>('replacement').value, mode: el<HTMLSelectElement>('search-mode').value as Query['mode'], caseSensitive: el<HTMLInputElement>('case').checked, wholeWord: el<HTMLInputElement>('whole').checked, ...(selected ? { from: selected.from, to: selected.to } : {}) }; }
function queueSearch(resetPage=true) { if(resetPage)globalSearchPage=0;clearTimeout(searchTimer); searchTimer = setTimeout(() => void runSearch(), 180); }
async function runSearch() {
  const sequence = ++searchSequence; const q = query(); matches = []; matchIndex = -1;navigationMatch=null; el('search-count').textContent = '查找中…'; const results = el('search-results'); results.replaceChildren();
  const all = el<HTMLSelectElement>('scope').value === 'open'; results.hidden = !all; el('replace-row').querySelectorAll('button').forEach(b => b.disabled = all); let total = 0;
  editor.dispatch({ effects: setHighlights.of([]) });
  const pageStart=globalSearchPage*1000;
  try { for (const id of all ? [...session.tabs] : [session.active]) { const d = docs.get(id); if (!d || d.deletedAt) continue; await ensureLoaded(d); if (sequence !== searchSequence) return; const text = d.text; const result = await searchClient.run(text, all?{...q,resultOffset:Math.max(0,pageStart-total)}:q); if (sequence !== searchSequence || d.text !== text) return;
      const documentStart=total;
      total += result.total; if (!all) { matches = result.matches; matchDocument = id; matchText = text; editor.dispatch({ effects: setHighlights.of(matches) }); }
      else if(documentStart<pageStart+1000)for (const match of result.matches) { if (results.childElementCount >= 1000) break; const b = document.createElement('button'); b.className = 'search-result'; b.textContent = `${title(d)} · ${match.line}  ${match.snippet}`; const version = d.version; b.onclick = async () => { await switchTo(id); if (session.active !== id || d.version !== version) { message('文档已变化，请重新查找'); queueSearch(); return; } editor.dispatch({ selection: { anchor: match.from, head: match.to }, effects: EditorView.scrollIntoView(match.from, { y: 'center' }) }); editor.focus(); }; results.append(b); }
      if (all) limitCache();
    }
    if(sequence!==searchSequence)return;
    if(all&&total>0&&pageStart>=total){globalSearchPage=0;await runSearch();return;}
    el('search-count').textContent = `${total} 处匹配${all&&total>1000?`（第 ${pageStart+1}–${Math.min(total,pageStart+1000)} 项）`:''}`;
    if(all&&total>1000){const pager=document.createElement('div');pager.className='result-pager';const previous=document.createElement('button'),next=document.createElement('button'),position=document.createElement('span');previous.textContent='上一页';next.textContent='下一页';previous.disabled=globalSearchPage===0;next.disabled=pageStart+1000>=total;position.textContent=`${globalSearchPage+1} / ${Math.ceil(total/1000)} 页`;previous.onclick=()=>{globalSearchPage--;void runSearch();};next.onclick=()=>{globalSearchPage++;void runSearch();};pager.append(previous,position,next);results.append(pager);}
  } catch (error) { if (sequence === searchSequence) el('search-count').textContent = String(error).replace(/^Error: /, ''); }
}
async function nextMatch(direction: number) {
  clearTimeout(searchTimer);const sequence=++searchSequence,d=current(),id=d.id,text=d.text,q=query(),key=JSON.stringify(q),selection=editor.state.selection.main;let cursor=direction>0?selection.to:selection.from;
  if(navigationMatch?.from===navigationMatch?.to&&navigationMatch&&matchDocument===id&&matchText===text&&navigationKey===key&&selection.from===navigationMatch.from&&selection.to===navigationMatch.to)cursor+=direction>0?((text.codePointAt(cursor)??0)>0xffff?2:1):-1;
  try{const result=await searchClient.run(text,{...q,navigation:{cursor,direction:direction>0?1:-1}});
    if(sequence!==searchSequence||session.active!==id||current().text!==text||JSON.stringify(query())!==key||editor.state.selection.main.from!==selection.from||editor.state.selection.main.to!==selection.to)return;
    const m=result.navigation;if(!m){el('search-count').textContent='0 处匹配';return;}matches=result.matches;matchIndex=result.navigationIndex??0;matchDocument=id;matchText=text;navigationMatch=m;navigationKey=key;
    const marks=matches.some(x=>x.from===m.from&&x.to===m.to)?matches:[...matches,m];editor.dispatch({selection:{anchor:m.from,head:m.to},effects:[setHighlights.of(marks),EditorView.scrollIntoView(m.from,{y:'center'})]});el('search-count').textContent=`${matchIndex+1} / ${result.total}`;editor.focus();
  }catch(error){if(sequence===searchSequence)el('search-count').textContent=String(error).replace(/^Error: /,'');}
}
async function replace(all: boolean) {
  if (el<HTMLSelectElement>('scope').value !== 'current') return; const d = current(), id = d.id, version = d.version, q = query(); if (!q.text) return;
  const selection=editor.state.selection.main;
  try { const result = await searchClient.run(d.text, all?q:{...q,navigation:{cursor:selection.to,direction:1,selection:{from:selection.from,to:selection.to}}}, all); if (id !== session.active || current().version !== version || JSON.stringify(query())!==JSON.stringify(q)) return message('文档已变化，请重新替换');
    if (all) { if (result.total) { editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: result.output! }, annotations: isolateHistory.of('full') }); message(`已替换 ${result.total} 处，可按 Ctrl+Z 撤销`); } }
    else {const m=result.navigation;if(m){let anchor=m.from+m.replacement.length;if(m.from===m.to)anchor+=((d.text.codePointAt(m.to)??0)>0xffff?2:1);const length=d.text.length-(m.to-m.from)+m.replacement.length;if(anchor>length)anchor=0;editor.dispatch({changes:{from:m.from,to:m.to,insert:m.replacement},selection:{anchor},annotations:isolateHistory.of('full')});}}
    searchSelection = null; el<HTMLInputElement>('selection').checked = false; await runSearch(); editor.focus();
  } catch (error) { message(String(error)); }
}
function lineOperation(op: string) {
  const state = editor.state, selection = state.selection.main, line = state.doc.lineAt(selection.head);
  if (op === 'trim') { const changes = []; for (let n = 1; n <= state.doc.lines; n++) { const l = state.doc.line(n), m = l.text.match(/[\t ]+$/); if (m) changes.push({ from: l.to - m[0].length, to: l.to }); } editor.dispatch({ changes }); }
  else if (op === 'duplicateLine') editor.dispatch({ changes: { from: line.to, insert: `\n${line.text}` } });
  else if (op === 'deleteLine') editor.dispatch({ changes: { from: line.from, to: Math.min(state.doc.length, line.to + 1) } });
  else if (op === 'moveUp' && line.number > 1) { const before = state.doc.line(line.number - 1); editor.dispatch({ changes: { from: before.from, to: line.to, insert: `${line.text}\n${before.text}` }, selection: { anchor: before.from } }); }
  else if (op === 'moveDown' && line.number < state.doc.lines) { const after = state.doc.line(line.number + 1); editor.dispatch({ changes: { from: line.from, to: after.to, insert: `${after.text}\n${line.text}` }, selection: { anchor: line.from + after.length + 1 } }); }
  editor.focus();
}
const actions: Record<string, () => unknown> = {
  new: newDocument, open, save: () => save(), saveAs: () => save(true), close: () => closeTab(session.active), reopen: () => { const id = recentlyClosed.pop(); if (id) switchTo(id); else message('没有最近关闭的标签'); }, undo: () => { undo(editor); editor.focus(); }, redo: () => { redo(editor); editor.focus(); },
  sidebar: () => { session.sidebar = !session.sidebar; renderScratch(); schedulePersist(); }, wrap: () => { session.wrap = !session.wrap; configure(); schedulePersist(); }, lines: () => { session.lineNumbers = !session.lineNumbers; configure(); schedulePersist(); }, theme: () => { session.theme = session.theme === 'system' ? 'light' : session.theme === 'light' ? 'dark' : 'system'; configure(); schedulePersist(); message(`外观：${session.theme === 'system' ? '跟随系统' : session.theme === 'dark' ? '深色' : '浅色'}`); }, resetFont: () => { session.fontSize = 15; configure(); schedulePersist(); },
  find: () => showSearch(), replace: () => showSearch(true), findAll: () => showSearch(false, true), next: () => nextMatch(1), previous: () => nextMatch(-1), preview: togglePreview,
  hideSearch: () => { searchClient.cancel(); searchSequence++; editor.dispatch({ effects: setHighlights.of([]) }); el('search-panel').hidden = true; el('search-results').hidden = true; editor.focus(); }, cancelSearch: () => { searchClient.cancel(); searchSequence++; el('search-count').textContent = '搜索已取消'; }, replaceOne: () => replace(false), replaceAll: () => replace(true),
  goto: async () => { const r = await ask(`跳转到行（1–${editor.state.doc.lines}）`, ['跳转', '取消'], String(editor.state.doc.lineAt(editor.state.selection.main.head).number)); if (r.choice === 0) { const n = Number(r.value); if (Number.isInteger(n) && n > 0 && n <= editor.state.doc.lines) { const line = editor.state.doc.line(n); editor.dispatch({ selection: { anchor: line.from }, effects: EditorView.scrollIntoView(line.from, { y: 'center' }) }); editor.focus(); } else message('请输入有效行号'); } },
  recent: async () => { if (!session.recent.length) return message('尚无最近文件'); const r = await ask(`最近文件：\n${session.recent.map((p, i) => `${i + 1}. ${p}`).join('\n')}\n输入序号打开`, ['打开', '取消'], '1'); if (r.choice === 0) { const p = session.recent[Number(r.value) - 1]; if (p) await openPath(p); } },
  duplicateLine: () => lineOperation('duplicateLine'), deleteLine: () => lineOperation('deleteLine'), moveUp: () => lineOperation('moveUp'), moveDown: () => lineOperation('moveDown'), trim: () => lineOperation('trim'),
  help:()=>ask('Ctrl+N 新建临时文档\nCtrl+O 打开文件\nCtrl+S 保存文件\nCtrl+F 查找 · Ctrl+H 替换\nF3 / Shift+F3 下一个 / 上一个匹配\nCtrl+Shift+F 查找所有打开文档\nCtrl+B 临时区 · Ctrl+P 快速切换\nCtrl+G 跳转行 · Ctrl+Shift+V Markdown 预览\n关闭标签不会删除已保留的草稿。',['关闭']),
  about:async()=>{const version=isTauri()?await(await import('@tauri-apps/api/app')).getVersion():'开发预览';return ask(`MyPad ${version}\n文本与 Markdown 临时草稿本。\n草稿保留在本机，Ctrl+S 保存为普通文件。`,['关闭']);},
};
root.addEventListener('click', event => { const button = (event.target as HTMLElement).closest<HTMLButtonElement>('[data-action]'); if (button) { document.querySelectorAll('details[open]').forEach(e => e.removeAttribute('open')); void Promise.resolve(actions[button.dataset.action!]?.()).catch(e => message(String(e))); } });
el('scratch-search').oninput = () => { clearTimeout(scratchTimer); scratchTimer = setTimeout(renderScratch, 120); };
el('scratch-toggle').onclick = () => { trash = false; renderScratch(); }; el('trash-toggle').onclick = () => { trash = true; renderScratch(); };
el('document-mode').onchange = () => { current().mode = el<HTMLSelectElement>('document-mode').value as Document['mode']; bump(current()); applyLanguage(); syncControls();clearTimeout(previewTimer);void updatePreview(); };
el('encoding').onchange = () => { const value = el<HTMLSelectElement>('encoding').value; current().encoding = value === 'UTF-8 BOM' ? 'UTF-8' : value; current().bom = value.endsWith('BOM') || value.startsWith('UTF-16'); bump(current()); };
el('line-ending').onchange = () => { current().lineEnding = el<HTMLSelectElement>('line-ending').value as Document['lineEnding']; bump(current()); };
for (const id of ['query', 'replacement', 'case', 'whole', 'selection', 'search-mode', 'scope']) el(id).addEventListener(id === 'query' || id === 'replacement' ? 'input' : 'change', () => queueSearch());
el('scope').addEventListener('change', () => { const all = el<HTMLSelectElement>('scope').value === 'open'; if (all) el<HTMLInputElement>('selection').checked = false; el<HTMLInputElement>('selection').disabled = all || !searchSelection; });
document.addEventListener('keydown', event => {
  if (event.isComposing || event.keyCode === 229 || el<HTMLDialogElement>('modal').open) return;
  const mod = event.ctrlKey || event.metaKey, key = event.key.toLowerCase(); let action: string | undefined;
  if (mod && !event.altKey) {
    if (key === 'n') action = 'new'; else if (key === 'o') action = 'open'; else if (key === 's') action = event.shiftKey ? 'saveAs' : 'save'; else if (key === 'w') action = 'close'; else if (key === 't' && event.shiftKey) action = 'reopen'; else if (key === 'f') action = event.shiftKey ? 'findAll' : 'find'; else if (key === 'h') action = 'replace'; else if (key === 'b') action = 'sidebar'; else if (key === 'g') action = 'goto'; else if (key === 'v' && event.shiftKey) action = 'preview'; else if (key === '0') action = 'resetFont';
    else if (key === 'tab') { event.preventDefault(); const index = session.tabs.indexOf(session.active); switchTo(session.tabs[(index + (event.shiftKey ? -1 : 1) + session.tabs.length) % session.tabs.length]); }
    else if (key === 'p') { event.preventDefault(); void quickSwitch(); }
  } else if (event.key === 'F3') action = event.shiftKey ? 'previous' : 'next'; else if (event.key === 'Escape' && !el('search-panel').hidden) action = 'hideSearch';
  if (action) { event.preventDefault(); event.stopPropagation(); void Promise.resolve(actions[action]()).catch(e => message(String(e))); }
}, true);
async function quickSwitch() { const r = await ask('输入标题片段，切换打开的文档或草稿', ['查找', '取消'], ''); if (r.choice === 0) { const found = [...docs.values()].filter(d => !d.deletedAt && title(d).toLowerCase().includes(r.value.toLowerCase())).sort((a, b) => b.modifiedAt - a.modifiedAt); if (found[0]) switchTo(found[0].id); else message('没有匹配的文档'); } }
root.addEventListener('wheel', event => { if (event.ctrlKey) { event.preventDefault(); session.fontSize = Math.max(10, Math.min(32, session.fontSize + (event.deltaY < 0 ? 1 : -1))); configure(); schedulePersist(); } }, { passive: false });
window.addEventListener('focus', () => requestExternalCheck());
window.addEventListener('beforeunload', event => { if ([...docs.values()].some(d => ack.get(d.id) !== d.version) || persistFailed) { event.preventDefault(); } });

async function start() {
  startupTimings.loadStart = performance.now();
  const workspace = await loadWorkspace(); for (const d of workspace.documents) { docs.set(d.id, d); ack.set(d.id, d.version); } session = workspace.session;
  startupTimings.workspaceLoaded = performance.now();
  session.tabs = session.tabs.filter(id => docs.has(id) && !docs.get(id)!.deletedAt); const initial = docs.get(session.active) && !docs.get(session.active)!.deletedAt ? session.active : session.tabs[0];
  const document = initial ? docs.get(initial)! : createDocument(); if (!initial) { docs.set(document.id, document); session.tabs.push(document.id); } session.active = document.id;
  await ensureLoaded(document); startupTimings.bodyLoaded = performance.now(); editor = new EditorView({ state: makeState(document), parent: el('editor') }); configure(); renderTabs(); renderScratch(); syncControls(); updateStatus(); editor.focus(); schedulePersist(); startupTimings.editorReady = performance.now();startupTimings.activeDocument=document.id;startupTimings.cursor=editor.state.selection.main.head;startupTimings.textLength=editor.state.doc.length;
  if (isTauri()) { const { getCurrentWindow } = await import('@tauri-apps/api/window'); const window = getCurrentWindow(); await window.onCloseRequested(async event => { event.preventDefault(); if (closing) return; closing = true; try { await flush(); await window.destroy(); } catch (error) { closing = false; reportPersistence(error); } });
    const {listen}=await import('@tauri-apps/api/event');await listen<{paths:string[];error:string|null}>('file-changed',event=>{if(event.payload.error)message(`文件变更监听异常：${event.payload.error}`);else requestExternalCheck(event.payload.paths);});nativeEventsReady=true;await syncWatchedFiles();
    await window.onDragDropEvent(event => { if (event.payload.type === 'drop') for (const path of event.payload.paths) void openPath(path); }); startupTimings.windowHooksReady = performance.now();
    const acceptance = await invoke<{scenario:string;fixtures:string} | null>('mark_ready', { timings: startupTimings });
    if (acceptance) { const { runAcceptance } = await import('./acceptance'); void runAcceptance(acceptance, { current, docs, session, editor, newDocument, switchTo, save, flush, openPath, togglePreview, closeTab, diagnostics: () => ({ cachedEditors: states.size, loadedDocuments: [...docs.values()].filter(d => d.loaded !== false).length, loadedTextBytes: [...docs.values()].reduce((n,d)=>n+(d.loaded===false?0:2*(d.text.length+d.savedText.length)),0), currentVersion:current().version, acknowledgedVersion:ack.get(current().id)??0 }) }); }
  }
}
void start().catch(error => { message(`加载失败：${error}`); el('save-status').textContent = '加载失败，请保留数据目录并重试'; });
