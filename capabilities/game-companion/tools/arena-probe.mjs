import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import * as r from '../../../../Games/games/ak47-range/rules/rules.ts';
import '../../../games/ak47-range/src/arena-lab.js';
import assert from 'node:assert/strict';
const a=JSON.parse(readFileSync(new URL('../assets/arena/expected.json',import.meta.url)));
let api;
runInNewContext(a.js,{installArena:v=>{api=v}},{timeout:1000,codeGeneration:{strings:false,wasm:false}});

import {collect,entries,ts} from './analyze-games.mjs';
import {inspect} from './discover-control.mjs';
import {inject} from './control-hooks.mjs';
const input=collect(entries.find(x=>x.id==='ak47-range'));
const d=inspect(input);
assert.equal(d.family,'dual');
assert.deepEqual(ArenaCompiler.compile(ts,input),a);
const rename={...input,files:Object.fromEntries(Object.entries(input.files).map(([k,t])=>[k,t.replaceAll('RangeRules','Encounter').replaceAll('RangeGame','Client').replaceAll('this.rules','this.state').replaceAll('readonly rules =','readonly state =').replaceAll('gamepadFrame','readStick').replaceAll('setFiring','applyAction')]))};
const alt=ArenaCompiler.compile(ts,rename);
assert.equal(alt.graph.pad,'readStick');
assert.equal(alt.graph.trigger,'applyAction');
assert.equal(alt.graph.state,'state');
assert.throws(()=>inspect({...input,files:{...input.files,duplicate:input.files[d.graph.rules]}}));
assert.throws(()=>inject(input.files[d.graph.file].replaceAll('gamepadFrame()','null'),d.graph.file,d));
assert.ok(inject(input.files[d.graph.file],d.graph.file,d).includes('globalThis.petPad'));
assert.throws(()=>ArenaLab.decode([12,-13,0]));
const codes=new Set();
for(let k=0;k<625;k++)codes.add(JSON.stringify(ArenaLab.decode([9,Math.floor(k/25)-12,k%25-12]).ast));
assert.equal(codes.size,625);
console.log('PASS rediscovery after rename, ambiguity, missing input, 625 expression trees');
const learn=(old,signal)=>ArenaLab.learn(api,r,old,signal).calibration;
const initial=learn([0,0,0],[0,7,1]);
assert.ok(initial.score.passed);
const base=initial.score.program.weights;
const cold=learn(base,[0,0,1]);
assert.ok(cold.score.passed&&!cold.warm);
for(const style of [1,2,3]){
  const next=learn(base,[1,7,style]);
  const w=next.score.program.weights;
  console.log(JSON.stringify({style,w,ast:next.ast,score:next.score,reason:next.reason,losses:next.losses,cold:next.cold,warm:next.warm}));
  assert.ok(next.score.passed&&next.guard.length===4&&next.wins>=4);
  if(style!==1)continue;
  const fresh=Array.from({length:48},(_,i)=>[base,w,next.warm.weights].map(u=>ArenaLab.episode(api,r,u,30003+i*163)));
  const totals=[0,1,2].map(k=>['reward','health','kills','hits','shots'].map(key=>fresh.reduce((t,v)=>t+v[k][key],0)));
  const lower=(k,col)=>fresh.filter(pair=>pair[k][col]<pair[k-1][col]).length;
  console.log('audit',JSON.stringify({totals,lowerReward:lower(1,'reward'),lowerHealth:lower(1,'health'),warmLower:lower(2,'reward')}));
  if(process.argv.includes('--details'))console.log('episodes',JSON.stringify(fresh));
  for(const epoch of [0,1,2]){
    const c=learn(w,[2*epoch,7,1]);
    console.log('followup',epoch,c.score.passed,c.score.regressions,c.guard.length);
    assert.equal(c.guard.length,4+14*epoch);
    if(epoch===0)assert.equal(c.score.passed,false);
  }
  if(process.argv.includes('--receipt')){
    const receipt=JSON.parse(readFileSync(new URL(process.argv.includes('--h14')?'../evidence/h14-arena.json':'../evidence/h13-arena.json',import.meta.url)));
    for(const t of [receipt.initial,receipt.upgrade]){
      const {context,calibration}=t.development;
      assert.deepEqual(learn(context.incumbent.weights,context.signal.weights),calibration);
      assert.deepEqual(t.score,calibration.score);
    }
    assert.equal(receipt.initial.digest,receipt.upgrade.prior);
    assert.match(receipt.upgrade.revision,/^auto-/);
    assert.match(receipt.other,/策略 \[1, 0, 0\]/);
    assert.equal(receipt.games.length,3);
    for(const x of receipt.games)assert.match(x,/玩家 [1-9].*命中 [1-9].*生命 [1-9]/);
    console.log('PASS WebGPU receipts, role isolation, linked upgrade');
  }
}
