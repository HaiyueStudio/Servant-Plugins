import {ts,entries,collect,games} from './analyze-games.mjs';
import './game-skills.js';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {runInNewContext} from 'node:vm';
import assert from 'node:assert/strict';
// Only import the two reviewed pure rule modules for this integration test.
const input=id=>collect(entries.find(e=>e.id===id));
const compiled=async(id,rule)=>{
  const a=SkillCompiler.compile(ts,input(id));assert.equal(a.graph.rules,rule);
  let binding;
  runInNewContext(a.js,{installSkill:b=>binding=b},{timeout:500,contextCodeGeneration:{strings:false,wasm:false}});
  const rules=await import(pathToFileURL(resolve(games,id,rule)));
  return {a,binding,rules};
};
const maze=await compiled('gravity-maze','rules/MazeRules.ts');
const key=c=>c.row+','+c.column;
let cells=0;
for(let seed=1;seed<=100;seed++){
  const m=maze.rules.generateMaze(seed);
  const route=GameSkills.path(m.start,m.goal,key,c=>maze.rules.openNeighbors(m,c),c=>maze.rules.isHole(m,c));
  assert(route.length>1&&key(route.at(-1))===key(m.goal));
  for(let i=1;i<route.length;i++){
    const cmd=maze.binding.command(route[i-1],route[i]);
    assert(maze.a.graph.moves[cmd]);
    assert(!maze.rules.hasWall(m,route[i-1],{ArrowUp:'north',ArrowRight:'east',ArrowDown:'south',ArrowLeft:'west'}[cmd]));
    assert(!maze.rules.isHole(m,route[i]));
    cells++;
  }
}
console.log('PASS gravity-maze 100 maps',cells,'safe grid decisions');
const {a,binding,rules}=await compiled('glass-rush','rules/model.ts');
const game=GameSkills.orbit(binding,a.graph,rules);
assert.equal(a.repairs[0].code,'TS2339');
assert(game.calibration.repaired);
const data=game.training();
console.log('training',data.train.length,data.hold.length,a.repairs,game.calibration);
for(const subset of [data.train,data.hold])for(const row of subset){
  assert.equal(row.reward[GameSkills.rank(row.actions,[1,0,0])],20,row.key);
}
for(const weights of [[0,0,0],[1,0,0],[1,1,0]]){
  const batch=Array.from({length:40},(_,i)=>game.evaluate(weights,i+10001));
  const total=k=>batch.reduce((t,v)=>t+Number(v[k]),0);
  console.log(weights,'seeds 10001..10040, 24s, survived',total('alive'),'hits',total('hits'),'passed',total('passed'),'steering frames',total('turns'));
  if(weights[0])assert(total('alive')>=38);
}
for(const [pattern,to] of [['keys.has(\'ArrowRight\')','keys.has(\'Space\')'],['-Math.sign(direction)','Number(direction)']]){
  const sample=input('glass-rush');sample.files['main.ts']=sample.files['main.ts'].replace(pattern,to);
  assert.throws(()=>SkillCompiler.compile(ts,sample));
}
const sample=input('glass-rush');sample.files['main.ts']=sample.files['main.ts'].replaceAll(/\bkeys\b/g,'held');
assert.match(SkillCompiler.compile(ts,sample).js,/c\.held/);
console.log('PASS code regeneration, reject ambiguous/incomplete input');

const combat=await compiled('sky-strike','rules/rules.ts');
const g=combat.a.graph;
const model=(time,stock,bullets)=>({[g.actor]:{x:240,y:800,radius:10,[g.fire]:time},[g.enemy]:[{x:230,y:600,radius:18},{x:240,y:900,radius:10}],[g.stock]:stock,[g.bullets]:bullets});
const tick=s=>GameSkills.shooter(combat.binding,combat.rules,s,16,{fireIntervalMs:180,attractionRadius:90});
const shot={x:240,y:740,radius:6,vx:0,vy:420};
const aimed=tick(model(0,1,[shot]));
assert(aimed.dx!==0&&aimed.target.y===600&&aimed.fire&&!aimed.bomb);
for(let i=0;i<32;i++){
  const bullets=[{...shot,x:238+i/8,y:800}];
  const ev=tick(model(100,i%2,bullets));
  assert.equal(ev.bomb,!!(i%2));assert(!ev.fire);
}
console.log('PASS sky-strike hostile projectile, dodge, targeting, cooldown, bomb inventory');

// Irregular frame pacing, disjoint from training, the 40 comparison seeds and the
// release gate. Check real crossing distances instead of optimizing only a proxy.
function jitter(weights){
  let hits=0,passes=0,total=0,turnSeconds=0;
  for(let seed=54101;seed<=54130;seed++){
    const p=rules.createRound(seed);
    p.phase='playing';
    for(let i=0;p.phase==='playing'&&p.time<30;i++){
      const dt=[1/60,1/90,1/30,.055,1/45][i%5];
      const {key,c}=game.drive(p,weights,dt);
      if(key)turnSeconds+=dt;
      const oldAngle=p.angle,oldZ=c?.gate.z;
      rules.advance(p,dt,key*a.graph.sign);
      if(c?.gate.passed){
        const gate=c.gate;
        const t=Math.max(0,Math.min(1,(oldZ-a.graph.plane)/(oldZ-gate.z)));
        const angle=oldAngle+t*rules.deltaAngle(p.angle,oldAngle);
        const center=gate.angle-(1-t)*gate.spin*dt;
        total+=Math.min(...rules.gateBands(gate).map(b=>Math.abs(rules.deltaAngle(angle,center+b.offset))-b.width));
        passes++;
      }
    }
    hits+=p.hits;
  }
  return {hits,passes,meanAngularGap:total/passes,turnSeconds};
}
const basic=jitter([1,0,0]),wide=jitter([1,1,0]);
console.log('30 varied-rate trials, 30s each, radians from nearest band',JSON.stringify({basic,wide}));
assert(wide.meanAngularGap>basic.meanAngularGap&&wide.hits<=basic.hits&&wide.passes>=basic.passes);
