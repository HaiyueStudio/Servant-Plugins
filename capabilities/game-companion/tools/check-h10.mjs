import {project,entries,collect,ts} from './analyze-games.mjs';
import './game-skills.js';
import './world-skills.js';
import './ink-compiler.js';
import './ink-skills.js';
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
const read=n=>readFileSync(join(project,n),'utf8');
const input=collect(entries.find(e=>e.id==='ink-pinball'));
const pinned=JSON.parse(read('assets/ink/expected.json'));
const compile=(src,p)=>InkCompiler.compile(ts,src,p);
assert.deepEqual(compile(input),pinned);
assert.deepEqual(compile(JSON.parse(read('assets/ink/kit.json')).source),pinned);
const map=Object.fromEntries(Object.entries(pinned.graph.evidence).map(([k,p])=>[k,p.name]));
const proposal={...map,predictX:'x+vx*t',predictY:'y+vy*t+g*t*t/2'};
assert.deepEqual(compile(input,proposal),{...pinned,repairs:[]});
assert.deepEqual(compile(input,{...proposal,predictY:'t*g*0.5*t + t*vy + y'}),{...pinned,repairs:[]});
for(const e of ['y + vy*t','y;alert(3)','Math.pow(t,2)','constructor','y+vy*t+g*t*t','y+vy*t+g*t*t/0','y+vy*t+g*t*t/2+call()']){
  assert.throws(()=>compile(input,{...proposal,predictY:e}));
}
assert.throws(()=>compile(input,{...proposal,controls:'world'}));
const invalid=structuredClone(input);delete invalid.files['input/InkInput.ts'];assert.throws(()=>compile(invalid));
console.log('PASS TypeScript regeneration, 2 equivalent formulae, 9 invalid inputs rejected',pinned.graph.programs);
let api;
runInNewContext(pinned.js,{installWorld:c=>{api=c}},{timeout:300,contextCodeGeneration:{strings:false,wasm:false}});
assert.equal(api.intercept(-110,-232,32,-420,.052),'left');
assert.equal(api.intercept(82,-232,-12,-450,.052),'right');
assert.equal(api.intercept(70,-267,0,170,.06),'');
const {hold,train}=InkSkills.curriculum();
assert.equal(new Set([...hold,...train].map(c=>JSON.stringify(c.actions))).size,72);
const scores=weights=>hold.reduce((n,r)=>n+r.reward[GameSkills.rank(r.actions,weights)],0);
assert.equal(scores([0,0,0]),0);assert.equal(scores([1,0,0]),640);assert.equal(scores([1,1,0]),640);
const held=new Map([[8,'left']]);
globalThis.window={};
const game={input:{press:(k,id)=>held.set(id,k),release:id=>held.delete(id)},ball:{transform:{x:0,y:0}},state:{phase:'ready',score:0,balls:3}};
const play=InkSkills.pilot(api,{game});
play(.016,[1,0,0],true);assert.equal(held.get(-705),'launch');
play(.016,[1,0,0],false);assert.deepEqual([...held],[[8,'left']]);
console.log('PASS pinball key handoff, holdout and timed paddle control');
const keySet=new Set(),boss={x:240,y:100,hitPoints:800,definition:{},radius:85,entered:true};
const strike={boss,player:{x:240,y:550,health:100,radius:15,lives:3},enemies:[boss],bombs:1,
  keys:keySet,phase:'playing',playerBullets:[],enemyBullets:[],elapsedMs:0,score:0,
  bossLaser:{phase:'warning',targetX:240,hitPlayer:false}};
const ctrl=WorldSkills.strike({
  read:g=>({actor:g.player,targets:g.enemies,hazards:g.enemyBullets,stock:g.bombs}),
  apply:(g,k,on)=>on?g.keys.add(k):g.keys.delete(k),blast:g=>g.bombs--
},{game:strike,rules:{LOGICAL_HEIGHT:960,LOGICAL_WIDTH:480,dreadnoughtLaserMuzzle:b=>b}});
const tick=()=>ctrl(1/60,[1,0,0],true);
assert.equal(tick().beams,1);
assert(keySet.has('a')||keySet.has('d'));assert(keySet.has('j'));
window.worldRelease();assert.equal(keySet.size,0);
strike.bossLaser.phase='active';tick();assert.equal(strike.bombs,0);
window.worldRelease();strike.player.health=80;strike.bossLaser.hitPlayer=true;
const snapshot=tick();
assert.equal(snapshot.experience.hits.laser,1);assert.equal(snapshot.laserHits,1);
assert.equal(tick().laserHits,1);
console.log('PASS early beam dodge, emergency bomb, damage attribution and event deduplication');
if(process.argv.includes('--receipt')){
  const ink=JSON.parse(read('evidence/h10-ink.json'));
  assert.equal(read('evidence/h10-generated.ts'),pinned.source);
  if(ink.development.assisted){
    const f=ink.development.formula;
    assert.deepEqual(compile(input,{...map,predictX:f.x,predictY:f.y}),{...pinned,repairs:[]});
  }
  const study=JSON.parse(read('evidence/h10-study.json'));
  assert.equal(study.evidence.sessions,2);assert(study.transfer.accepted);
  for(const {upgrade:r} of [study,ink])assert(r.passed && !r.regressions && r.held_after>r.held_before);
  console.log('PASS actual approved artifacts, cross-game transfer and automatic training receipts');
}
