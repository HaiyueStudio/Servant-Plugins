import {Companion} from '../../../../Games/games/shared/companion/Adapter.ts';
import {Pilot} from '../../../../Games/games/tank-battle/rules/companion.ts';
import {Companion as Previous} from './fixtures/v023/Adapter.ts';
import {Pilot as OldPilot} from './fixtures/v023/companion.ts';
import {createGame,stepGame,canMove} from '../../../../Games/games/tank-battle/rules/rules.ts';
import {writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const final=process.argv.includes('--holdout');
const first=final?4120301:18348001;
const games=final?288:Number(process.env.N??96);
function wire(d){return [d.n,d.fast,d.slow,d.ms,d.recent,...d.lanes,...d.routes,...d.chains,...d.results,...(d.values??[])].join(',')}
function play(seed,prior,phase,variant){
  const s=createGame(2,seed);
  const old=variant==='previous';
  const pet=new (old?Previous:Companion)('tank-v1',prior?.preference>=35?'press':'guard',new URLSearchParams(prior?{team:wire(prior.data)}:{}));
  const pilot=new (old?OldPilot:Pilot)();
  if(variant==='withoutVector')pet.team.learn=()=>{};
  const seq=phase===0?[0,0,3,0,1,0,0,1]:[1,1,2,3,3,3,0,1];
  let aliveTicks=0;
  for(let t=0;t<3600&&s.phase==='playing';t++){
    const direction=seq[Math.floor(t/48)%8],input={direction,fire:direction===0};
    const partner=pilot.before(s,input,pet,canMove);
    stepGame(s,[input,partner]);
    pilot.credit.finish(s,input,pet.team,stepGame);
    if(s.players[0].lives>0)aliveTicks++;
  }
  const lives=s.players[0].lives;
  return {team:pet.team,stats:{cleared:+(s.phase==='cleared'),survived:+(lives>0),base:+s.baseAlive,lives,
    both:+(lives>0&&s.baseAlive),kills:s.killed,ticks:s.tick,aliveTicks,review:pet.team.review}};
}
const variants=final?['previous','withoutVector','online']:(process.env.V??'previous,online').split(',');
const prior={},matches=[];
for(let i=0;i<games;i++){
  const row={seed:first+i,phase:+(i%48>=24)};
  for(const v of variants){
    const out=play(row.seed,i%48?prior[v]:undefined,row.phase,v);
    row[v]=out.stats;prior[v]=out.team;
  }
  matches.push(row);
}
for(const v of variants){
  const sum=k=>matches.reduce((n,r)=>n+r[v][k],0);
  console.log(v,JSON.stringify(Object.fromEntries(['cleared','survived','base','both','lives','kills','ticks','aliveTicks'].map(k=>[k,sum(k)]))));
}
if(variants.includes('online')){
  const total=matches.reduce((n,m)=>n+m.online.review.windows,0);
  console.log('delayed comparisons',total);assert(total>0);
}
writeFileSync('evidence/objectives-'+(final?'holdout':'dev')+'.json',JSON.stringify(matches));
