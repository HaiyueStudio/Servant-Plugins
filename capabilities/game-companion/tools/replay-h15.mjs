// Re-run transfer using approved experiment receipts and the real range rules.
// No actor database or running game is needed here.
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import assert from 'node:assert/strict';
import * as rules from '../../../../Games/games/ak47-range/rules/rules.ts';
import '../../../games/ak47-range/src/arena-lab.js';
const load=path=>JSON.parse(readFileSync(new URL('../'+path,import.meta.url)));
const paper=load('evidence/h15-paper.json'),arena=load('evidence/h15-arena.json');
const prior=paper.upgrade.score.program.weights[1];
assert.equal(paper.upgrade.actor,arena.upgrade.actor);
assert.ok(paper.skills.some(x=>x.includes('落点预测 ('+prior+')')));
let api;
runInNewContext(load('assets/arena/expected.json').js,{installArena:a=>api=a},{timeout:1000});
const old=arena.initial.score.program.weights;
const c=ArenaLab.learn(api,rules,old,[0,prior,1]).calibration;
assert.equal(c.duel.length,18);
assert.equal(c.prior,prior);
assert.ok(c.score.passed);
const losses=c.duel.filter(({before:a,after:b})=>b.health<=0||b.health<a.health||b.reward<a.reward).length;
const delta=c.duel.slice(6,14).reduce((d,r)=>d+r.after.reward-r.before.reward,0);
assert.equal(c.losses,losses);
assert.equal(c.accepted,!losses&&delta>0&&c.warm.objective>c.cold.objective);
assert.deepEqual(c.score.program.weights,c.accepted?c.warm.weights:c.cold.weights);
console.log(JSON.stringify({source:'local.paper',target:'local.arena',prior,cold:c.cold,warm:c.warm,losses,delta,accepted:c.accepted,reason:c.reason}));
