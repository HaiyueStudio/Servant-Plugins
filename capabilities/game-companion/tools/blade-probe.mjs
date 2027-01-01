import {runInNewContext} from 'node:vm';
import {entries,collect,ts} from './analyze-games.mjs';
import './blade-compiler.js';
import '../../../games/fruit-ninja/src/blade-lab.js';
import * as rules from '../../../../Games/games/fruit-ninja/rules/model.ts';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {scan} from './discover-control.mjs';
const proposals=scan().filter(x=>x.status==='review');
assert.deepEqual(proposals.filter(p=>['sweep','road'].includes(p.family)).map(p=>p.id).sort(),['fruit-ninja','neon-circuit']);
const input=collect(entries.find(e=>e.id===proposals.find(p=>p.family==='sweep').id));
const a=BladeCompiler.compile(ts,input);
assert.deepEqual(a,JSON.parse(readFileSync(new URL('../assets/fruit/expected.json',import.meta.url))));
const rename={...input,files:Object.fromEntries(Object.entries(input.files).map(([k,v])=>[k,v.replaceAll('this.round','this.wave').replaceAll('this.cut','this.stroke').replaceAll('private cut','private stroke').replaceAll('FruitGame','FruitClient')]))};
const fresh=BladeCompiler.compile(ts,rename);
assert.equal(fresh.graph.cut,'stroke');
assert.equal(fresh.graph.state,'wave');
assert.throws(()=>BladeCompiler.compile(ts,{...input,files:{...input.files,extra:input.files[a.graph.file]}}));
let api;runInNewContext(a.js,{installBlade:x=>{api=x}},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
const first=BladeLab.learn(api,rules,a.graph,[0,0,0],[0,0,1]);
console.log(first.calibration.score);
for(const [p,w] of [[1,7],[2,3],[3,8]]){
 const c=BladeLab.learn(api,rules,a.graph,[1,0,0],[0,w,p]).calibration;
 assert.ok(c.score.passed&&c.wins>=8&&c.accepted);
 const trials=Array.from({length:60},(_,i)=>[first.calibration.score.program,c.cold[0],c.warm[0]].map(x=>
   BladeLab.episode(api,rules,a.graph,x.weights,4001+i*137)));
 const tally=trials[0].map((_,i)=>trials.reduce((a,b)=>a+b[i].score,0));
 const delta=trials.map(x=>x[2].score-x[1].score);
 assert.ok(trials.flat().every(x=>!x.bombs));
 console.log('role',JSON.stringify({p,params:c.score.program.weights,wins:c.wins,cold:c.cold[0].score,trained:c.warm[0].score,
   validation:[c.comparison.reduce((sum,x)=>sum+x.cold.score,0),c.score.held_after],tally,
   better:delta.filter(x=>x>0).length,worse:delta.filter(x=>x<0).length}));
 if(process.argv.includes('--details'))console.log('test',JSON.stringify(trials));
 if(p===1&&process.argv.includes('--receipt')){
   const ticket=JSON.parse(readFileSync(new URL('../evidence/h12-blade.json',import.meta.url)));
   assert.deepEqual(ticket.upgrade.development.calibration,c);
   assert.deepEqual(ticket.initial.score,first.calibration.score);
   assert.ok(ticket.games.length===3&&ticket.games.every(x=>x.includes('误碰 0')));
   console.log('PASS blade paired replays, transfer and real game receipts');
 }
}
