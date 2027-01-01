// Full matches on real rules, plus puzzle runs with the visible-clue planner.
// Resolution mirrors the game's own Node tests. No WebView or private APIs.
import {registerHooks} from 'node:module';
import assert from 'node:assert/strict';
import {writeFileSync} from 'node:fs';
import {Companion} from '../../../../Games/games/shared/companion/Adapter.ts';
const hook=registerHooks({resolve(s,c,next){
  return next(/\/(frontline-fps|session|ink-twin)\//.test(c.parentURL??'')&&s.startsWith('.')&&!/\.[a-z]+$/i.test(s)?s+'.ts':s,c);
}});
const {createMatch,tick,STEP,botCommand}=await import('../../../../Games/games/frontline-fps/rules/model.ts');
const {Support}=await import('../../../../Games/games/frontline-fps/rules/companion.ts');
const {Squad}=await import('../../../../Games/games/frontline-fps/rules/squad.ts');
const {humanEffort}=await import('../../../../Games/games/frontline-fps/rules/scene.ts');
const {createPuzzle,newGame,move}=await import('../../../../Games/games/ink-twin/rules/model.ts');
const {livePlan,boardView}=await import('../../../../Games/games/ink-twin/rules/companion.ts');
const {InkSquad}=await import('../../../../Games/games/ink-twin/rules/squad.ts');
hook.deregister();
function start(id,prev){
  const d=prev?.team.data;
  const team=d?[d.n,d.fast,d.slow,d.ms,d.recent,...d.lanes,...d.routes,...d.chains,...d.results,...d.values].join(','):'';
  return new Companion(id,prev?.team.preference>=35?'press':'guard',new URLSearchParams({team}));
}
const ink=[];
let prev;
for(let i=0;i<60;i++){
  const difficulty=['easy','medium','hard'][i%3],seed=i<30?73913+i:921730+i-30;
  const p=start('ink-v1',prev),brain=new InkSquad();
  const puzzle=createPuzzle(difficulty,seed);
  Object.defineProperty(puzzle,'solution',{get(){throw Error('hidden answer')}});
  let s=newGame(puzzle);
  const plan=livePlan(boardView(s),p.style);
  if(!plan){ink.push({difficulty,seed,won:false});continue;}
  for(let t=0;t<500&&!s.won;t++){
    brain.decide(s,p);
    const color=t%2?'black':'white';
    const step=plan[color][s.paths[color].length];
    if(step===undefined)continue;
    const out=move(s,color,step);assert.equal(out.kind,'moved');s=out.state;
    if(color==='black'){p.observe(.2,i%2 ? .8 : .3);brain.feedback(s,p,'move');}
    else if(s.won)brain.feedback(s,p,'finish');
  }
  assert(s.won);ink.push({difficulty,seed,won:s.won,review:p.team.review});prev=p;
}
console.log('ink solved',ink.filter(x=>x.won).length,'/',ink.length);
const fps=[],prior={};
for(let i=0;i<Number(process.env.PAIRS??32);i++){
  const seed=592311+i;
  const row={seed};
  for(const version of ['baseline','online']){
    const m=createMatch('ice-arena',seed,2);
    m.phase='playing';m.fighters[1].controller='external';
    const bot=new Support(),brain=new Squad(),pet=start('fps-v1',prior[version]);
    // Both teams use normal information constraints. 1P is driven by the
    // game's built-in agent so its commands respond to each evolving match.
    for(let t=0;t<18010&&m.phase==='playing';t++){
      const user=m.fighters[0],ally=m.fighters[1];
      const human=user.alive?botCommand(m,user,STEP):{};
      const inputs=new Map([[0,human]]);
      if(user.alive&&ally.alive&&pet.observe(STEP,humanEffort(human)))bot.reset();
      inputs.set(1,version==='online'?brain.before(m,pet,inputs,bot):bot.decide(m,pet.style));
      tick(m,inputs);
      if(version==='online')brain.after(m,pet);
    }
    assert.equal(m.phase,'finished');
    row[version]={scores:m.scores,won:+(m.winner===0),deaths:m.fighters[0].deaths,seconds:m.time,review:pet.team.review};
    prior[version]=pet;
  }
  fps.push(row);
}
for(const key of ['baseline','online']){
 const sum=f=>fps.reduce((n,r)=>n+f(r[key]),0);
 console.log(key,fps.length,'wins',sum(x=>x.won),'deaths',sum(x=>x.deaths),'seconds',sum(x=>x.seconds),'comparisons',sum(x=>x.review.windows));
}
writeFileSync('evidence/objectives-bench.json',JSON.stringify({ink,fps},null,2));
