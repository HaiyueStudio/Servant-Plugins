import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import assert from 'node:assert/strict';
import '../../../games/neon-circuit/src/race-lab.js';
import './course-lab.js';
import * as rules from '../../../../Games/games/neon-circuit/rules/RaceRules.ts';
const a=JSON.parse(readFileSync(new URL('../assets/race/expected.json',import.meta.url)));
let api;
runInNewContext(a.js,{installRace:x=>{api=x}},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
const choices=[];
for(const persona of [1,2,3]){
  const x=CourseLab.learn(api,rules,a.graph,[4,7,3],[0,0,persona]).calibration;
  console.log(persona,x.score.program,x.train[0].after,x.score.passed);
  if(persona===1&&process.argv.includes('--receipt')){
    const record=JSON.parse(readFileSync(new URL('../evidence/h12-racing.json',import.meta.url)));
    assert.deepEqual(x,record.brake.development.calibration);
    assert.ok(record.games.at(-1).includes('反应堆回廊')&&record.games.at(-1).includes('撞墙 0 · 耐久 100'));
    console.log('PASS reactor original WebGPU receipt');
  }
  assert.ok(x.train[0].before.hits>0&&x.hold.every(p=>p.after.finished&&!p.after.hits&&p.after.hp===100));
  assert.equal(CourseLab.learn(api,rules,a.graph,x.score.program.weights,[0,0,persona]).calibration.score.passed,false);
  assert.ok(x.score.passed);
  choices.push(x.score.program.weights[0]);
}
assert.equal(new Set(choices).size,3);
