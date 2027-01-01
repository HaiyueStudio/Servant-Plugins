// Independent empty-store restarts. Diagnostic only, never used by selection.
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const dir=process.argv[2]??'evidence/evolution/restarts';
const jobs=20,count=16,start=1100;
const file=(i,key)=>join(dir,key+'-'+(i+1)+'.jsonl');
const first=i=>start+53*i;
const keys=['grouped','extra'];
if(!process.argv.includes('--report')){
  mkdirSync(dir);
  for(let i=0;i<jobs;i++){
    for(const name of i%2?[...keys].reverse():keys){
      const v=spawnSync(process.execPath,['tools/path-benchmark.mjs',String(count),'18',file(i,name),String(first(i)),name==='extra'?'--confirm':'--challenger'],{windowsHide:true,timeout:650000});
      if(v.status!==0)throw Error(v.error?.message??v.stderr?.toString());
    }
    console.log('paired',i+1,'/',jobs,new Date());
  }
}
const score=o=>Object.values(o).reduce((s,[w,d,,points])=>s+200*w+100*d+points,0);
function summarize(rows){
  let first=0,passes=0,worse=0,total=0,base=0,previous='';
  for(const [pos,r] of rows.entries()){
    assert.equal(r.trial.previous,previous);
    if(r.pass){passes++;if(!first)first=pos+1;previous=r.trial.code;}
    assert.equal(previous,r.active);
    const a=score(r.detail[r.active||'builtin']),b=score(r.detail[r.trial.previous||'builtin']);
    if(r.pass&&a<b)worse++;
    total+=a;base+=score(r.detail.builtin);
  }
  return {first,passes,worse,points:total/(96*rows.length),lift:(total-base)/(96*rows.length),active:previous};
}
const data=[];
for(let i=0;i<jobs;i++){
  const [a,b]=keys.map(k=>readFileSync(file(i,k),'utf8').trim().split('\n').map(v=>JSON.parse(v)));
  assert.equal(a.length,count);assert.equal(b.length,count);
  a.forEach((r,j)=>{
    assert.equal(r.trial.round,first(i)+j);assert.equal(r.trial.round,b[j].trial.round);
    assert.deepEqual(r.detail.builtin,b[j].detail.builtin);
  });
  data.push({start:first(i),grouped:summarize(a),extra:summarize(b)});
}
function summary(k){
  const cols=data.map(v=>v[k]);
  const accepted=cols.filter(v=>v.first).map(v=>v.first).sort((a,b)=>a-b);
  const sum=field=>cols.reduce((s,c)=>s+c[field],0);
  const avg=f=>Number((sum(f)/jobs).toFixed(4));
  return {success:accepted.length,within3:accepted.filter(n=>n<=3).length,within5:accepted.filter(n=>n<=5).length,
    within10:accepted.filter(n=>n<=10).length,passes:sum('passes'),worse:sum('worse'),points:avg('points'),lift:avg('lift')};
}
const grouped=summary('grouped'),extra=summary('extra');
const lines=['# 阡陌交通 · 20 次冷启动对照','',
  '每次从空策略开始，两种方法使用相同轮号。起始轮号为 1100 + 53 × i，i 从 0 到 19。每次训练 16 轮，额外评测每轮 96 局，使用固定对手。每种方法共 30720 局额外评测。此诊断不进入上线门槛，也不会自动替用户重试。','',
  '| 验收 | 第 3 轮内首次采纳 | 第 5 轮内 | 第 10 轮内 | 第 16 轮内 | 总采纳 | 额外局退步 | 局均分 | 较内置提升 |',
  '|---|---:|---:|---:|---:|---:|---:|---:|---:|'];
for(const [name,x] of [['初版分组',grouped],['追加确认',extra]])lines.push('| '+[name,x.within3,x.within5,x.within10,x.success,x.passes,x.worse,x.points,x.lift].join(' | ')+' |');
writeFileSync(join(dir,'report.json'),JSON.stringify({grouped,extra,data},null,2));
writeFileSync(join(dir,'report.md'),lines.join('\n')+'\n');
console.log(grouped,extra);
