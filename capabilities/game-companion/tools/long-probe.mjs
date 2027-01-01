import check from 'node:assert/strict';
import './world-graph.js';
import './horizon.js';
import '../../../games/rubiks-cube/src/cube-lab.js';
import './expedition.js';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import * as r from '../../../../Games/games/rubiks-cube/rules/model.ts';
import assert from 'node:assert/strict';
let api;
const read=f=>JSON.parse(readFileSync(new URL('../'+f,import.meta.url)));
runInNewContext(read('assets/cube/expected.json').js,{installCube:a=>api=a},{timeout:1000});
const p=CubeLab.probe(api,r),compile=Expedition.create(p);
let old=[0,0,0];
for(const epoch of [0,0,1,2]){
  const c=Expedition.learn(api,r,old,[2*epoch,0,1]).calibration;
  console.log(JSON.stringify({epoch,score:c.score,wins:c.wins,choices:c.choices,guard:c.guard.length}));
  check.equal(c.score.passed,epoch<2);
  if(c.score.passed)old=c.score.program.weights;
  const plan=compile(old);
  console.log('live', [4,9,24].map((n,i)=>CubeLab.trial(api,p,plan,7281+19*i,n)));
}
const plan=compile(old),stats=[];
for(let i=0;i<48;i++){
  const m=p.fresh();
  for(const k of CubeLab.challenge(2,82021+i*109,20+i%11))api.apply(m,p.moves[k]);
  Object.defineProperty(m,'history',{get(){throw Error('private')}});
  const {path,cost}=plan.solve(m);
  for(const k of path??[])api.apply(m,p.moves[k]);
  stats.push({len:path?.length,solved:api.solved(m),cost});
}
console.log('fresh',stats.filter(x=>x.solved).length,JSON.stringify(stats));

check.ok(stats.every(x=>x.solved&&x.len<=14));
