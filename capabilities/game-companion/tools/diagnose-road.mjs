// Development-only counterfactuals. No save access, activation or production input injection.
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {collect,entries,ts} from './analyze-games.mjs';
import './race-compiler.js';
import '../../../games/neon-circuit/src/race-lab.js';
import * as rules from '../../../../Games/games/neon-circuit/rules/RaceRules.ts';
import assert from 'node:assert/strict';
const a=RaceCompiler.compile(ts,collect(entries.find(e=>e.id==='neon-circuit')));
assert.deepEqual(a,JSON.parse(readFileSync(new URL('../assets/race/expected.json',import.meta.url))));
let api;
runInNewContext(a.js,{installRace:v=>{api=v}},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
const w=RaceLab.lab(api,rules,a.graph,[0,0,0],[0,0,0]).calibration.score.program.weights;
const trained=RaceLab.lab(api,rules,a.graph,w,[0,0,0]).calibration.score.program.weights;
const cases=[];
for(const circuit of rules.CIRCUITS){
  const t=rules.circuitTrack(circuit);
  // Build a speed envelope from actual road-plane tangent changes. Propagate
  // braking constraints backwards around the loop, including its seam.
  const n=Math.ceil(t.length/40),ds=t.length/n;
  const turns=Array.from({length:n},(_,i)=>Math.abs(rules.frameTurn(
    rules.sampleTrack(t,i*ds),rules.sampleTrack(t,(i+1)*ds)))/ds);
  function trial(strategy,offset=0){
    const caps=turns.map(k=>Math.min(1500,(strategy?.rate??1)/Math.max(k,.00001)));
    if(strategy)for(let i=2*n-1;i>=0;i--)caps[i%n]=Math.min(caps[i%n],Math.sqrt(caps[(i+1)%n]**2+2*ds*strategy.decel));
    let s={...rules.createInitialRaceState(),lateral:offset},brakes=0,peak=0;
    const impacts=[];
    while(!s.finished&&!s.destroyed&&s.elapsed<270){
      const i=Math.floor(s.distance/ds)%n;
      const control=RaceLab.driver(api,rules,t,s,trained);
      const demand=turns[i]*s.speed/rules.steeringYawRate(s.speed);
      peak=Math.max(peak,demand);
      if(strategy&&s.speed>caps[i]){
        control.throttle=0;control.brake=1;brakes++;
      }
      const out=rules.stepRace(t,s,control,1/120);
      if(out.events.includes('wall')){
        impacts.push({lap:s.lap,at:Math.round(s.distance),speed:Math.round(s.speed),peak:+peak.toFixed(2)});
        peak=0;
      }
      s=out.state;
    }
    return {strategy,offset,time:+s.elapsed.toFixed(2),finished:s.finished,hp:+s.health.toFixed(2),hits:s.wallHits,brakes,impacts};
  }
  const original=trial(null);
  if(original.finished&&original.hits===0)continue;
  const probes=[];
  for(const rate of [.42,.55,.68,.8])for(const decel of [300,550,850]){
    probes.push(trial({rate,decel}));
  }
  const best=probes.filter(x=>x.finished&&!x.hits).sort((a,b)=>a.time-b.time)[0];
  const checks=best?[-25,25,-10,10].map(x=>trial(best.strategy,x)):[];
  const passed=!!best&&checks.every(x=>x.finished&&!x.hits&&x.hp===100);
  cases.push({id:circuit.id,original,probes,best,checks,passed,activated:false});
}
console.log(JSON.stringify(cases,null,2));
