export type Mode = 'text' | 'markdown';
export interface Document {
  id: string; text: string; customTitle: string; mode: Mode; path: string | null;
  encoding: string; bom: boolean; lineEnding: 'LF' | 'CRLF'; mixed: boolean;
  fingerprint: string | null; version: number; savedText: string; savedFormat?: string; modifiedAt: number;
  pinned: boolean; deletedAt: number | null; cursor: number; large: boolean;
  loaded?: boolean; unloadedDirty?: boolean; displayTitle?: string;
  externalChanged?: boolean;
}
export interface Session { tabs: string[]; active: string; sidebar: boolean; theme: 'system' | 'light' | 'dark'; wrap: boolean; lineNumbers: boolean; fontSize: number; recent: string[] }
export interface Workspace { documents: Document[]; session: Session }
export const defaultSession = (): Session => ({ tabs: [], active: '', sidebar: false, theme: 'system', wrap: true, lineNumbers: false, fontSize: 15, recent: [] });
export function createDocument(text = ''): Document { return { id: crypto.randomUUID(), text, customTitle: '', mode: 'text', path: null, encoding: 'UTF-8', bom: false, lineEnding: 'CRLF', mixed: false, fingerprint: null, version: 1, savedText: '', modifiedAt: Date.now(), pinned: false, deletedAt: null, cursor: 0, large: false }; }
export function title(d: Document): string {
  if (d.customTitle) return d.customTitle;
  if (d.path) return d.path.split(/[\\/]/).pop() || '未命名';
  if (d.loaded === false) return d.displayTitle || '未命名';
  const start = d.text.search(/\S/); if (start < 0) return '未命名';
  // Inspect only the short title prefix and preserve whole Unicode code points.
  return Array.from(d.text.slice(start, start + 60).split('\n', 1)[0]).slice(0, 30).join('').trim() || '未命名';
}
export function fileFormat(d: Pick<Document, 'encoding' | 'bom' | 'lineEnding'>): string { return JSON.stringify([d.encoding, d.bom, d.lineEnding]); }
export function dirty(d: Document): boolean { return d.path !== null && (Boolean(d.externalChanged) || (d.loaded === false ? Boolean(d.unloadedDirty) : d.text !== d.savedText) || (d.savedFormat !== undefined && fileFormat(d) !== d.savedFormat)); }
export function pathKey(path: string): string { return path.replace(/\\/g, '/').replace(/^\/\/\?\/UNC\//i,'//').replace(/^\/\/\?\//, '').toLowerCase(); }

