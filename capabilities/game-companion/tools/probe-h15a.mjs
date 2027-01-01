import assert from 'node:assert/strict';

import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {teamRules,teamView} from './team-hooks.mjs';
import {ts,collect,entries} from './analyze-games.mjs';
import {inspect} from './discover-control.mjs';
import './world-graph.js';
import '../../../games/ak47-range/src/arena-lab.js';
import './horizon.js';
import './squad.js';
const input=collect(entries.find(x=>x.id==='ak47-range')),graph=inspect(input).graph;
const js=file=>ts.transpileModule(input.files[file],{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const raw=js(graph.rules);
assert.throws(()=>teamRules(raw.replace('this.hits++;','this.hits+=1;')));
assert.throws(()=>teamView(''));
teamView(js(graph.file));
const pkg=new URL('../../../../Games/node_modules/@haiyue/engine/package.json',import.meta.url);
const nav='@haiyue/engine/navigation';
const patched=teamRules(raw).replace(nav,new URL(JSON.parse(readFileSync(pkg)).exports['./navigation'].import,pkg).href);
const r=await import('data:text/javascript;base64,'+Buffer.from(patched).toString('base64'));
let api;
const read=file=>JSON.parse(readFileSync(new URL('../'+file,import.meta.url)));
runInNewContext(read('assets/arena/expected.json').js,{installArena:a=>api=a},{timeout:1000});

const evidence=read('evidence/h15a/arena.json');
const weights=[evidence.initial,evidence.upgrade].map(x=>x.score.program.weights);
for(const [set,start,step] of [['audit',70001,137],['validation',900001,191],['regression',2010123,389],['holdout',4125091,433]]){
  const tests=Array.from({length:128},(_,i)=>start+step*i);
  for(const [name,run] of [['idle',Squad.trial],['solo',ArenaLab.episode]]){
   const rows=tests.map(seed=>weights.map(w=>run(api,r,w,seed)));
   const summary=weights.map((w,i)=>['reward','health','kills','hits','deaths'].map(k=>rows.reduce((s,p)=>s+(k==='deaths'?Number(!p[i].health):p[i][k]),0)));
   const count=f=>rows.filter(([a,b])=>f(a,b)).length;
   const gains=count((a,b)=>b.reward>a.reward), losses=count((a,b)=>b.reward<a.reward), hpLoss=count((a,b)=>b.health<a.health), newDeaths=count((a,b)=>b.health===0&&a.health>0);
   console.log(JSON.stringify({set,name,weights,summary,gains,losses,hpLoss,newDeaths,example:rows.find(([a,b])=>b.health===0&&a.health>0)}));
   assert.ok(summary[1][0]>summary[0][0] && summary[1][1]>=summary[0][1] && newDeaths===0, set+' '+name);
   }
}
const policy=ArenaLab.policy(weights[1]);
const s0={player:{x:0,z:0,heading:0},enemies:[{id:1,x:1,z:0,health:3}],canSee:()=>true,health:100,cooldown:0,reloadRemaining:0};
assert.deepEqual([12,1,5,11,13].map(time=>policy({...s0,time},1/60).fire),Array(5).fill(true));
console.log('PASS firing after restart');
