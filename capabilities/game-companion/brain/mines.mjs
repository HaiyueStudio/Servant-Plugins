import sphere from './globe.json' with {type:'json'};
import { randomFor } from './program.mjs';

const flat = Array.from({length:81},(_,i)=>Array.from({length:81},(_,k)=>k).filter(k=>
  k!==i && Math.abs(k%9-i%9)<=1 && Math.abs(Math.floor(k/9)-Math.floor(i/9))<=1));
import {posterior} from './frontier.mjs';
const baseline='W1D0000';
const cache=new Map();
async function solver(code,load){
  if(!/^W1D[HSC]{0,4}\d{4}$/.test(code)) throw Error('Invalid solver');
  if(!cache.has(code)) cache.set(code,await load(code));
  return cache.get(code).exports;
}

// Encode only publicly observable constraints. A flag is a claim by the player.
export function decide({memory,choose},{cells,links,mines},exact=true){
  const n=cells.length;
  if(!n||n>256||links.length!==n) throw Error('Invalid graph');
  const buf=new Int32Array(memory.buffer);
  buf.fill(0);
  let rows=0, unknown=0, flags=0, forced=false;
  for(let i=0;i<n;i++){
    const v=cells[i];
    if(v===-1){unknown++;continue;}
    if(v===-2){flags++;buf[i]=1;continue;}
    buf[i]=2;
    const ids=links[i].filter(k=>cells[k]===-1);
    const need=v-links[i].filter(k=>cells[k]===-2).length;
    if(need<0||need>ids.length||ids.length>8) return;
    if(!ids.length) continue;
    if(!need||need===ids.length)forced=true;
    buf.set([need,ids.length,...ids],256+10*rows++);
    const risk=Math.floor(1000*need/ids.length);
    for(const id of ids){
      const j=4096+4*id;
      buf[j+2]=buf[j]?Math.min(buf[j+2],risk):risk;
      buf[j+3]=Math.max(buf[j+3],risk);
      buf[j]++;buf[j+1]+=risk;
    }
  }
  if(!unknown||flags>mines||mines-flags>unknown) return;
  if(unknown===n) return n===81?'o40':'o0';
  if(exact&&n===162&&!forced){
    const risks=posterior(cells,links,mines-flags);
    if(risks===null) return;
    if(risks){
      for(let i=0;i<n;i++) if(cells[i]===-1){
        if(risks[i]===0) return 'o'+i;
        // Prefer tiles with a chance of opening space. A first-click mine
        // can be relocated to the first unprotected tile by the public rules.
        const danger=links[i].reduce((s,k)=>s+(cells[k]===-2?1:risks[k]),0);
        const cost=risks[i]+(i===1&&cells[0]>=0?0.12:0)-0.025*Math.exp(-danger);
        // Keep the probability in permille so synthesized degree weights
        // can break near-ties. Expose optimistic/pessimistic estimates of
        // the value of information to the generated risk aggregator.
        const risk=Math.round((cost+0.1)*1000);
        const j=4096+4*i, support=buf[j]||1;
        const spread=Math.round(45*Math.exp(-danger));
        buf.set([support,support*risk,risk-spread,risk+spread],j);
      }
    }
  }
  const out=choose(n,rows,Math.floor(1000*(mines-flags)/unknown));
  if(out>0&&cells[(out-1)%256]===-1) return (out>256?'f':'o')+((out-1)%256);
}

// Private board stays in the evaluator. Never pass it to a candidate.
export function episode(globe,seed,program,exact=true){
  const random=randomFor(seed), links=globe?sphere:flat, n=links.length, mines=globe?42:10;
  const cells=Array(n).fill(-1), start=globe?0:40;
  const ids=cells.map((_,i)=>i).filter(i=>globe||(i!==start&&!links[start].includes(i)));
  for(let i=ids.length-1;i>0;--i){
    const k=Math.floor(random()*(i+1));
    [ids[k],ids[i]]=[ids[i],ids[k]];
  }
  const bombs=new Set(ids.slice(0,mines));
  if(bombs.has(start)){
    bombs.add(cells.findIndex((_,i)=>!bombs.has(i)&&!links[start].includes(i)));
    bombs.delete(start);
  }
  let safe=0, cause=3;
  for(let turn=0;turn<n && safe<n-mines;turn++){
    const action=typeof program==='function'?program({links,cells,mines}):decide(program,{links,cells,mines},exact);
    if(!action) break;
    const id=+action.slice(1);
    if(action[0]==='f'){
      if(!bombs.has(id)){cause=2;break}
      cells[id]=-2;
    }else if(bombs.has(id)){
      cause=safe<(n-mines)/3?0:1;break;
    }else{
      const q=[id];
      while(q.length){
        const i=q.pop();
        if(cells[i]!==-1) continue;
        cells[i]=links[i].filter(k=>bombs.has(k)).length;
        safe++;
        if(!cells[i]) q.push(...links[i]);
      }
    }
  }
  const won=Number(safe===n-mines);
  return {row:[safe+won*n,safe,won],cause,loss:won?0:n-mines-safe};
}
const sum=rows=>rows.reduce((s,r)=>s+r[0],0);

