// Paired deterministic tests. Both sides of each comparison get the exact same
// player inputs, map and PRNG seed. Only one carries the prior game's profile.
import {Companion} from './fixtures/adapter022.ts';
import {createGame,stepGame,canMove} from '../../../../Games/games/tank-battle/rules/rules.ts';
import {Wingman,Coordination,lane} from './fixtures/wingman022.ts';
import {writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
function wire(d){return [d.n,d.fast,d.slow,d.ms,d.recent,...d.lanes,...d.routes,...d.chains,...d.results].join(',')}
function play(seed,prior,phase){
  const s=createGame(2,seed);
  const adapter=new Companion('tank-v1',prior?.preference>=35?'press':'guard',new URLSearchParams(prior?{team:wire(prior.data)}:{}));
  const c=new Coordination(), bot=new Wingman(), team=adapter.team;
  let decisions=0, feedback=0, crossings=0, previous=0;
  const roles={base:0,rescue:0,cover:0,lead:0};
  const sequence=phase===0?[0,0,3,0,1,0,0,1]:[1,1,2,3,3,3,0,1];
  for(let t=0;t<3600 && s.phase==='playing';t++){
    const human=s.tanks.find(t=>t.player===1), direction=sequence[Math.floor(t/48)%sequence.length];
    // Fixed scripts do not fire back at their own spawn in the normal schedule.
    const stress=process.argv.includes('--stress');
    const input={direction,fire:stress?(phase===0?t%60<36:t%96<12):direction===0};
    if(human){
      const n=adapter.rhythm.count;
      adapter.observe(1/60,input.fire||direction===0?1:.15);
      if(adapter.rhythm.count!==n){
        c.record(s,human,input,team);
        const cur=lane(human.x)+1;
        if(previous&&cur!==previous)crossings++;
        previous=cur;
      }
    }
    const role=team.data.n<6?undefined:c.role(s,adapter.style,team);
    const old=team.data.results.join();
    c.feedback(s,role,adapter.style,team);
    if(old!==team.data.results.join())feedback++;
    if(role)roles[role]++;
    if(role==='cover'&&adapter.style==='guard'||role==='lead'&&adapter.style==='press')decisions++;
    const partner=bot.decide(s,adapter.style,canMove,undefined,role,human?team.lane(lane(human.x)):undefined);
    stepGame(s,[input,partner]);
  }
  return {team,stats:{kills:s.killed,base:Number(s.baseAlive),lives:s.players[0].lives,cleared:Number(s.phase==='cleared'),ticks:s.tick,feedback,crossings,decisions,roles}};
}
const matches=[];
let history;
const count=process.env.TEAM_SEED?Number(process.env.TEAM_N??144):48;
for(let i=0;i<count;i++){
  const seed=Number(process.env.TEAM_SEED??438801)+i, phase=Number(i%48>=24);
  if(i%48===0)history=undefined;
  const fresh=play(seed,undefined,phase), carried=play(seed,history,phase);
  if(i%48===0)assert.deepEqual(fresh.stats,carried.stats);
  matches.push({seed,phase,fresh:fresh.stats,carried:carried.stats,profile:carried.team.data});
  history=carried.team;
}
for(const key of ['fresh','carried']){
  const sum=name=>matches.reduce((n,row)=>n+row[key][name],0);
  console.log(key,Object.fromEntries(['kills','base','lives','cleared','ticks','feedback','crossings','decisions'].map(name=>[name,sum(name)])));
  assert(sum('crossings')>0&&sum('feedback')>0);
}
console.log('changed trajectories',matches.filter(x=>JSON.stringify(x.fresh.roles)!==JSON.stringify(x.carried.roles)).length);
writeFileSync((process.env.SEASON_OUTPUT??'evidence/team-season')+(process.argv.includes('--stress')?'-stress':process.env.TEAM_SEED?'-holdout':'')+'.json',JSON.stringify(matches,null,2));
