import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {compile,randomFor} from './program.mjs';
import {compilePolicy} from '../../../../Games/games/shared/companion/Adapter.ts';
import {posterior} from './frontier.mjs';
const path=process.argv[2]||'dist/HaiyuePet-Search.exe';
const cache=new Map();
const load=code=>{
  if(!cache.has(code)){
    const bytes=execFileSync(path,['--game-wasm',code]);
    const mod=new WebAssembly.Module(bytes);
    assert.deepEqual(WebAssembly.Module.imports(mod),[]);
    cache.set(code,new WebAssembly.Instance(mod).exports);
  }
  return cache.get(code);
};
const rand=randomFor(78127);
const sample=pool=>pool[Math.floor(rand()*pool.length)];
const digits=(n,pool)=>Array.from({length:n},()=>sample(pool)).join('');
const formulas=['P1La8Mb2MAcA','P1GadXbM','P2BacQSd2MeRAZ351','P2La2Tg6QNbXA','P2GahXc9MRZ632'];
for(let i=0;i<24;i++){
  const schedule='Z'+sample('123456')+sample('23456789')+sample('0123');
  formulas.push('P2'+sample('BGL')+digits(2,'abcdef')+sample('ASMNXRT')+'Qh'+sample('ASMNXRT')+schedule);
}
let cases=0;
for(const code of formulas){
  const ref=compile(code);
  globalThis.petCompile=load;
  const native=compile(code);
  delete globalThis.petCompile;
  assert.equal(native.mode,ref.mode);
  for(let i=0;i<100;i++){
    const f=Array.from({length:8},()=>rand()*400-200);
    assert.equal(native.score(f),ref.score(f));
    assert.equal(native.expand(i%9,i%13+1,4),ref.expand(i%9,i%13+1,4));
    assert.equal(native.combine(f[0],f[1],.75),ref.combine(f[0],f[1],.75));cases++;
  }
}
for(let j=0;j<32;j++){
  const code='0'+digits(2,'123')+digits(4,'0123')+(j%2?'K'+digits(4,'01234567')+sample('123'):'');
  const native=load(code),ref=compilePolicy(code);
  for(let i=0;i<16;i++){
    assert.equal(native.choose(i),ref([1,2,4,8].map(k=>!!(k&i))),code);
    cases++;
  }
}
// Exhaust all assignments of small disconnected constraints, including
// unconstrained cells, and compare the global marginals.
for(let t=0;t<200;t++){
  const cells=Array(9).fill(-1),links=cells.map(()=>[]);
  const actual=Math.floor(rand()*512);
  const pop=n=>n.toString(2).split('1').length-1;
  for(let r=0;r<4;r++){
    const row=Array.from({length:4},(_,i)=>i+4*(r%2)).filter(()=>rand()<.6);
    links.push(row);cells.push(row.filter(i=>actual&(1<<i)).length);
  }
  const p=posterior(cells,links,pop(actual));let count=0;
  const hits=Array(9).fill(0);
  for(let mask=0;mask<512;mask++){
    if(pop(mask)!==pop(actual)||links.some((row,i)=>i>=9&&row.filter(k=>mask&(1<<k)).length!==cells[i]))continue;
    count++;
    hits.forEach((_,i)=>hits[i]+=Number(!!(mask&(1<<i))));
  }
  assert(hits.every((v,i)=>Math.abs(v/count-p[i])<1e-12));
}
assert.equal(posterior([-1,-1,1],[[],[],[0,1]],1,0),undefined);
console.log('PASS',cache.size,'modules,',cases,'reference comparisons, 200 exhaustive posterior checks');

