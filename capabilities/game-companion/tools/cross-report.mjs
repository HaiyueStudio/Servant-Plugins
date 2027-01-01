import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {join} from 'node:path';
const dir=process.argv[2]??'evidence/evolution',final=process.argv.includes('--final');
const load=name=>readFileSync(join(dir,name+'.jsonl'),'utf8').split('\n').slice(0,-1).map(s=>JSON.parse(s));
const cross=load('cross'),old=load('v0141-9h'),next=load('v0150-9h');
if(final)assert.equal(cross.length,541);
const data={};
const styles=['收益兼顾空间','优先空间','空间与收益折中'];
for(const [i,v] of cross.entries()){
  assert.equal(v.round,i+1);assert.deepEqual(v.codes,[old[i].active,next[i].active]);
  for(const [index,key] of ['builtin',...v.codes].entries()){
    const detail=v.results[key||'builtin'];
    assert.equal(Object.keys(detail).length,6);
    for(const [group,result] of Object.entries(detail)){
      const [w,d,l]=result;
      assert.equal(w+d+l,16);
      for(const id of [group,'all']){
        const a=(data[id]??=Array.from({length:3},()=>[0,0,0]))[index];
        a[0]+=w;a[1]+=d;a[2]+=l;
      }
    }
  }
}
const lines=['# 非训练对手的独立对局','',
  '使用两条连续训练轨迹第 1 至 '+cross.length+' 轮的已采纳策略。每轮另取 4 个种子，覆盖 3 个新对手、2 个模式、2 张地图、2 种风格。对手分别固定使用特征动作 1、2、3，先手权限与玩家一致。策略选择时没有使用这些结果。','',
  '表中为胜率加半个平局率。固定策略无法代表真实用户的水平，数值只用于排查向单一对手过拟合。','',
  '| 对手 | 模式 | 每组局数 | 内置 | 旧迭代 | 新迭代 |',
  '|---|---|---:|---:|---:|---:|'];
const pct=([w,d,l])=>((w+.5*d)/(w+d+l)*100).toFixed(2)+'%';
for(const [key,rows] of Object.entries(data)){
  const [k,mode]=key.split('/');
  lines.push('| '+[styles[+k-1]??'汇总',mode==='shared'?'共盘':mode==='race'?'双盘':'全部',rows[0].reduce((x,y)=>x+y),...rows.map(pct)].join(' | ')+' |');
}
if(final){
  writeFileSync(join(dir,'cross.md'),lines.join('\n')+'\n');
  writeFileSync(join(dir,'cross.json'),JSON.stringify({rounds:cross.length,data},null,2));
}
console.log(lines.slice(-7).join('\n'));
