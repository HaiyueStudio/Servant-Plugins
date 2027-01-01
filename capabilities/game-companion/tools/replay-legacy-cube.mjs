import check from 'node:assert/strict';
import './world-graph.js';
import './horizon.js';
import '../../../games/rubiks-cube/src/cube-lab.js';
import './expedition.js';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import * as r from '../../../../Games/games/rubiks-cube/rules/model.ts';
let api;
const read=f=>JSON.parse(readFileSync(new URL('../'+f,import.meta.url)));
runInNewContext(read('assets/cube/expected.json').js,{installCube:a=>api=a},{timeout:1000});
const p=CubeLab.probe(api,r),compile=Expedition.create(p);
// The live H15 board uses longer scrambles. Also compare identical historical positions.
const archived=read('evidence/h14-cube.json').versions;
for(const t of archived){
  const policy=p.compile(t.score.program.weights);
  const c=t.development.calibration;
  let solved=0,rows=0;
  for(const {after} of [...c.train,...c.hold,...c.guard]){
    const got=CubeLab.trial(api,p,policy,after.seed,after.length);
    check.deepEqual(got,after);
    rows++;
    if(got.path) solved++;
  }
  console.log('PASS H14',t.version,'identical puzzles, paths, costs and rewards',rows,'solved',solved);
}
const old=archived.at(-1).score.program.weights;
const next=Expedition.learn(api,r,old,[0,0,1]).calibration;
check.equal(next.score.passed,true);
const weights=next.score.program.weights;
for(const t of archived){
  const c=t.development.calibration;
  for(const {after} of [...c.train,...c.hold,...c.guard]){
    const got=CubeLab.trial(api,p,compile(weights),after.seed,after.length);
    check.ok(got.reward>=after.reward,'legacy regression '+after.seed);
  }
}
console.log('PASS prospective long-course transfer from H14',JSON.stringify(next.score));
