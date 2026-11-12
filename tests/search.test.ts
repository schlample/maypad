import { describe, it, expect } from 'vitest';
import { searchText, type Query } from '../src/search';
const q = (text: string, options: Partial<Query> = {}): Query => ({ text, replacement: 'X', mode: 'literal', caseSensitive: false, wholeWord: false, ...options });
describe('search and replacement contract', () => {
  it('treats metacharacters literally and applies case selection', () => {
    expect(searchText('a.b A.B acb', q('a.b'), true).output).toBe('X X acb');
    expect(searchText('a.b A.B', q('a.b', { caseSensitive: true })).total).toBe(1);
  });
  it('supports multiline escaped searches without changing surrounding text', () => {
    const result = searchText('start\na\tb\nend', q('a\\tb\\n', { mode: 'escaped', replacement: 'c\\n' }), true);
    expect(result.output).toBe('start\nc\nend');
  });
  it('keeps literal replacement dollars and slashes literal', () => { expect(searchText('a', q('a', { replacement: '$1\\n' }), true).output).toBe('$1\\n'); });
  it('supports regular-expression captures and replacement tokens', () => {
    expect(searchText('name=42; name=7', q('(name)=(\\d+)', { mode: 'regex', replacement: '$2:$1:$$:$&' }), true).output).toBe('42:name:$:name=42; 7:name:$:name=7');
  });
  it('limits replacements to the selected range', () => {
    const r = searchText('aa aa aa', q('aa', { from: 3, to: 5 }), true); expect(r.output).toBe('aa X aa'); expect(r.matches[0].from).toBe(3);
  });
  it('uses Unicode word boundaries, including supplementary-plane letters', () => {
    expect(searchText('cat scatter cat_ cat. 猫猫 猫 😀cat 𐐀cat', q('cat', { wholeWord: true })).total).toBe(3);
    expect(searchText('猫猫 猫', q('猫', { wholeWord: true })).total).toBe(1);
  });
  it('handles zero-length Unicode regexes without loops or splitting surrogate pairs', () => {
    const r = searchText('😀a', q('(?=.)', { mode: 'regex', replacement: '|' }), true); expect(r.output).toBe('|😀|a'); expect(r.total).toBe(2);
  });
  it('replaces all matches even when rendered results are capped', () => {
    const text = 'a'.repeat(10050), r = searchText(text, q('a'), true); expect(r.matches).toHaveLength(1000); expect(r.total).toBe(10050); expect(r.output).toBe('X'.repeat(10050));
  });
  it('navigates and selects replacements beyond the first result page',()=>{
    const text='a '.repeat(2505),r=searchText(text,q('a',{navigation:{cursor:4000,direction:1}}));expect(r.matches).toHaveLength(1000);expect(r.total).toBe(2505);expect(r.navigation?.from).toBe(4000);expect(r.navigationIndex).toBe(2000);
    const selected=searchText(text,q('a',{navigation:{cursor:4001,direction:1,selection:{from:4000,to:4001}}}));expect(selected.navigation?.from).toBe(4000);
    const previous=searchText(text,q('a',{navigation:{cursor:text.length,direction:-1}}));expect(previous.navigation?.from).toBe(5008);expect(previous.navigationIndex).toBe(2504);
  });
  it('paginates presentation without truncating the match count or replacement output',()=>{
    const r=searchText('a '.repeat(2505),q('a',{resultOffset:2000}),true);expect(r.matches).toHaveLength(505);expect(r.matches[0].from).toBe(4000);expect(r.total).toBe(2505);expect(r.output).toBe('X '.repeat(2505));
  });
  it('preserves full regex context and Unicode zero-length navigation',()=>{
    const r=searchText('prefix-12 '.repeat(2505),q('(?<=prefix-)(\\d+)',{mode:'regex',replacement:'$1!',navigation:{cursor:20009,direction:1,selection:{from:20007,to:20009}}}));expect(r.navigation?.replacement).toBe('12!');expect(r.navigationIndex).toBe(2000);
    const zero=searchText('😀a',q('(?=.)',{mode:'regex',navigation:{cursor:2,direction:1}}));expect(zero.navigation?.from).toBe(2);expect(searchText('😀a',q('(?=.)',{mode:'regex',navigation:{cursor:-1,direction:-1}})).navigation?.from).toBe(2);
  });
  it('returns accurate line numbers and Unicode offsets', () => {
    const r = searchText('😀\n中文\n中文', q('中文')); expect(r.matches.map(m => [m.from, m.line])).toEqual([[3, 2], [6, 3]]);
  });
  it('rejects invalid expressions before constructing a replacement', () => { expect(() => searchText('abc', q('[', { mode: 'regex' }), true)).toThrow(); });
  it('does not apply empty searches', () => { expect(searchText('abc', q(''), true).output).toBe('abc'); });
  it('bounds expansion before allocating a huge result and keeps long-line snippets small',()=>{
    expect(()=>searchText('a'.repeat(80),q('a',{replacement:'x'.repeat(1024*1024)}),true)).toThrow('替换结果过大');
    const r=searchText('a'.repeat(200000),q('a',{resultOffset:199000}));expect(r.total).toBe(200000);expect(r.matches).toHaveLength(1000);expect(r.matches.every(m=>m.snippet.length<=161)).toBe(true);
    expect(searchText('aaa',q('a',{mode:'regex',replacement:"$'"})).matches.every(m=>m.replacement==='')).toBe(true);
  });
});
