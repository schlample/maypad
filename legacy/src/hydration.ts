import type { Document } from './model';
export class DocumentLoader {
  private pending = new Map<string, Promise<void>>();
  constructor(private read: (id: string) => Promise<Document>) {}
  load(document: Document): Promise<void> {
    if (document.loaded !== false) return Promise.resolve();
    const existing = this.pending.get(document.id); if (existing) return existing;
    const version = document.version;
    const task = this.read(document.id).then(body => {
      if (body.version > document.version) throw new Error('草稿版本已发生外部变化，请重新打开应用');
      if (document.version === version) Object.assign(document, body);
      else { document.text = body.text; document.savedText = body.savedText; }
      document.loaded = true; delete document.unloadedDirty;
    }).finally(() => this.pending.delete(document.id));
    this.pending.set(document.id, task); return task;
  }
}
