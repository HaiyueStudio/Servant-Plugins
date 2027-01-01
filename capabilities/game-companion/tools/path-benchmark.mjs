// Repeated promotion and out-of-sample play. Load the rules once, never the renderer.
// Run from Pet with Node 24. Optional rounds, interval seconds, file and start seed.
import { registerHooks } from 'node:module';
import { appendFileSync, writeFileSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';
import assert from 'node:assert/strict';
const hook = registerHooks({ resolve(s, c, n) { return n(/^\.{1,2}\//.test(s) && !/\.[a-z0-9]+$/i.test(s) ? s+'.ts' : s, c); } });
const { evolve } = await import('../../../../Games/games/shared/companion/lab.mjs');
const { compilePolicy } = await import('../../../../Games/games/shared/companion/Adapter.ts');
const { pathArena, pathLevel } = await import('../../../../Games/games/entanglement-path/game/Arena.ts');
const { pathChoice } = await import('../../../../Games/games/entanglement-path/game/Partner.ts');
const { VersusMatch, greedyChoice } = await import('../../../../Games/games/entanglement-path/game/VersusRules.ts');
const verify=process.argv.includes('--confirm');
const tournament=verify||process.argv.includes('--challenger')?await import('../../../../Games/games/entanglement-path/game/Tournament.mjs'):null;
hook.deregister();

function duel(level, seed, style, mode, code) {
  const policy = compilePolicy(code);
  const match = new VersusMatch(level, seed, mode);
  while (!match.winner) {
    assert(match.moves.length < level.cells.length * 2);
    const choice = match.turn === 'human' ? greedyChoice(level, seed, match.human) : pathChoice(match, style, policy);
    match.play(match.turn, choice);
  }
  return [match.winner === 'machine' ? 2 : match.winner === 'draw' ? 1 : 0, mode === 'race' ? match.machine.score : 0];
}

const rounds = Number(process.argv[2] ?? 1);
const period = 1000 * Number(process.argv[3] ?? 0);
const output = process.argv[4];
const start = Number(process.argv[5] ?? 1);
assert(Number.isInteger(rounds) && rounds>0 && rounds<=1000 && Number.isInteger(start) && start>=1 && start<=10000 && period>=0 && period<=600000);
if(output) writeFileSync(output,'',{flag:'wx'});
const arenas=new Map([['path-v1',pathArena]]);
let previous='';
const started=performance.now();
for(let i=0;i<rounds;i++){
  const round=start+i;
  const time=performance.now();
  const trial=tournament?(verify?tournament.verifiedTrial:tournament.pathTrial)({game:'path-v1',previous,round}):evolve({game:'path-v1',previous,round},arenas);
  assert.equal(trial.after,trial.replay);
  const pass=tournament?(verify?tournament.confirmed(trial):tournament.qualifies(trial)):trial.score>=trial.initial && trial.after>trial.before;
  if(pass) previous=trial.code;
  // Same fresh seeds across codes and styles. Never used for promotion.
  const detail={};
  for(const code of new Set(['','0132221',previous,trial.previous,trial.code])){
    const groups={};
    for(const radius of [3,4])for(const style of ['guard','press'])for(const mode of ['shared','race']){
      const level=pathLevel(radius);
      const stats=[0,0,0,0]; // wins, draws, losses, race points
      for(let j=0;j<12;j++){
        const seed=3000000000+round*32+j;
        const [result,points]=duel(level,seed,style,mode,code);
        stats[2-result]++;
        stats[3]+=points;
        if(j===0) assert.deepEqual(duel(level,seed,style,mode,code),[result,points]);
      }
      groups[[radius,style,mode].join('/')]=stats;
    }
    detail[code||'builtin']=groups;
  }
  const row=JSON.stringify({at:new Date(),trial,pass,active:previous,detail,ms:Math.round(performance.now()-time),rss:process.memoryUsage.rss()});
  if(output) appendFileSync(output,row+'\n');
  if(!output || !i || i===rounds-1 || (i+1)%60===0) console.log(output ? [round,previous,trial.after,trial.before,Date.now()] : row);
  if(i+1<rounds && period) await delay(Math.max(0,started+period*(i+1)-performance.now()));
}
