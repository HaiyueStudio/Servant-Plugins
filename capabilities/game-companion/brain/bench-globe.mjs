import {episode} from './mines.mjs';
import {execFileSync} from 'node:child_process';
const count=Number(process.argv[2]||1000), start=Number(process.argv[3]||54000001);
const path=process.argv[4]||'dist/HaiyuePet-Search.exe';
const seeds=Array.from({length:count},(_,i)=>process.argv.includes('--spread')?(start+Math.imul(i,2654435761))>>>0:start+i);
const results=[];
for(const [code,exact] of [['W1D0000',false],['W1DSHS0143',false],['W1D0000',true],['W1DSHS0143',true],['W1DSH0200',true],['W1DSSH4760',true]]){
  const bytes=execFileSync(path,['--mine-wasm',code]);
  const p=(await WebAssembly.instantiate(bytes)).instance.exports;
  let won=0,safe=0,early=0,near=0;
  const t=performance.now();
  for(let i=0;i<count;i++){
    const e=episode(true,seeds[i],p,exact);
    safe+=e.row[1];won+=e.row[2];early+=Number(e.row[1]<10);near+=Number(e.row[1]>=100);
  }
  results.push({count,start,spread:process.argv.includes('--spread'),code,exact,won,safe,early,near,ms:Math.round(performance.now()-t)});
  console.log(JSON.stringify(results.at(-1)));
}
if(count>=1000&&results[2].won<=results[0].won)throw Error('Globe win-rate regression');
