import {entries,collect,ts} from './analyze-games.mjs';
import './race-compiler.js';
import '../../../games/neon-circuit/src/race-lab.js';
import * as rules from '../../../../Games/games/neon-circuit/rules/RaceRules.ts';
import assert from 'node:assert/strict';
import {runInNewContext} from 'node:vm';
import {search} from './discover-driving.mjs';
import {readFileSync} from 'node:fs';
const discovered=search();
const proposals=discovered.filter(x=>x.status==='review');
console.log('discovery',discovered.length,proposals.map(x=>x.id));
const detected=proposals.find(x=>x.id==='neon-circuit');
assert.ok(detected);
const input=collect(detected);
const a=RaceCompiler.compile(ts,input);
const prod=JSON.parse(readFileSync(new URL('../assets/race/expected.json',import.meta.url)));
assert.deepEqual(a,prod);
// Re-discover renamed private fields, model class and integrator rather than relying on the checked-in graph.
const renamed={...input,files:Object.fromEntries(Object.entries(input.files).map(([k,v])=>[k,v.replaceAll('this.track','this.lane').replaceAll('this.state','this.pose').replaceAll('stepRace','simulateVehicle').replaceAll('NeonCircuitGame','RenamedCar')]))};
const other=RaceCompiler.compile(ts,renamed);
assert.equal(other.graph.vehicle,'pose');
assert.equal(other.graph.step,'simulateVehicle');
assert.ok(other.js.includes('c.lane'));
assert.throws(()=>RaceCompiler.compile(ts,{...input,files:{...input.files,duplicate:input.files[a.graph.file]}}));
let api;
runInNewContext(a.js,{installRace:x=>{api=x}},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
const receipt=process.argv.includes('--receipt')?JSON.parse(readFileSync(new URL('../evidence/h11-race.json',import.meta.url))):null;
let w=[0,0,0];
for(let i=0;i<3;i++){
  const x=RaceLab.lab(api,rules,a.graph,w,[0,0,0]).calibration;
  console.log(JSON.stringify(x.score),x.wins);
  assert.equal(x.score.passed,i<2);
  if(receipt&&i<2){
    const ticket=i?receipt.upgrade:receipt.initial;
    assert.deepEqual(ticket.score,x.score);
    assert.deepEqual(ticket.development.calibration.train,x.train);
    assert.deepEqual(ticket.development.calibration.hold,x.hold);
    assert.equal(ticket.development.validation.hits,0);
    assert.equal(ticket.development.validation.total,100);
    assert.equal(ticket.actor,'whale');
    if(i)assert.equal(ticket.prior,receipt.initial.digest);
    console.log('PASS controller receipt, identical Node and WebView2 race pairs',ticket.version);
  }
  assert.equal(x.train.length,12);
  assert.equal(x.hold.length,10);
  if(i===1){
    const only=rules.circuitTrack(rules.circuitById(null));
    const pairs=Array.from({length:40},(_,j)=>({before:RaceLab.episode(api,rules,a.graph,only,w,501+j,20),
      after:RaceLab.episode(api,rules,a.graph,only,x.score.program.weights,501+j,20)}));
    const external=RaceLab.assess(x.train,pairs);
    assert.ok(external.passed);
    console.log('external check',JSON.stringify(external));
    if(process.argv.includes('--details'))console.log('poses',JSON.stringify(pairs));
    if(process.argv.includes('--tracks')){
      // Out of distribution, rules only. No volcano hazard system or WebGPU claims.
      for(const circuit of rules.CIRCUITS){
        const track=rules.circuitTrack(circuit);
        function complete(weights){
          let state=rules.createInitialRaceState(),pads=0;
          while(!state.finished&&!state.destroyed&&state.elapsed<240){
            const u=RaceLab.driver(api,rules,track,state,weights);
            const out=rules.stepRace(track,state,u,1/120);
            if(out.events.includes('boost'))pads++;
            state=out.state;
          }
          return {seconds:+state.elapsed.toFixed(2),hp:+state.health.toFixed(1),hits:state.wallHits,finished:state.finished,pads};
        }
        const base=complete(w),upgrade=complete(x.score.program.weights);
        if(circuit.id==='sky-harbor'){
          assert.ok(base.finished&&upgrade.finished&&upgrade.hits===0&&upgrade.seconds<base.seconds);
        }
        console.log('road study',JSON.stringify({id:circuit.id,base,upgrade}));
      }
    }
    const damage=structuredClone(x.hold);
    damage[0].after.hits+=1;
    assert.equal(RaceLab.assess(x.train,damage).passed,false);
    const slower=structuredClone(x.hold);
    slower[2].after.meters=slower[2].before.meters-1;
    assert.equal(RaceLab.assess(x.train,slower).passed,false);
    assert.equal(RaceLab.lab(api,rules,a.graph,w,[1,0,0]).calibration.cause,'擦碰护栏');
    assert.equal(RaceLab.lab(api,rules,a.graph,w,[0,1,0]).calibration.cause,'弯道偏离');
  }
  w=x.score.program.weights;
}
