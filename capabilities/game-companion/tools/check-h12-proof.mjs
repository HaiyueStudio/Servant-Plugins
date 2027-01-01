import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';

import {circuitById,circuitTrack,TOTAL_LAPS} from '../../../../Games/games/neon-circuit/rules/RaceRules.ts';
const load=name=>JSON.parse(readFileSync(new URL('../evidence/h12-'+name+'.json',import.meta.url)));
const racing=load('racing'), blade=load('blade');
for(const [id,receipt] of [['local.race',racing],['local.fruit',blade]]){
  const tickets=[receipt.initial,receipt.upgrade];
  if(id==='local.race')tickets.push(receipt.brake);
  for(const [i,t] of tickets.entries()){
    assert.equal(t.actor,'whale');
    assert.equal(t.id,id);
    assert.equal(t.version,'1.'+i+'.0');
    assert.equal(t.development.context.profile,1);
    assert.equal(t.development.context.signal.weights[2],1);
    assert.ok(t.score.passed&&t.score.regressions===0&&t.development.frames>0);
    assert.equal(t.development.context.donor??null,id==='local.fruit'?racing.brake.digest:null);
    if(i){
      assert.equal(t.prior,tickets[i-1].digest);
      assert.deepEqual(t.development.context.incumbent,tickets[i-1].score.program);
      assert.match(t.revision,/^auto-\d+$/);
      assert.ok(t.development.practice.sessions>=2);
    }
  }
  assert.equal(receipt.games.length,2*tickets.length-1);
  for(const [i,game] of receipt.games.entries()){
    assert.match(game,/玩家 [1-9]\d* 帧/);
    assert.ok(game.includes('策略 ['+tickets[i>>1].score.program.weights.join(', ')+']'));
    assert.ok(game.includes(id==='local.race'?'撞墙 0 · 耐久 100':'误碰 0'));
  }
}
const final=racing.games.at(-1);
assert.match(final,/反应堆回廊 · 制动 [1-9]/);
const finish=circuitTrack(circuitById('reactor-run')).length*TOTAL_LAPS;
const distance=Number(final.match(/赛程 (\d+)/)?.[1]);
assert.ok(distance>=Math.floor(finish)&&distance<finish+25,'expected a full race');
assert.ok(blade.upgrade.development.calibration.accepted);
assert.match(blade.other,/策略 \[1, 0, 0\]/);
const [port,course]=load('preferences');
assert.match(port,/云端港湾 · 制动 0/);
assert.match(course,/反应堆回廊 · 制动 [1-9]/);
console.log('PASS linked releases, matching donor, real input handoff, course switch and independent avatar');
