import type { Query, SearchResult } from './search';
export class SearchClient {
  private worker: Worker | null = null;
  private pending: { reject: (e: Error) => void; timer: ReturnType<typeof setTimeout> } | null = null;
  private sequence = 0;
  cancel() { this.worker?.terminate(); this.worker = null; if (this.pending) { clearTimeout(this.pending.timer); this.pending.reject(new Error('搜索已取消')); this.pending = null; } }
  run(text: string, query: Query, replace = false): Promise<SearchResult> {
    this.cancel(); const id = ++this.sequence; const worker = this.worker = new Worker(new URL('./search.worker.ts', import.meta.url), { type: 'module' });
    return new Promise((resolve, reject) => {
      const finish = () => { if (this.pending) clearTimeout(this.pending.timer); this.pending = null; worker.terminate(); if (this.worker === worker) this.worker = null; };
      const timeout=query.mode==='regex'?1500:Math.min(10000,1500+Math.floor(text.length/(1024*1024))*150);
      this.pending = { reject, timer: setTimeout(() => { finish(); reject(new Error('搜索超时，请缩小范围或调整正则表达式')); }, timeout) };
      worker.onmessage = event => { if (event.data.id !== id) return; finish(); event.data.error ? reject(new Error(event.data.error)) : resolve(event.data.result); };
      worker.onerror = event => { finish(); reject(new Error(event.message)); };
      worker.postMessage({ id, text, query, replace });
    });
  }
}

