// Compare the same external board seed, geometry, style and opponent under both policies.
// Each round is the sampling unit. The pilot control binary and old first winner are never tuned here.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
const root=process.argv[2]??'evidence/evolution',final=process.argv.includes('--final');
const sum=arr=>arr.reduce((a,b)=>a+b,0);
const mean=arr=>sum(arr)/arr.length;
const round=n=>Math.round(n*10000)/10000;
const pct=(s,n)=>round(100*s/n);
function read(name){
  const data=readFileSync(join(root,name+'-9h.jsonl'),'utf8').trim().split('\n').map(v=>JSON.parse(v));
  let previous='';
  for(const [i,r] of data.entries()){
    assert.equal(r.trial.round,i+1);assert.equal(r.trial.previous,previous);
    assert.equal(r.trial.after,r.trial.replay);
    if(r.pass)previous=r.trial.code;
    assert.equal(r.active,previous);
    for(const code of ['builtin','0132221',r.trial.previous||'builtin',r.active||'builtin',r.trial.code]){
      const detail=r.detail[code];assert.equal(Object.keys(detail).length,8);
      for(const a of Object.values(detail))assert.equal(sum(a.slice(0,3)),12);
    }
  }
  if(final)assert.equal(data.length,541);
  return data;
}
function metric(r,mode,code=r.active){
  const v=Object.entries(r.detail[code||'builtin']).filter(([k])=>mode==='all'||k.endsWith('/'+mode)).map(([,v])=>v);
  const [wins,draws,losses,points]=[0,1,2,3].map(i=>sum(v.map(a=>a[i])));
  const value=200*wins+100*draws+points;
  return {wins,draws,losses,points,value,games:wins+draws+losses};
}
function summary(v){
  const t=Object.fromEntries(Object.keys(v[0]).map(k=>[k,sum(v.map(a=>a[k]))]));
  return {...t,winRate:pct(t.wins,t.games),matchRate:pct(t.wins+.5*t.draws,t.games),perGame:round(t.value/t.games)};
}
function paired(a,b,k){
  const delta=a.map((v,i)=>(v[k]-b[i][k])/v.games),n=delta.length;
  let seed=16181;
  const rng=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;};
  // Circular moving blocks preserve nearby decisions from the same installation.
  const block=Math.min(12,Math.ceil(Math.sqrt(n)));
  const values=Array.from({length:4000},()=>{
    let total=0;
    for(let start=0;start<n;start+=block){
      const offset=Math.floor(rng()*n);
      for(let j=start;j<Math.min(n,start+block);j++)total+=delta[(offset+j-start)%n];
    }
    return total/n;
  }).sort((a,b)=>a-b);
  return {mean:round(mean(delta)),low:round(values[100]),high:round(values[3899]),block};
}
const a=read('v0141'),b=read('v0150'),n=Math.min(a.length,b.length);
for(let i=0;i<n;i++)for(const key of ['builtin','0132221'])assert.deepEqual(a[i].detail[key],b[i].detail[key]);
const first=a.slice(0,n),second=b.slice(0,n);
function progress(v){
  const accepted=v.filter(r=>r.pass);
  const regressed=(r,mode)=>metric(r,mode).value<metric(r,mode,r.trial.previous).value;
  const regression=Object.fromEntries(['all','shared','race'].map(k=>[k,accepted.filter(r=>regressed(r,k)).length]));
  const latency=v.map(r=>r.ms).sort((a,b)=>a-b);
  return {start:v[0].at,finish:v.at(-1).at,first:v[0].trial,active:v.at(-1).active,promoted:accepted.length,
    externallyWorse:regression,anyModeWorse:accepted.filter(r=>regressed(r,'shared')||regressed(r,'race')).length,
    medianMs:latency[Math.floor(n/2)],p95Ms:latency[Math.floor(.95*n)],peakMB:round(Math.max(...v.map(r=>r.rss))/1048576)};
}
const result={rounds:n,old:progress(first),updated:progress(second),metrics:{}};
for(const mode of ['all','shared','race']){
  const before=first.map(r=>metric(r,mode)),after=second.map(r=>metric(r,mode)),control=first.map(r=>metric(r,mode,''));
  result.metrics[mode]={builtin:summary(control),old:summary(before),updated:summary(after),vsOld:paired(after,before,'value'),
    vsBuiltin:paired(after,control,'value'),winVsOld:paired(after,before,'wins')};
}
const {old,updated,metrics}=result;
const title=final?'九小时对照验收':'运行中快照';
const lines=['# 阡陌交通 · '+title,'',
  '比较两条连续迭代轨迹的前 '+n+' 轮。每轮另取 12 个种子，交叉两张棋盘、两种风格和两种模式。每条轨迹共 '+metrics.all.updated.games+' 局，局间存在相关性。每组首局另做确定性复测，未计入统计。逐组核对内置策略与固定策略 0132221。在本文中，旧迭代为 0.14.1，新迭代为 0.15.0，追加确认见 confirmation.md。','',
  '| 版本 | 模式 | 胜 / 平 / 负 | 胜率 | 胜＋半平 | 局均分 |','|---|---|---|---:|---:|---:|'];
for(const [mode,label] of [['all','全部'],['shared','共盘'],['race','双盘']]){
  const v=metrics[mode];
  for(const [version,name] of [['builtin','内置'],['old','旧迭代'],['updated','新迭代']]){
    const d=v[version];
    lines.push('| '+[name,label,d.wins+' / '+d.draws+' / '+d.losses,d.winRate+'%',d.matchRate+'%',d.perGame].join(' | ')+' |');
  }
}
lines.push('','每局胜得 200 分、平得 100 分、负得 0 分，双盘另加路径得分。胜率须结合平局和路径得分阅读。','',
  '| 模式 | 新减旧局均分 | 95% 重采样区间 | 相对内置局均分差 |','|---|---:|---:|---:|');
for(const [mode,name] of [['all','全部'],['shared','共盘'],['race','双盘']]){
  const {vsOld:d,vsBuiltin}=metrics[mode];
  lines.push('| '+name+' | '+d.mean+' | ['+d.low+', '+d.high+'] | '+vsBuiltin.mean+' |');
}
lines.push('','按轮配对、循环分块重采样 4,000 次，块长 '+metrics.all.vsOld.block+'。区间描述这两条轨迹的波动，只对固定规则和贪心对手有效。','',
  '| 算法 | 采纳 | 额外局总分倒退 | 任一模式倒退 | 中位 / P95 耗时 | 峰值内存 |','|---|---:|---:|---:|---|---|');
for(const [name,r] of [['旧迭代',old],['新迭代',updated]]){
  lines.push('| '+[name,r.promoted,r.externallyWorse.all,r.anyModeWorse,r.medianMs+' / '+r.p95Ms+' ms',r.peakMB+' MiB'].join(' | ')+' |');
}
lines.push('','倒退按每次采纳的新策略与其前任在当轮额外对局比较。用时含候选筛选、验收、复跑、多个对照与额外局，不含轮间等待。训练运行于 Node 规则环境，原生安装和撤销另有 Windows 实机验收。');
const output=join(root,final?'summary':'snapshot');
writeFileSync(output+'.json',JSON.stringify(result,null,2)+'\n');
writeFileSync(output+'.md',lines.join('\n')+'\n');
console.log(n,'rounds',metrics.all.old.perGame,'→',metrics.all.updated.perGame,metrics.all.vsOld);
