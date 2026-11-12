import { invoke, isTauri } from '@tauri-apps/api/core';
import { type Document, type Workspace, defaultSession, title } from './model';
export { isTauri };
interface Record { id: string; version: number; data: Document }
let browserDB: Promise<IDBDatabase> | undefined;
function db(): Promise<IDBDatabase> {
  return browserDB ??= new Promise((resolve, reject) => {
    const request = indexedDB.open('mypad-workspace', 1);
    request.onupgradeneeded = () => { request.result.createObjectStore('documents', { keyPath: 'id' }); request.result.createObjectStore('settings'); };
    request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error);
  });
}
export async function loadWorkspace(): Promise<Workspace> {
  if (isTauri()) { const value = await invoke<{ documents: Record[]; session: Workspace['session'] }>('load_workspace'); return { documents: value.documents.map(r => r.data), session: { ...defaultSession(), ...value.session } }; }
  const database = await db();
  return new Promise((resolve, reject) => {
    const tx = database.transaction(['documents', 'settings']);
    const docs = tx.objectStore('documents').getAll(); const session = tx.objectStore('settings').get('session');
    tx.oncomplete = () => resolve({ documents: (docs.result as Document[]).map(d => ({ ...d, displayTitle: title(d), text: '', savedText: '', loaded: false, unloadedDirty: d.text !== d.savedText })), session: { ...defaultSession(), ...session.result } }); tx.onerror = () => reject(tx.error);
  });
}
export async function persistWorkspace(documents: Document[], session: Workspace['session']): Promise<void> {
  documents = documents.map(d => ({ ...d, displayTitle: title(d) }));
  if (isTauri()) return invoke('persist_workspace', { records: documents.map(data => ({ id: data.id, version: data.version, data })), session });
  const database = await db();
  return new Promise((resolve, reject) => {
    const tx = database.transaction(['documents', 'settings'], 'readwrite', { durability: 'strict' });
    const store = tx.objectStore('documents');
    for (const document of documents) { const get = store.get(document.id); get.onsuccess = () => { if (!get.result || get.result.version <= document.version) { const data = { ...document }; if (data.loaded === false) { data.text = get.result.text; data.savedText = get.result.savedText; } delete data.loaded; delete data.unloadedDirty; store.put(data); } }; }
    tx.objectStore('settings').put(session, 'session'); tx.oncomplete = () => resolve(); tx.onerror = () => reject(tx.error); tx.onabort = () => reject(tx.error || new Error('草稿写入已取消'));
    const cursor = store.openCursor(); cursor.onsuccess = () => { const c = cursor.result; if (!c) return; const d = c.value as Document; if (!d.path && !d.text && !d.customTitle && !session.tabs.includes(d.id)) c.delete(); c.continue(); };
  });
}
export async function loadDocument(id: string): Promise<Document> {
  if (isTauri()) return invoke('load_document', { id });
  const database = await db(); return new Promise((resolve, reject) => { const request = database.transaction('documents').objectStore('documents').get(id); request.onsuccess = () => request.result ? resolve({ ...request.result, loaded: true }) : reject(new Error('草稿不存在')); request.onerror = () => reject(request.error); });
}
export async function searchDocuments(query: string): Promise<string[]> {
  if (isTauri()) return invoke('search_documents', { query });
  const database = await db(), lower = query.toLocaleLowerCase();
  return new Promise((resolve, reject) => { const found: string[] = []; const tx = database.transaction('documents'), cursor = tx.objectStore('documents').openCursor(); cursor.onsuccess = () => { const c = cursor.result; if (!c) return; const d = c.value as Document; if (`${d.customTitle}\n${d.text}`.toLocaleLowerCase().includes(lower)) found.push(d.id); c.continue(); }; tx.oncomplete = () => resolve(found); tx.onerror = () => reject(tx.error); });
}
export interface FileData { path: string; text: string; encoding: string; bom: boolean; lineEnding: 'LF' | 'CRLF'; mixed: boolean; fingerprint: string; large: boolean }
export async function readFile(path: string, encoding?: string): Promise<FileData> { return invoke('read_file', { path, encoding }); }
export async function writeFile(d: Document, path: string, expected: string | null): Promise<string> { return invoke('save_file', { path, text: d.text, encoding: d.encoding, bom: d.bom, lineEnding: d.lineEnding, expected }); }
export async function fingerprint(path: string): Promise<string> { return invoke('file_fingerprint', { path }); }

