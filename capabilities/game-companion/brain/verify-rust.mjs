// Contract regressions. Native tests cover the compiler, wasmi and real WebView2.
import assert from 'node:assert/strict';
import { games } from './search.mjs';
import { randomFor } from './program.mjs';
import { rustMove, rustTrial } from './rust.mjs';
import { port as merge } from '../../../../Games/games/2048/rules/port.mjs';
import { port as crate } from '../../../../Games/games/sokoban-3d/rules/port.mjs';

const code='R'+'0'.repeat(64), prior='R'+'1'.repeat(64);
let reply, received;
globalThis.XMLHttpRequest=class {
  open(method,url,async){
    assert.equal(method,'POST');
    assert.ok(url.endsWith('/'+code)||url.endsWith('/'+prior));
    assert.equal(async,false);
  }
  send(text){
    received=JSON.parse(text);
    assert.ok(received.every(Number.isInteger));
    assert.ok(received.length<=16384);
    this.responseText=JSON.stringify(typeof reply==='function'?reply(received):reply);
    this.status=200;
  }
};
function move(game,state,result,api){
  reply=result;
  return rustMove({game,state,code,token:17},api).moves;
}
const gems=games.get('gems-v1').start(randomFor(333));
gems.grid[0][0]={color:null,special:'rainbow'};
assert.equal(move('gems-v1',gems,[0]).length,1);
assert.deepEqual(received.slice(1,3),[-1,2]);
assert.equal(received.length,129+7*received[0]);
const blocks=games.get('blocks-v1').start(randomFor(1));
assert.equal(move('blocks-v1',blocks,[0]).length,1);
assert.equal(received.length,3+204*received[0]);
assert.throws(()=>move('blocks-v1',blocks,[999]));
const mine={cells:[0,-1,-1],links:[[1],[0,2],[1]],mines:1};
for(const id of ['mine-v1','globe-v1']){
  assert.deepEqual(move(id,mine,[1]),['o1']);
  assert.deepEqual(received,[3,1,0,-1,-1,1,1,2,0,2,1,1]);
  assert.throws(()=>move(id,mine,[0]));
  assert.deepEqual(move(id,mine,[5]),['f2']);
}
const grid=Array.from({length:9},(_,r)=>Array.from({length:9},(_,c)=>(r*3+Math.floor(r/3)+c)%9+1));
grid[0][0]=0;
assert.deepEqual(move('sudoku-v1',{grid},[1]),['001']);
assert.throws(()=>move('sudoku-v1',{grid},[2]));
const view={grid:[[0,1,0]],actor:0,goals:[2]};
assert.deepEqual(move('crate-v1',view,[2],crate),['right']);
assert.throws(()=>move('crate-v1',view,[0],crate));
const board=merge.start(randomFor(44));
assert.throws(()=>move('merge-v1',board,[4],merge));
reply=s=>[s.slice(-4).indexOf(1)];
const t=rustTrial({game:'merge-v1',previous:prior,rust:code,round:5},merge);
assert.deepEqual(t.test[0],t.test[1]);
assert.deepEqual(t.test[1],t.test[2]);
assert.deepEqual(t.train[0],t.train[1]);
assert.equal(t.safe,true);
console.log('PASS seven planner interfaces, legality, rainbow, Rust vs Rust, paired replays');
