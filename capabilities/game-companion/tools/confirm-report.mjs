// Preregistered out-of-sample comparison, see evidence/evolution/protocol-2.md.
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const dir=process.argv[2]??'evidence/evolution',final=process.argv.includes('--final');
const read=name=>readFileSync(join(dir,name+'.jsonl'),'utf8').split('\n').slice(0,-1).map(s=>JSON.parse(s));
const old=read('v0141-9h'),grouped=read('v0150-9h'),confirmed=read('confirmed-9h'),x=read('cross'),y=read('cross-confirmed');
const n=Math.min(...[old,grouped,confirmed,x,y].map(v=>v.length));
if(final)assert.equal(n,541);
const sum=v=>v.reduce((a,b)=>a+b,0);
const f=v=>Math.round(v*10000)/10000;
const value=([u,p])=>100*u+p;
const lift=r=>r.candidate.every((v,i)=>v[0]>=r.baseline[i][0]&&value(v)>=value(r.baseline[i]))&&
  sum(r.candidate.map(value))*100>=sum(r.baseline.map(value))*102;
let prior='';
for(let i=0;i<n;i++){
  const a=old[i],b=grouped[i],c=confirmed[i],{trial:t}=c;
  assert.equal(t.previous,prior);
  assert.equal(t.round,i+1);assert.equal(x[i].round,t.round);assert.equal(y[i].round,t.round);
  assert.deepEqual(x[i].codes,[a.active,b.active]);assert.deepEqual(y[i].codes,[b.active,c.active]);
  assert.deepEqual(x[i].results[b.active||'builtin'],y[i].results[b.active||'builtin']);
  assert.deepEqual(a.detail.builtin,c.detail.builtin);assert.deepEqual(b.detail['0132221'],c.detail['0132221']);
  assert.deepEqual(t.breakdown.candidate,t.breakdown.replay);
  const required=t.score>=t.initial&&lift(t.breakdown);
  assert.equal(!!t.confirmation,required);
  if(required)assert.deepEqual(t.confirmation.candidate,t.confirmation.replay);
  assert.equal(c.pass,required&&lift(t.confirmation));
  if(c.pass)prior=t.code;
  assert.equal(c.active,prior);
}
function score(table,mode=''){
  const rows=Object.entries(table).filter(([name])=>name.endsWith(mode)).map(([,v])=>v);
  const [w,d,l,p]=[0,1,2,3].map(k=>sum(rows.map(v=>v[k]??0)));
  return {w,d,l,points:w*200+d*100+p};
}
function summarize(v,vs,start){
  const rows=v.slice(start,n);
  const installed=rows.filter(r=>r.pass);
  function change(r,mode=''){
    const curr=score(r.detail[r.active||'builtin'],mode);
    const prev=score(r.detail[r.trial.previous||'builtin'],mode);
    return curr.points-prev.points;
  }
  function recap(mode,challenge){
    const results=rows.map((r,i)=>score((challenge?vs[i+start].results:r.detail)[r.active||'builtin'],mode));
    const [w,d,l]=['w','d','l'].map(k=>sum(results.map(m=>m[k]))),games=w+d+l;
    assert.equal(games,(n-start)*(mode?48:96));
    return {games,w,d,l,points:challenge?undefined:f(sum(results.map(v=>v.points))/games),wins:f(100*w/games),half:f(100*(w+d/2)/games)};
  }
  return {rounds:n-start,installs:installed.length,confirmations:rows.filter(r=>r.trial.confirmation).length,
    worse:installed.filter(r=>change(r)<0).length,modeWorse:installed.filter(r=>change(r,'race')<0||change(r,'shared')<0).length,
    overall:recap('',false),shared:recap('shared',false),race:recap('race',false),
    other:recap('',true),otherShared:recap('shared',true),otherRace:recap('race',true)};
}
const comparison=start=>({old:summarize(old,x,start),grouped:summarize(grouped,x,start),extra:summarize(confirmed,y,start)});
const full=comparison(0),unseen=n>120?comparison(120):undefined;
const passed=final&&unseen.extra.worse<unseen.grouped.worse&&unseen.extra.overall.points>=unseen.grouped.overall.points-1
  &&unseen.extra.other.half>=unseen.grouped.other.half-1;
console.log('paired rounds',n,'current',prior);
for(const [a,r] of Object.entries(unseen??full))console.log(a,r.installs,r.worse,r.overall.points,r.other.half);
if(final){
  const lines=['# 第二批确认局的效果','','先按 protocol-2.md 固定验收条件，再运行独立实验。前 120 轮不计入版本选择。所有轮次都检查前任策略、验收和回放的一致性。三种算法使用相同的额外种子，额外对局不进入选择器。',''];
  for(const [title,table] of [['选择用的第 121–541 轮',unseen],['完整轨迹第 1–541 轮',full]]){
    lines.push('## '+title,'','每条轨迹在固定对手和三个其他对手上各比较 '+table.old.overall.games+' 局。得分包括双盘路径分，胜加半平率按（胜 + 0.5 × 平）/ 总局数计算。','',
      '| 策略 | 采纳 | 总分倒退次数 | 任一模式倒退次数 | 固定对手局均分 | 胜率 | 共盘胜加半平 | 双盘胜加半平 | 三种其他对手胜加半平 |',
      '|---|---:|---:|---:|---:|---:|---:|---:|---:|');
    for(const [key,label] of [['old','0.14.1'],['grouped','初版分组验收'],['extra','追加独立确认']]){
      const v=table[key];
      lines.push('| '+[label,v.installs,v.worse,v.modeWorse,v.overall.points,v.overall.wins+'%',v.shared.half+'%',v.race.half+'%',v.other.half+'%'].join(' | ')+' |');
    }
    lines.push('');
  }
  lines.push('是否达到预设上线标准　**'+(passed?'达到':'未达到')+'**。','',
    '采纳减少也会减少倒退次数，不能由此推断每次升级都稳健。对手和动作集合仍有限，测试没有真人参与。两批都通过才能安装，首轮被拒绝是正常现象。');
  writeFileSync(join(dir,'confirmation.md'),lines.join('\n')+'\n');
  writeFileSync(join(dir,'confirmation.json'),JSON.stringify({passed,unseen,full},null,2));
  console.log('gate',passed);
}
