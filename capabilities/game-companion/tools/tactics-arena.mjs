// Historical 0.23 experiment. Run from Pet. Disjoint development and evaluation cohorts. Same input schedule
// as team-season.mjs, even on a respawn. No rewards for surviving a timeout.
import {Companion} from './fixtures/v023/Adapter.ts';
import {createGame,stepGame,canMove} from '../../../../Games/games/tank-battle/rules/rules.ts';
import {Pilot} from './fixtures/v023/companion.ts';
import {writeFileSync,readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const final=process.argv.includes('--holdout'),first=final?53071931:18007001;
const old=final?JSON.parse(readFileSync('evidence/tactics-stable-v022-holdout.json')):null;
function wire(d){return [d.n,d.fast,d.slow,d.ms,d.recent,...d.lanes,...d.routes,...d.chains,...d.results].join(',')}
function play(seed,prior,phase,learn){
  const s=createGame(2,seed);
  const pet=new Companion('tank-v1',prior?.preference>=35?'press':'guard',new URLSearchParams(prior?{team:wire(prior.data)}:{}));
  if(!learn) pet.team.reward=()=>{};
  const pilot=new Pilot();
  const sequence=phase===0?[0,0,3,0,1,0,0,1]:[1,1,2,3,3,3,0,1];
  for(let t=0;t<3600 && s.phase==='playing';t++){
    const direction=sequence[Math.floor(t/48)%sequence.length],input={direction,fire:direction===0};
    const partner=pilot.before(s,input,pet,canMove);
    stepGame(s,[input,partner]);
    pilot.credit.finish(s,input,pet.team,stepGame);
  }
  return {team:pet.team,stats:{kills:s.killed,base:Number(s.baseAlive),lives:s.players[0].lives,pet:s.players[1].lives,
    cleared:Number(s.phase==='cleared'),ticks:s.tick,impact:pilot.credit.impact,results:pet.team.data.results}};
}
const matches=[],variants=['noReward','online'];
if(final)variants.unshift('old');
const prior={};
for(let i=0;i<(final?432:Number(process.env.N??48));i++){
  const seed=first+i,phase=Number(i%48>=24);
  const row={seed,phase};
  if(old){assert.equal(old[i].seed,seed);assert.equal(old[i].phase,phase);row.old=old[i].carried;}
  for(const key of variants.filter(v=>v!=='old')){
    const out=play(seed,i%48?prior[key]:undefined,phase,key!=='noReward');
    prior[key]=out.team;row[key]=out.stats;
  }
  matches.push(row);
}
for(const key of variants){
  const sum=f=>matches.reduce((n,r)=>n+f(r[key]),0);
  console.log(key,Object.fromEntries(['kills','base','lives','cleared','ticks'].map(k=>[k,sum(x=>x[k])])),
    [0,1].map(p=>matches.filter(r=>r.phase===p&&r[key].cleared).length));
  if(key!=='online')console.log('new wins/losses in discordant pairs',matches.filter(x=>!x[key].cleared&&x.online.cleared).length,matches.filter(x=>x[key].cleared&&!x.online.cleared).length);
}
console.log(Object.fromEntries(Object.keys(matches[0].online.impact).map(k=>[k,matches.reduce((n,r)=>n+r.online.impact[k],0)])));
writeFileSync('evidence/tactics-'+(final?'stable-holdout':'dev')+'.json',JSON.stringify(matches,null,2));
