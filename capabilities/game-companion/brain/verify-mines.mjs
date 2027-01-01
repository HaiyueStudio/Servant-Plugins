import {execFileSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {mineWorker,decide} from './mines.mjs';
const load=async code=>{
  const bytes=execFileSync(process.argv[2]||'target/release/haiyue-pet.exe',['--mine-wasm',code]);
  const {module,instance}=await WebAssembly.instantiate(bytes);
  assert.deepEqual(WebAssembly.Module.imports(module),[]);
  return instance;
};
const solver=(await load('W1DHS2141')).exports;
const links=[[1],[0,2],[1]];
assert.equal(decide(solver,{links,cells:[1,-1,-1],mines:1}),'f1');
assert.equal(decide(solver,{links,cells:[0,-1,-1],mines:1}),'o1');
assert.equal(decide(solver,{links,cells:[0,-2,-1],mines:1}),undefined);
// a+b+c=2, c+d=1, b+d=1. Assuming a mine leaves an odd cycle.
// Only the second split proves that a must be safe. The immediate estimator
// instead selects d, which has lower local risk.
const graph={links:[[4],[4,6],[4,5],[5,6],[0,1,2],[2,3],[1,3]],cells:[-1,-1,-1,-1,2,1,1],mines:2};
assert.equal(decide((await load('W1DH0000')).exports,graph),'o3');
assert.equal(decide((await load('W1DH0005')).exports,graph),'o0');
let transfer;
for(const game of ['mine-v1','globe-v1','mine-v1']){
  let passed=false;
  for(let round=1;round<=12&&!passed;round++){
    const t=await mineWorker({game,round,transfer},load);
    const e=t.evolution;
    assert.equal(e.transfer,transfer);
    assert.deepEqual(e.new,e.repeat);
    const primary=rows=>rows.reduce((a,r)=>a+r[1],0);
    passed=t.score>=t.initial && t.after>t.before && primary(e.new)>=primary(e.old)
      && e.old.every((r,i)=>r[2]<=e.new[i][2]);
    if(game==='globe-v1'){
      const [a,b,c]=e.cohort;
      const wins=w=>w.reduce((n,v)=>n+v.toString(2).split('1').length-1,0);
      assert.deepEqual(b,c);passed=passed&&wins(b)>=wins(a);
      console.log('cohort',wins(a),wins(b));
    }
    console.log({game,round,transfer,code:t.code,train:[t.initial,t.score],safe:[primary(e.old),primary(e.new)],passed});
    if(passed) transfer=t.code;
  }
  assert(passed);
}
