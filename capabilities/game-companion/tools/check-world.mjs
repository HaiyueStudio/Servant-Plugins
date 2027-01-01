import {collect,entries,project,ts} from './analyze-games.mjs';
import './world-compiler.js';
import './game-skills.js';
import './world-skills.js';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {join} from 'node:path';
import assert from 'node:assert/strict';

const observe=WorldSkills.observer();
const actor={x:1,y:3,radius:1};
const sample=()=>observe(.05,actor,{kind:'arena'},[],[],{},{},false);
const a=sample();actor.x+=2;
const b=sample();
assert.equal(b.actor.id,a.actor.id);
assert.equal(a.actor.x,1);
assert.equal(b.actor.vx,20);
assert.equal(b.seq,2);
assert.equal(WorldSkills.approach(b.actor,{x:13,y:3,vx:0,vy:0,radius:1},.8),-2);
actor.x=NaN;assert.throws(sample);

for(const [id,name] of [['gravity-maze','maze'],['sky-strike','strike']]){
  const read=n=>JSON.parse(readFileSync(join(project,'assets',name,n+'.json'),'utf8'));
  const source=collect(entries.find(e=>e.id===id));
  const compile=(s,p)=>WorldCompiler.compile(ts,s,p);
  const actual=compile(source),kit=read('kit'),expected=read('expected');
  assert.deepEqual(actual,expected);
  assert.deepEqual(compile(kit.source),expected);
  assert.equal(actual.diagnostics,0);
  const patch=Object.fromEntries(Object.entries(actual.graph.evidence).map(([k,v])=>[k,v.name]));
  const fixed=compile(source,patch);
  assert.deepEqual(fixed,{...actual,repairs:[]});
  const role=Object.keys(patch)[0];
  for(const field of ['constructor','__proto__','x;alert(1)',Object.values(patch)[1]]){
    assert.throws(()=>compile(source,{[role]:field}));
  }
  const invalid=structuredClone(kit.source);
  delete invalid.files[actual.graph.evidence[role].file];
  assert.throws(()=>compile(invalid));
  let api;
  runInNewContext(expected.js,{installWorld:b=>{api=b}},{timeout:500,contextCodeGeneration:{strings:false,wasm:false}});
  if(name==='strike'){
    globalThis.window={};
    try{
      const player={x:240,y:805,health:100,lives:3,radius:7,fireCooldownMs:0};
      const game={player,enemies:[{x:340,y:405,vx:55,vy:80,radius:15,hitPoints:3}],
        phase:'playing',playerBullets:[],enemyBullets:[],keys:new Set(['w']),bombs:1,score:0,elapsedMs:0,
        activateBomb(){this.bombs--}};
      const frame=WorldSkills.strike(api,{game,rules:{LOGICAL_WIDTH:480,LOGICAL_HEIGHT:960}});
      const tick=active=>frame(1/60,[1,1,0],active);
      const shot=tick(true);
      assert(shot.lead>0 && game.keys.has('j') && game.keys.has('d'));
      window.worldRelease();assert.deepEqual([...game.keys],['w']);
      game.enemyBullets.push({x:240,y:805,vx:0,vy:360,radius:4});
      tick(false);assert.equal(game.bombs,1);assert.deepEqual([...game.keys],['w']);
      assert.equal(tick(true).evades,1);assert.equal(game.bombs,0);
      window.worldRelease();tick(true);window.worldRelease();
      assert.equal(game.bombs,0);assert.deepEqual([...game.keys],['w']);
    }finally{delete globalThis.window}
  }else{
    const start={row:0,column:0},goal={row:0,column:1};
    const matrix=new Float64Array(16);matrix[12]=-.74;
    const tilt={worldToBoard:p=>p};
    const game={layout:{columns:2,rows:1,goal},_won:false,_restartCount:0};
    const h={game,tilt,ballTransform:{localMatrix:matrix},config:{BALL_RADIUS:.31,CELL_SIZE:1.48,MAX_TILT:.29},
      rules:{openNeighbors:(_,c)=>c.column?[start]:[goal],isHole:()=>false}};
    const tick=WorldSkills.maze(api,h);
    tick(1/60,[1,1,0],false);assert(!('_targetRoll' in tilt));
    tick(1/60,[1,1,0],true);
    const roll=tilt._targetRoll;
    assert(roll<0 && Math.abs(roll)<=h.config.MAX_TILT);
    tick(1/60,[1,1,0],true);
    assert(Math.abs(tilt._targetRoll-roll)<=.42/60+1e-10);
    matrix[12]=0;tick(1/60,[1,1,0],true);matrix[12]=.74;game._won=true;
    const end=tick(1/60,[1,1,0],true);
    assert(end.complete && end.count===1 && end.count===end.total && tilt._targetRoll===0 && tilt._targetPitch===0);
  }
  const data=WorldSkills.curriculum(name==='maze');
  assert.equal(new Set([...data.train,...data.hold].map(c=>JSON.stringify(c.actions))).size,72);
  const evaluate=weights=>{
    const picks=data.hold.map(c=>GameSkills.rank(c.actions,weights));
    return {hits:picks.filter((j,i)=>data.hold[i].reward[j]===32).length,
      preferred:picks.filter(j=>j===2).length};
  };
  const cold=evaluate([0,0,0]),safe=evaluate([1,0,0]),tuned=evaluate([1,1,0]);
  assert.equal(safe.hits,20);assert.equal(tuned.hits,20);assert(safe.hits>cold.hits);
  assert(tuned.preferred>safe.preferred);
  console.log('PASS',id,actual.repairs.length,'repairs, isolated forward tests',JSON.stringify({cold,safe,tuned}));
}

