import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import assert from 'node:assert/strict';
import {collect,entries,ts} from './analyze-games.mjs';
import {inspect} from './discover-control.mjs';
import {inject} from './control-hooks.mjs';
import {explore} from './explore-world.mjs';
import {probeRules} from './probe-transitions.mjs';
import * as reviewed from '../../../../Games/games/pinball/rules/springRules.ts';
import '../../../games/rubiks-cube/src/cube-lab.js';
import * as lattice from '../../../../Games/games/rubiks-cube/rules/model.ts';
import * as arena from '../../../../Games/games/ak47-range/rules/rules.ts';
const read=f=>JSON.parse(readFileSync(new URL('../'+f,import.meta.url)));
const text=readFileSync(new URL('../../../../Games/games/pinball/rules/springRules.ts',import.meta.url),'utf8');
const [probe]=probeRules(text,reviewed);
assert.equal(probe.states.length,4);
assert.equal(probe.plans.length,3);
assert.ok(probe.plans.some(p=>p.args.length===3));
assert.deepEqual(probeRules(text,{}),[]);
console.log('PASS inferred control parameters and replayed state paths on unbound pinball submodule',JSON.stringify(probe));
const proposal=explore({files:{'test.ts':`class Test{
  go(){if(this.x==='A')this.x='B'}
  step(){if(this.x!=='B')return;this.x='C'}
  comment(){/* if(this.x==='A')this.x='C' */}
}`}});
assert.equal(proposal.graphs[0].edges.length,2);
assert.deepEqual(proposal.graphs[0].plans[0].steps,[2,3]);
const input=collect(entries.find(e=>e.id==='rubiks-cube')),d=inspect(input);
assert.equal(d.family,'reversible');
const g=d.graph,artifact=CubeCompiler.compile(ts,input);
assert.deepEqual(artifact,read('assets/cube/expected.json'));
assert.throws(()=>inspect({...input,files:{...input.files,'extra.ts':input.files[g.rules]}}));
assert.throws(()=>inject(input.files[g.file].replaceAll('this.session.update','this.session.read'),g.file,d));
const clone={...input,files:Object.fromEntries(Object.entries(input.files).map(([f,t])=>[f,t.replaceAll('Cube','Unit').replaceAll('cubies','cells').replaceAll('Move','Command').replaceAll('this.session','this.room').replaceAll('session = new','room = new').replaceAll('turn(','submit(').replaceAll('apply(','effect(').replace(/\b(axis|layer|direction|basis|home|position|order)\b/g,word=>'new_'+word)]))};
const renamed=CubeCompiler.compile(ts,clone);
assert.equal(renamed.graph.apply,'effect');
assert.equal(renamed.graph.turn,'submit');
assert.equal(renamed.graph.slot,'room');
let shadow;
runInNewContext(renamed.js,{installCube:v=>shadow=v},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
const moduleExports={};
const transformed=ts.transpileModule(clone.files[g.rules],{compilerOptions:{target:ts.ScriptTarget.ES2020,module:ts.ModuleKind.CommonJS}});
runInNewContext(transformed.outputText,{exports:moduleExports},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
assert.ok(CubeLab.learn(shadow,moduleExports,[0,0,0],[0,0,1]).calibration.score.passed);
console.log('PASS discovery, strict compilation and training with renamed classes, actions and geometry');
let api;
runInNewContext(artifact.js,{installCube:v=>api=v},{timeout:1000,codeGeneration:{strings:false,wasm:false}});
const learn=(old,signal)=>CubeLab.learn(api,lattice,old,signal).calibration;
const courses=[];
for(const persona of [1,2,3]){
  let w=[0,0,0];
  for(const epoch of [0,0,1,2]){
    const c=learn(w,[epoch*2,0,persona]);
    assert.equal(c.score.passed,epoch!==2);
    if(epoch===2){assert.equal(c.score.held_before,c.score.held_after);continue}
    w=c.score.program.weights;
    if(persona===1)courses.push(w);
    console.log('training',persona,epoch,w,c.macros,c.score.held_before,c.score.held_after,c.guard.length);
  }
}
for(const kind of ['2','3']){
  const p=CubeLab.probe(api,lattice,kind);
  assert.throws(()=>p.compile([4,2,1]));
  const plans=courses.map(w=>p.compile(w));
  const result=plans.map(()=>({solved:0,turns:0,expanded:0}));
  const tested=new Set();
  for(let i=0;i<48;i++){
    const m=p.fresh();
    for(const k of CubeLab.challenge(m.order,307001+i*113,3+i%4))api.apply(m,p.moves[k]);
    assert.equal(m.history.length,0);
    Object.defineProperty(m,'history',{get(){throw Error('history is private')}});
    tested.add(p.read(m));
    for(const [j,plan] of plans.entries()){
      const {path,cost}=plan.solve(m);
      result[j].expanded+=cost;
      if(!path)continue;
      const original=p.read(m);
      const target=path.reduce(p.next,original);
      assert.equal(target,p.goal);
      const trial=CubeLab.trial(api,p,plan,307001+i*113,3+i%4);
      assert.deepEqual(trial.path,path);
      result[j].solved++;result[j].turns+=path.length;
    }
  }
  console.log('fresh',kind,tested.size,JSON.stringify(result));
  assert.equal(result.at(-1).solved,48);
}
const rules=new arena.RangeRules();
const routes=[];
for(const o of rules.obstacles){
  const dx=o.width/2+1;
  const a={x:o.x-dx,z:o.z},b={x:o.x+dx,z:o.z};
  for(const [from,to] of [[a,b],[b,a]]){
    const path=WorldGraph.route(rules,from,to);
    const follow=points=>{
      let pos=from;
      for(let k=0;k<600;k++){
        const u=WorldGraph.steering(pos,points);
        pos=rules.move(pos,{x:pos.x+.14*u.x,z:pos.z+.14*u.y});
        if(WorldGraph.dist(pos,to)<.18)return k+1;
      }
      return null;
    };
    routes.push({from,to,path,direct:follow([to]),planned:follow(path.slice())});
  }
}
console.log('routes',routes.length,JSON.stringify(routes));
assert.ok(routes.every(x=>!x.direct&&x.planned));
assert.deepEqual(WorldGraph.route(rules,{x:0,z:3},{x:5,z:-3}),[]);
assert.throws(()=>WorldGraph.explore({},0,300,2));
if(process.argv.includes('--receipt')){
  const c=read('evidence/h14-cube.json');
  for(const [i,t] of c.versions.entries()){
    const {context,calibration}=t.development;
    assert.deepEqual(learn(context.incumbent.weights,context.signal.weights),calibration);
    assert.deepEqual(t.score,calibration.score);
    if(i){assert.equal(t.prior,c.versions[i-1].digest);assert.match(t.revision,/^auto-/)}
    assert.equal(t.development.validation.total,i+1);
  }
  assert.deepEqual(c.games.map(x=>Number(x.match(/还原 (\d+)/)[1])),[1,1,2,2,3]);
  assert.match(c.other,/还原 1 .*策略 \[1, 2, 0\]/);
  const a=read('evidence/h14-arena.json'),b=read('evidence/h14-retention.json');
  for(const x of [...a.games,a.other])assert.match(x,/协同 [1-9].*移动 [1-9].*集合 [1-9]/);
  assert.match(b.extra,/集合 2/);assert.equal(b.active,a.upgrade.digest);
  assert.equal(b.refused.length,2);assert.match(b.result,/3\/3/);
  console.log('PASS live receipts, programs, replay and blocked promotion');
}
console.log('PASS H14');
