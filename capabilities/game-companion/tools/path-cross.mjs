// Follow both append-only research logs. No policy here can influence training.
import {registerHooks} from 'node:module';
import {readFileSync,appendFileSync,existsSync} from 'node:fs';
import {join} from 'node:path';
import {setTimeout as sleep} from 'node:timers/promises';
import assert from 'node:assert/strict';
const hook=registerHooks({resolve(s,c,n){return n(/^\.{1,2}\//.test(s)&&!/\.[a-z0-9]+$/i.test(s)?s+'.ts':s,c);}});
const {compilePolicy}=await import('../../../../Games/games/shared/companion/Adapter.ts');
const {pathLevel}=await import('../../../../Games/games/entanglement-path/game/Arena.ts');
const {pathChoice}=await import('../../../../Games/games/entanglement-path/game/Partner.ts');
const {VersusMatch}=await import('../../../../Games/games/entanglement-path/game/VersusRules.ts');
hook.deregister();
const root=process.argv[2]??'evidence/evolution';
const total=Number(process.argv[3]??541);
assert(Number.isInteger(total)&&total>0&&total<=541);
const confirmation=process.argv.includes('--confirm');
const file=join(root,confirmation?'cross-confirmed.jsonl':'cross.jsonl');
const load=path=>readFileSync(path,'utf8').split('\n').slice(0,-1).map(v=>JSON.parse(v));
const prior=existsSync(file)?load(file):[];
const maps=[pathLevel(3),pathLevel(4)];
function game(level,seed,opponent,policy,style,mode){
  const m=new VersusMatch(level,seed,mode);
  while(!m.winner){
    assert(m.moves.length<level.cells.length*2);
    if(m.turn==='human'){
      const view={turn:'machine',machine:m.human,level,mode,winner:null};
      m.play('human',pathChoice(view,'guard',()=>opponent));
    }else m.play('machine',pathChoice(m,style,policy));
  }
  return m.winner==='machine'?2:m.winner==='draw'?1:0;
}
let last=Date.now();
for(let i=prior.length;i<total;){
  const [a,b]=(confirmation?['v0150','confirmed']:['v0141','v0150']).map(key=>load(join(root,key+'-9h.jsonl')));
  const end=Math.min(a.length,b.length,total);
  if(i>=end){assert(Date.now()-last<15*60000,'source stalled');await sleep(15000);continue;}
  for(;i<end;i++){
    const round=i+1;assert.equal(a[i].trial.round,round);assert.equal(b[i].trial.round,round);
    const codes=[a[i].active,b[i].active],results={};
    for(const code of new Set(['',...codes])){
      const record=results[code||'builtin']={};
      for(const opponent of [1,2,3])for(const mode of ['shared','race']){
        const hits=record[opponent+'/'+mode]=[0,0,0];
        for(const style of ['guard','press'])for(const level of maps)for(let j=0;j<4;j++){
          const seed=2000000000+round*16+j;
          hits[2-game(level,seed,opponent,compilePolicy(code),style,mode)]++;
        }
        assert.equal(hits.reduce((x,y)=>x+y),16);
      }
    }
    appendFileSync(file,JSON.stringify({round,codes,results})+'\n');
    last=Date.now();
    if(round===1||round%100===0||round===total)console.log(round,codes);
  }
}