// Replay the actual reviewed weights from a completed desktop run without launching a game.
if(process.argv.includes('--receipt')){
  const evidence=f=>readFileSync(join(project,'evidence',f),'utf8');
  const report=JSON.parse(evidence('h9-report.json'));
  for(const name of ['maze','strike']){
    const id='local.'+name,{initial,upgrade,development:d,rehearsal,skills}=report[id];
    const expected=JSON.parse(readFileSync(join(project,'assets',name,'expected.json'),'utf8'));
    assert.equal(evidence('h9-'+id+'.ts'),expected.source);
    assert.deepEqual(d.repairs,expected.repairs);
    assert.equal(d.compiler,expected.compiler);
    assert.equal(d.world,1);
    assert.equal(skills.filter(x=>x.startsWith(id+' 1.1.0 ')).length,2);
    const data=WorldSkills.curriculum(name==='maze');
    const sum=(weights,bonus)=>data.hold.reduce((total,c)=>{
      const i=GameSkills.rank(c.actions,weights);
      return total+c.reward[i]+bonus*c.actions[i][1];
    },0);
    assert.equal(sum([0,0,0],0),initial.held_before);
    assert.equal(sum(initial.program.weights,0),initial.held_after);
    assert.equal(sum(initial.program.weights,1),upgrade.held_before);
    assert.equal(sum(upgrade.program.weights,1),upgrade.held_after);
    for(const r of [initial,upgrade]){
      assert(r.passed && r.regressions===0 && r.held_before<r.held_after);
    }
    for(const trial of [d.validation,rehearsal]){
      if(name==='maze')assert(trial.falls===0 && trial.brakes>0);
      else assert(trial.seconds>=12 && trial.total>0 && trial.lead>0);
    }
    if(name==='strike'){
      assert.deepEqual(d.transfer.shared,['safe_pass']);
      assert(d.transfer.accepted && d.transfer.warm.tried<d.transfer.cold.tried);
      assert(d.transfer.warm.held_after>=d.transfer.cold.held_after);
    }
    console.log('PASS',id,'installed adapter and actual policy replay',upgrade.held_before,'->',upgrade.held_after);
  }
}
