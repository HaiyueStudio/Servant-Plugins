// Deterministic input regression alongside the full WebGPU window tests.
// Use the published game session and rules. Only the DOM and time are simulated.
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import assert from 'node:assert/strict';
import * as rules from '../../../../Games/games/rubiks-cube/rules/model.ts';
import * as range from '../../../../Games/games/ak47-range/rules/rules.ts';
import {ts} from './analyze-games.mjs';
import './world-graph.js';
import '../../../games/ak47-range/src/arena-lab.js';
import '../../../games/rubiks-cube/src/cube-lab.js';
const read=f=>readFileSync(new URL(f,import.meta.url),'utf8');
const session=read('../../../../Games/games/rubiks-cube/game/session.ts');
const exports={};
runInNewContext(ts.transpileModule(session,{compilerOptions:{target:ts.ScriptTarget.ES2020,module:ts.ModuleKind.CommonJS}}).outputText,
  {exports,require:id=>{assert.equal(id,'../rules/model');return rules}},{timeout:1000});
function fixture(name,game,modules,weights,base){
  let time=0;
  const listeners=new Map();
  const window={
    petConfig:{stage:'live',weights,base},
    addEventListener:(key,fn)=>listeners.set(key,fn),
    ipc:{postMessage:raw=>{window.snapshot=JSON.parse(raw)}}
  };
  const env={window,document:{createElement:()=>({style:{}}),body:{append(){}}},performance:{now:()=>time},
    URLSearchParams,location:{search:'?seed=7281'},WorldGraph,CubeLab,ArenaLab,setInterval(){}};
  const artifact=JSON.parse(read('../assets/'+name+'/expected.json'));
  runInNewContext(read('./'+name+'-bridge.js')+'\n'+artifact.js,env,{timeout:1000});
  window.petStart(game,modules);
  return {window,advance:ms=>time+=ms,event:(k,code)=>listeners.get(k)({code,preventDefault(){},stopImmediatePropagation(){}})};
}
const game={start(k){this.session=new exports.CubeSession(k)}};
const cube=fixture('cube',game,rules,[3,3,4],[1,2,0]);
function frames(n){
  for(let i=0;i<n;i++){
    cube.advance(1000/30);
    if(cube.window.petPaused())continue;
    cube.window.petStep(game);game.session.update(1/30);
  }
}
frames(2);cube.event('keydown','Space');
const before=game.session.active.elapsed;
frames(12);assert.equal(game.session.active.elapsed,before);
cube.event('keydown','Space');frames(300);
assert.equal(cube.window.snapshot.count,3);
assert.equal(cube.window.snapshot.checks,28);
assert.equal(cube.window.snapshot.finished,true);
assert.ok(cube.window.snapshot.auto<300);
cube.event('pointerdown');cube.event('pointerup');
assert.equal(game.session.turn({axis:1,direction:-1,layer:1}),true);
frames(45);
assert.equal(cube.window.snapshot.mode,'manual');
assert.equal(game.session.model.solved,false);
cube.event('keydown','F2');frames(32);
assert.equal(game.session.model.solved,true);
assert.equal(cube.window.snapshot.count,4);
cube.event('pointerdown');cube.event('pointerup');cube.event('keydown','F2');frames(24);
assert.equal(cube.window.snapshot.count,4,'already solved must not earn credit');
cube.event('keydown','KeyN');frames(8);
game.session.model.apply({axis:2,direction:1,layer:1},false);
frames(18);assert.equal(cube.window.snapshot.mode,'manual');
console.log('PASS 30 Hz, pause, handoff, user turn, no duplicate win, drift returns manual control');
const g={rules:new range.RangeRules(),muzzle:()=>({x:0,z:3})};
const arena=fixture('arena',g,range,[12,-10,10],[1,0,0]);
const pad={values:{x:0,y:0},held:new Set(),pressed:new Set()};
arena.event('keydown','KeyW');
let result=arena.window.petPad(g,pad);
assert.equal(result.values.y,-1);
assert.ok(Number.isFinite(result.values.rx));
arena.event('keyup','KeyW');
pad.values.x=.8;
result=arena.window.petPad(g,pad);assert.equal(result.values.x,.8);
pad.values.rx=.6;
assert.equal(arena.window.petPad(g,pad),pad,'right stick overrides assistance');
pad.values.rx=pad.values.x=0;
arena.advance(610);arena.event('keydown','KeyG');
for(let i=0;i<320;i++){
  arena.advance(1000/30);g.rules.time+=1/30;
  const u=arena.window.petPad(g,pad).values,p=g.rules.player;
  const point=g.rules.move(p,{x:p.x+u.x*4.4/30,z:p.z+u.y*4.4/30});
  Object.assign(p,point);
}
assert.equal(arena.window.snapshot.arrived,1);
assert.ok(WorldGraph.dist(g.rules.player,{x:-9,z:-3})<.2);
arena.event('keydown','F2');
assert.equal(arena.window.petPad(g,pad),pad);
console.log('PASS keyboard, left stick, aim override, rally, full takeover');
