export type SearchMode = 'literal' | 'escaped' | 'regex';
export interface Query { text: string; replacement: string; mode: SearchMode; caseSensitive: boolean; wholeWord: boolean; from?: number; to?: number; resultOffset?:number; navigation?:{cursor:number;direction:1|-1;selection?:{from:number;to:number}} }
export interface Match { from: number; to: number; replacement: string; line: number; snippet: string }
export interface SearchResult { matches: Match[]; total: number; output: string | null; navigation?:Match|null;navigationIndex?:number }
export function unescapeText(value: string): string { return value.replace(/\\(n|r|t|\\)/g, (_, c: string) => ({ n: '\n', r: '\r', t: '\t', '\\': '\\' })[c]!); }
function boundary(text: string, index: number, before: boolean): boolean {
  const part = before ? Array.from(text.slice(Math.max(0, index - 2), index)).pop() : Array.from(text.slice(index, index + 2))[0];
  return !part || !/[\p{L}\p{N}_]/u.test(part);
}
function expandReplacement(template: string, m: RegExpExecArray, input: string): string {
  return template.replace(/\$(\$|&|`|'|\d{1,2})/g, (token, key: string) => {
    if (key === '$') return '$'; if (key === '&') return m[0]; if (key === '`') return input.slice(0, m.index); if (key === "'") return input.slice(m.index + m[0].length);
    const n = Number(key); if (n > 0 && n < m.length) return m[n] ?? ''; if (key.length === 2 && Number(key[0]) > 0 && Number(key[0]) < m.length) return (m[Number(key[0])] ?? '') + key[1]; return token;
  });
}
export function searchText(text: string, query: Query, replace = false): SearchResult {
  if (!query.text) return { matches: [], total: 0, output: replace ? text : null };
  const source = query.mode === 'escaped' ? unescapeText(query.text) : query.text;
  const pattern = query.mode === 'regex' ? source : source.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const regex = new RegExp(pattern, query.caseSensitive ? 'gu' : 'giu');
  const start = query.from ?? 0, end = query.to ?? text.length;
  const matches: Match[] = []; let total = 0, cursor = start, line = 1,nextBreak=text.indexOf('\n');
  while(nextBreak>=0&&nextBreak<start){line++;nextBreak=text.indexOf('\n',nextBreak+1);}
  const pieces: string[] = [];let chunk:string[]=[],chunkLength=0,outputLength=0,outputStarted=false;
  const maxOutput=50*1024*1024;
  const flushChunk=()=>{if(chunk.length){pieces.push(chunk.join(''));chunk=[];chunkLength=0;}};
  const append=(value:string)=>{if(!value)return;outputLength+=value.length;if(outputLength>maxOutput)throw new Error('替换结果过大，请缩小范围或分批处理；原文未修改');if(value.length>=65536){flushChunk();pieces.push(value);}else{chunk.push(value);chunkLength+=value.length;if(chunkLength>=65536||chunk.length>=4096)flushChunk();}};
  const input = text.slice(start, end); let m: RegExpExecArray | null;
  const replacementFor=(match:RegExpExecArray)=>query.mode==='regex'?expandReplacement(query.replacement,match,input):query.mode==='escaped'?unescapeText(query.replacement):query.replacement;
  const offset=Math.max(0,Math.floor(query.resultOffset??0));
  type Indexed={match:Match;index:number;raw:RegExpExecArray};let first:Indexed|null=null,last:Indexed|null=null,next:Indexed|null=null,prior:Indexed|null=null,selected:Indexed|null=null;
  const snippet=(from:number,_to:number)=>{let a=Math.max(0,from-80),b=Math.min(text.length,from+160);if(a>0&&text.charCodeAt(a)>=0xdc00&&text.charCodeAt(a)<=0xdfff)a--;if(b<text.length&&text.charCodeAt(b-1)>=0xd800&&text.charCodeAt(b-1)<=0xdbff)b++;const window=text.slice(a,b),at=from-a,before=at>0?window.lastIndexOf('\n',at-1):-1,after=window.indexOf('\n',at);return (a>0&&before<0?'…':'')+Array.from(window.slice(before+1,after<0?window.length:after)).slice(0,160).join('');};
  while ((m = regex.exec(input)) !== null) {
    const from = start + m.index, to = from + m[0].length;
    if (!query.wholeWord || (boundary(text, from, true) && boundary(text, to, false))) {
      while(nextBreak>=0&&nextBreak<from){line++;nextBreak=text.indexOf('\n',nextBreak+1);}
      const replacement = replace?replacementFor(m):'';
      let item:Match|undefined;if(total>=offset&&matches.length<1000){item={from,to,replacement,line,snippet:snippet(from,to)};matches.push(item);}
      if(query.navigation){const candidate={match:item??{from,to,replacement,line,snippet:''},index:total,raw:m};first??=candidate;last=candidate;
        if(!next&&from>=query.navigation.cursor)next=candidate;if(to<=query.navigation.cursor)prior=candidate;
        const range=query.navigation.selection;if(range&&from===range.from&&to===range.to)selected=candidate;
      }
      total++; if (replace) {if(!outputStarted){append(text.slice(0,start));outputStarted=true;}append(text.slice(cursor,from));append(replacement);cursor=to;}
    }
    if (m[0].length === 0) { const cp = input.codePointAt(regex.lastIndex); regex.lastIndex += cp !== undefined && cp > 0xffff ? 2 : 1; }
  }
  const destination=selected??(query.navigation?.direction===-1?prior??last:next??first);
  if(destination&&!destination.match.snippet)destination.match.snippet=snippet(destination.match.from,destination.match.to);
  if(destination&&query.navigation?.selection){destination.match.replacement=replacementFor(destination.raw);if(text.length-(destination.match.to-destination.match.from)+destination.match.replacement.length>maxOutput)throw new Error('替换结果过大，请缩小范围或分批处理；原文未修改');}
  if(replace&&total){append(text.slice(cursor));flushChunk();}
  return { matches, total, output: replace ? total?pieces.join(''):text : null,...(query.navigation?{navigation:destination?.match??null,navigationIndex:destination?.index??-1}:{}) };
}

