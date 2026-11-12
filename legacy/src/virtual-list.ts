/** Fixed-height scratch rows: every document remains reachable without a huge DOM. */
export class VirtualList<T>{
  private items:T[]=[];private space=document.createElement('div');private pending=false;private empty='';
  constructor(private host:HTMLElement,private rowHeight:number,private row:(value:T)=>HTMLElement){
    this.space.style.position='relative';host.replaceChildren(this.space);host.setAttribute('role','list');
    host.addEventListener('scroll',()=>{if(!this.pending){this.pending=true;requestAnimationFrame(()=>{this.pending=false;this.draw();});}});
    new ResizeObserver(()=>this.draw()).observe(host);
  }
  setItems(items:T[],empty:string,reset=false){this.items=items;this.empty=empty;this.space.style.height=items.length?`${items.length*this.rowHeight}px`:'auto';if(reset)this.host.scrollTop=0;this.draw();}
  private draw(){
    if(!this.items.length){const p=document.createElement('p');p.className='empty';p.textContent=this.empty;this.space.replaceChildren(p);return;}
    const from=Math.max(0,Math.min(this.items.length-1,Math.floor(this.host.scrollTop/this.rowHeight)-3));
    const to=Math.min(this.items.length,Math.ceil((this.host.scrollTop+this.host.clientHeight)/this.rowHeight)+3);
    const fragment=document.createDocumentFragment();
    for(let i=from;i<to;i++){const row=this.row(this.items[i]);row.style.cssText=`position:absolute;left:0;right:0;top:${i*this.rowHeight}px;height:${this.rowHeight}px;margin:0`;row.setAttribute('role','listitem');row.setAttribute('aria-posinset',String(i+1));row.setAttribute('aria-setsize',String(this.items.length));fragment.append(row);}
    this.space.replaceChildren(fragment);
  }
}
