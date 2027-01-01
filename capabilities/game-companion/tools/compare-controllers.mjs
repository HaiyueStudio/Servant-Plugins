import {createHash} from 'node:crypto';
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


const legacy={WorldGraph,Horizon};
for(const [file,sha] of [['arena-lab.js','E7F9B6F422D8F70F2CABA696B758051B667F319C3DEECBF850DC84C7CA682688'],['squad.js','76411F5F3771B67723CF4BDADC1B12475166B8FAE60BB2B5A514EBED730F9733']]){
  const bytes=readFileSync(new URL('../target/h15a-history/H15/'+file,import.meta.url));
  assert.equal(createHash('sha256').update(bytes).digest('hex').toUpperCase(),sha);
  runInNewContext(bytes.toString(),legacy,{timeout:1000});
}
const evidence=read('evidence/h15-arena.json');
for(const t of [evidence.initial,evidence.upgrade]){
  const weights=t.score.program.weights;
  const historical=t.development.calibration.team.map(({after})=>after);
  const play=(s,id)=>s.trial(api,r,weights,id);
  for(const receipt of historical)assert.deepEqual(JSON.parse(JSON.stringify(play(legacy.Squad,receipt.seed))),receipt);
  for(const [set,ids] of [['published',historical.map(x=>x.seed)],['audit',Array.from({length:128},(_,i)=>70001+137*i)],['validation',Array.from({length:128},(_,i)=>900001+191*i)],['regression',Array.from({length:128},(_,i)=>2010123+389*i)],['holdout',Array.from({length:128},(_,i)=>4125091+433*i)]]){
    const rows=ids.map(id=>[play(legacy.Squad,id),play(Squad,id)]);
    const totals=[0,1].map(i=>Object.fromEntries(['reward','health','deaths'].map(key=>[key,rows.reduce((sum,row)=>sum+(key==='deaths'?Number(!row[i].health):row[i][key]),0)])));
    const newDeaths=rows.filter(([a,b])=>a.health&&!b.health).map(([a])=>a.seed);
    console.log(JSON.stringify({set,weights,totals,newDeaths,hpLoss:rows.filter(([a,b])=>a.health>b.health).length}));
    assert.equal(newDeaths.length,0);
    assert.ok(totals[1].reward>=totals[0].reward && totals[1].health>=totals[0].health);
  }
}
