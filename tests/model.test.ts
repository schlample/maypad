import { it, expect } from 'vitest';
import { dirty, fileFormat, pathKey, title, createDocument, type Document } from '../src/model';
it('treats encoding and newline changes as unsaved file modifications', () => {
  const d = { path: 'C:\\test.txt', text: 'abc', savedText: 'abc', encoding: 'UTF-8', bom: false, lineEnding: 'CRLF' } as Document;
  d.savedFormat = fileFormat(d); expect(dirty(d)).toBe(false); d.lineEnding = 'LF'; expect(dirty(d)).toBe(true); d.lineEnding = 'CRLF'; d.bom = true; expect(dirty(d)).toBe(true);
});
it('normalizes Windows path spelling for duplicate document detection', () => { expect(pathKey('C:\\Notes\\A.txt')).toBe(pathKey('c:/notes/a.txt')); });
it('normalizes extended UNC paths without turning them into relative paths',()=>{expect(pathKey('\\\\?\\UNC\\server\\share\\note.txt')).toBe(pathKey('\\\\server\\share\\note.txt'));});
it('treats a retained buffer as unsaved when the disk file changed externally',()=>{const d=createDocument('same as last save');d.path='C:/notes.txt';d.savedText=d.text;expect(dirty(d)).toBe(false);d.externalChanged=true;expect(dirty(d)).toBe(true);d.externalChanged=false;expect(dirty(d)).toBe(false);});
it('never cuts an emoji surrogate pair at the automatic title boundary', () => {
  const d=createDocument('a'.repeat(29)+'😀 trailing');const name=title(d);
  expect(name).toBe('a'.repeat(29)+'😀');expect(Array.from(name)).toHaveLength(30);
  expect(new TextDecoder().decode(new TextEncoder().encode(name))).toBe(name);
});
it('finds the first nonblank title without copying the whole multiline body', () => {expect(title(createDocument(' \n\t\n  标题😀\n'+'body\n'.repeat(100000)))).toBe('标题😀');});
