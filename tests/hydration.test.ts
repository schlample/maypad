import { expect, it } from 'vitest';
import { DocumentLoader } from '../src/hydration';
import { createDocument, type Document } from '../src/model';
it('preserves newer local metadata when an older body load finishes late', async () => {
  let finish!: (d: Document) => void;
  const loader = new DocumentLoader(() => new Promise(resolve => { finish = resolve; }));
  const d = { ...createDocument(), loaded: false }, stored = { ...d, text: '正文😀', savedText: 'before', loaded: true };
  const pending = loader.load(d); d.version++; d.pinned = true;
  finish(stored); await pending;
  expect(d.text).toBe('正文😀'); expect(d.pinned).toBe(true); expect(d.version).toBe(2); expect(d.loaded).toBe(true);
});
it('shares one in-flight load and allows retry after a failed read', async () => {
  let calls = 0; const d = { ...createDocument(), loaded: false };
  const loader = new DocumentLoader(async () => { calls++; if (calls === 1) throw new Error('locked'); return { ...d, text: 'recovered' }; });
  const a = loader.load(d), b = loader.load(d); expect(a).toBe(b); await expect(a).rejects.toThrow('locked'); expect(d.loaded).toBe(false);
  await loader.load(d); expect(d.text).toBe('recovered'); expect(calls).toBe(2);
});
