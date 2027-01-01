// Post-selection stress tests. Never feed test outcomes into program selection.
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {strict as assert} from 'node:assert';
import '../../../games/neon-circuit/src/race-lab.js';
import './course-lab.js';
import '../../../games/fruit-ninja/src/blade-lab.js';
import * as road from '../../../../Games/games/neon-circuit/rules/RaceRules.ts';
import * as blade from '../../../../Games/games/fruit-ninja/rules/model.ts';
function fixture(name,install){
  const a=JSON.parse(readFileSync(new URL('../assets/'+name+'/expected.json',import.meta.url)));
  let api;
  runInNewContext(a.js,{[install]:v=>{api=v}},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
  return {api,g:a.graph};
}
const race=fixture('race','installRace'), fruit=fixture('fruit','installBlade');
const receipt=JSON.parse(readFileSync(new URL('../evidence/h12-racing.json',import.meta.url)));
const prior=receipt.upgrade.score.program.weights;
const proposal=receipt.brake.score.program.weights;
const courses=road.CIRCUITS.map(c=>{
  const t=road.circuitTrack(c), run=w=>[-14,0,14].map(p=>CourseLab.run(race.api,road,race.g,t,w,p));
  const old=run(prior),sample=run(proposal);
  const clean=rows=>rows.filter(p=>p.finished&&!p.hits&&p.hp===100).length;
  const safe=sample.every((p,i)=>p.reward>=old[i].reward)&&clean(sample)===3;
  console.log(c.id,clean(old),clean(sample),sample[1].hits,sample[1].hp,sample[1].time,safe);
  if(c.id==='reactor-run')assert.ok(safe&&clean(old)===0);
  return {id:c.id,old,sample,safe};
});
const lesson=(old,w)=>BladeLab.learn(fruit.api,blade,fruit.g,old,[0,w,1]).calibration;
const cold=lesson([1,0,0],0);
assert.equal(cold.accepted,false);
assert.equal(cold.warm.length,0);
assert.equal(cold.score.tried,9);
assert.equal(cold.score.program.weights[2],0);
assert.equal(cold.score.passed,true);
const warm=lesson([1,0,0],proposal[0]-4);
assert.deepEqual(cold.score.program.weights,warm.cold[0].weights);
assert.equal(lesson(warm.score.program.weights,proposal[0]-4).score.passed,false);
assert.equal(lesson(warm.score.program.weights,0).score.passed,false);
console.log('PASS cold start, duplicate and weaker upgrades rejected');
console.log(JSON.stringify({prior,proposal,courses,cold:cold.score}));
