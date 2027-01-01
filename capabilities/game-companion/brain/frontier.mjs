// Exact counting on connected public clue components. Work is bounded per
// decision. Never normalize a partial enumeration after the budget runs out.
const binomial = (n,k) => {
  if(k<0||k>n) return 0;
  let r=1;
  for(let i=1;i<=Math.min(k,n-k);i++) r=r*(n-i+1)/i;
  return r;
};
function convolve(a,b){
  const out=Array(a.length+b.length-1).fill(0);
  for(let i=0;i<a.length;i++) if(a[i])
    for(let j=0;j<b.length;j++) out[i+j]+=a[i]*b[j];
  return out;
}

export function posterior(cells,links,left,budget=75000){
  const groups=[],adj=cells.map(()=>[]), off=[];
  for(let i=0;i<cells.length;i++){
    if(cells[i]<0) continue;
    const ids=links[i].filter(k=>cells[k]===-1);
    const need=cells[i]-links[i].filter(k=>cells[k]===-2).length;
    if(need<0||need>ids.length) return null;
    if(!ids.length) continue;
    const row={ids,need,count:ids.length};
    for(const k of ids) adj[k].push(row);
  }
  const seen=new Set(), values=new Int8Array(cells.length).fill(-1);
  for(let start=0;start<cells.length;start++){
    if(cells[start]!==-1||seen.has(start)) continue;
    if(!adj[start].length){off.push(start);continue}
    const queue=[start], rows=new Set();
    seen.add(start);
    for(const id of queue) for(const row of adj[id]) if(!rows.has(row)){
      rows.add(row);
      for(const k of row.ids) if(!seen.has(k)){seen.add(k);queue.push(k)}
    }
    const total=Array(queue.length+1).fill(0), hits=queue.map(()=>total.slice());
    function visit(depth,mines){
      if(--budget<0||mines>left) return;
      if(depth===queue.length){
        total[mines]++;
        for(let i=0;i<queue.length;i++) hits[i][mines]+=values[queue[i]];
        return;
      }
      let chosen,priority=Infinity;
      for(const row of rows){
        if(!row.count) continue;
        const cost=(!row.need||row.need===row.count)?0:row.count;
        if(cost<priority){chosen=row;priority=cost;if(!cost) break}
      }
      let id=-1;
      for(const k of chosen.ids) if(values[k]<0&&(id<0||adj[k].length>adj[id].length)) id=k;
      for(let v=0;v<=1;v++){
        let valid=true;
        for(const r of adj[id]){
          r.need-=v;r.count--;
          if(r.need<0||r.need>r.count) valid=false;
        }
        values[id]=v;
        if(valid) visit(depth+1,mines+v);
        values[id]=-1;
        for(const r of adj[id]){r.need+=v;r.count++}
        if(budget<0) break;
      }
    }
    visit(0,0);
    if(budget<0) return undefined;
    groups.push({queue,total,hits});
  }
  // Every assignment gets exactly as many completions as can be placed on
  // the remaining components and off-frontier unknown cells.
  const prefix=[[1]], suffix=[[1]];
  for(const g of groups)prefix.push(convolve(prefix.at(-1),g.total));
  for(const g of groups.slice().reverse())suffix.push(convolve(suffix.at(-1),g.total));
  const all=prefix.at(-1), p=new Float64Array(cells.length);
  const mass=all.reduce((s,n,k)=>s+n*binomial(off.length,left-k),0);
  if(!mass) return null;
  if(off.length){
    const risk=all.reduce((s,n,k)=>s+n*binomial(off.length-1,left-k-1),0)/mass;
    for(const id of off) p[id]=risk;
  }
  for(let j=0;j<groups.length;j++){
    const {queue,hits,total}=groups[j];
    const others=convolve(prefix[j],suffix[groups.length-1-j]);
    const weights=total.map((_,n)=>others.reduce((sum,w,k)=>sum+w*binomial(off.length,left-n-k),0));
    for(let i=0;i<queue.length;i++)p[queue[i]]=hits[i].reduce((sum,w,k)=>sum+w*weights[k],0)/mass;
  }
  return p;
}

