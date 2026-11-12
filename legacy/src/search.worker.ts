import { searchText, type Query } from './search';
self.onmessage = (event: MessageEvent<{ id: number; text: string; query: Query; replace: boolean }>) => {
  const { id, text, query, replace } = event.data;
  try { self.postMessage({ id, result: searchText(text, query, replace) }); } catch (error) { self.postMessage({ id, error: String(error) }); }
};