// Rewrite the search tree, including conditional branches, using the dominant
// failure of the preceding generation. Never read the validation set here.
function mutate(parent,cause,random){
  const roll=n=>Math.floor(random()*n);
  const ops=parent.slice(3,-4).split(''), args=parent.slice(-4).split('').map(Number);
  const branch=cause===2?'H':cause===3?'S':roll(2)?'HS':'SH';
  if(ops.length&&roll(3)===0) ops.splice(roll(ops.length),1);
  ops.splice(roll(ops.length+1),0,...(roll(4)?branch:'C'+branch));
  if(cause<2) args[1]=roll(10);
  else args[0]=Math.min(9,args[0]+2);
  args[roll(4)]=roll(10);
  return 'W1D'+ops.slice(0,4).join('').replace(/C+$/,'')+args.join('');
}
export async function mineWorker(data,load,progress=()=>{}){
  const {game,token,state,round,previous='',proposals=[],transfer}=data;
  if(!round){
    const program=data.code||baseline;
    const move=decide(await solver(program,load),state);
    return {token,program,moves:move?[move]:[]};
  }
  const globe=game==='globe-v1', seed=round*1009+(globe?19000013:10007);
  const random=randomFor(seed);
  const train=async code=>{
    const p=await solver(code,load), failures=[0,0,0,0];
    let score=0;
    for(let i=0;i<(globe?32:12);i++){
      const e=episode(globe,seed+i,p);
      score+=e.row[0]+(globe?4000*e.row[2]:0); failures[e.cause]+=e.loss;
    }
    const amount=Math.max(...failures);
    return {code,score,cause:failures.indexOf(amount),amount};
  };
  const original=previous||baseline;
  const initial=await train(original), history=[], seen=new Set([original]);
  const donor=transfer&&transfer!==original&&!proposals.length?transfer:undefined;
  let champion;
  for(let step=1;step<=3;step++){
    const batch=step===1?(proposals.length?[...proposals]:donor?[donor]:[]):[];
    batch.forEach(c=>seen.add(c));
    const parent=champion||initial;
    for(let tries=0;!(step===1&&proposals.length)&&batch.length<4;tries++){
      if(tries>500) throw Error('Search grammar exhausted');
      const code=mutate(step===1&&donor&&batch.length<3?donor:parent.code,parent.cause,random);
      if(!seen.has(code)){batch.push(code);seen.add(code)}
    }
    let best;
    for(const code of batch){
      const r=await train(code);
      if(!best||r.score>best.score) best=r;
    }
    history.push(best);
    if(!champion||best.score>champion.score) champion=best;
    progress({step,score:best.score});
  }
  const validate=async code=>{
    const p=await solver(code,load);
    return Array.from({length:6},(_,i)=>episode(globe,seed+101+i,p).row);
  };
  const {code,score}=champion;
  const old=await validate(original), next=await validate(code), repeat=await validate(code);
  // Compact paired holdout. Freeze the winner before any of these games.
  // Keep every win bit for replay checks, not just the final totals.
  const audit=async code=>{
    const p=await solver(code,load), words=Array(8).fill(0);
    for(let i=0;i<256;i++){
      const win=episode(true,seed+300+i,p).row[2];
      words[i>>5]=(words[i>>5]|(win<<(i&31)))>>>0;
    }
    return words;
  };
  const cohort=globe?[await audit(original),await audit(code),await audit(code)]:undefined;
  return {game,round,previous,code,score,initial:initial.score,candidates:(proposals.length||4)+8,
    before:sum(old),after:sum(next),replay:sum(repeat),
    evolution:{history,cohort,seeds:proposals,old,new:next,repeat,...(donor?{transfer:donor}:{})}};
}
