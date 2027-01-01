// This adapter owns legality, random draws and scoring. No JS, seeds or
// hidden board data cross the interface. Lab and live share the same calls.
import { randomFor, compile, route, bestAction } from './program.mjs';
import { trial, accepted } from './lab.mjs';
import { games, defaults, program, solve } from './search.mjs';
import { play, safe } from './evolve.mjs';
import { episode as mine } from './mines.mjs';

function call(code,input) {
  const r = new XMLHttpRequest();
  r.open('POST','https://arcade.localhost/rust/'+code,false);
  r.send(JSON.stringify(input));
  if(r.status!==200) throw Error('Rust runtime unavailable');
  const out=JSON.parse(r.responseText);
  if(!Array.isArray(out)) throw Error(out.error);
  return out;
}
function one(code,input,n) {
  const out=call(code,input);
  if(out.length!==1||out[0]<0||out[0]>=n)
    throw Error('Expected one index in [0,'+n+'), got '+out.slice(0,4));
  return out[0];
}
function clearMine(code,{cells,links,mines}) {
  const n=cells.length;
  if(!cells.includes(-1)) return;
  if(cells.every(x=>x===-1)) return n===81?'o40':'o0';
  const input=[n,mines,...cells];
  for(const near of links)input.push(near.length,...near);
  const k=one(code,input,2*n);
  if(cells[k%n]!==-1)throw Error('Mine move targets a known cell '+k%n);
  return (k>=n?'f':'o')+k%n;
}
function puzzle(api,code,{grid}) {
  const board=grid.map(r=>r.slice());
  const result=call(code,board.flat());
  const moves=[];
  for(const k of result) {
    const i=Math.floor(k/10),r=Math.floor(i/9),c=i%9,d=k%10;
    if(i<0||i>=81||!d||!api.allows(board,r,c,d))throw Error('Illegal Sudoku move '+k+' after '+moves.length+' moves');
    board[r][c]=d;
    moves.push(''+r+c+d);
  }
  if(board.flat().some(x=>!x))throw Error('Incomplete Sudoku, empty cells '+board.flat().filter(x=>!x).length);
  return moves;
}
function pick(api,code,state) {
  const options=api.actions(state);
  if(!options.length)return;
  const input=[options.length];
  if(api.rules.id==='gems-v1'){
    for(const c of state.grid.flat())input.push(c.color??-1,['normal','bomb','rainbow','super-bomb'].indexOf(c.special));
    for(const e of options)input.push(...Array.from(e.action,Number),e.plan.clear.size,e.plan.spawns?.length??0,+e.special);
  }else{
    input.push('IJLOSTZ'.indexOf(state.current.kind),'IJLOSTZ'.indexOf(state.next));
    for(const e of options)input.push(e.lines,e.score,+e.lost,e.landing,...e.grid.flat().map(x=>+(x!==null)));
  }
  return options[one(code,input,options.length)];
}
function slide(api,code,state) {
  const moves=api.rules.actions.filter(a=>api.preview(state,a));
  if(!moves.length)return;
  const input=[state.grid[0].length,state.grid.length,...state.grid.flat(),...api.rules.actions.map(a=>+moves.includes(a))];
  const index=one(code,input,4), action=api.rules.actions[index];
  if(!moves.includes(action))throw Error('Illegal direction '+index+' on '+input.join(','));
  return action;
}
function push(api,code,state) {
  const model=api.bind(state);
  let p=model.unpack(state);
  const result=call(code,[state.grid[0].length,state.grid.length,state.actor,...state.grid.flat(),...state.goals]);
  const moves=[];
  for(const k of result){
    const action=api.rules.actions[k];
    p=model.preview(p,action);
    if(!p)throw Error('Blocked push at step '+moves.length);
    moves.push(action);
    if(model.won(p))return moves;
  }
  // An unsolved level has zero utility; don't enqueue an endless partial path.
  return [];
}
export function rustMove({game,state,token,code},api){
  let moves;
  if(game==='merge-v1') moves=[slide(api,code,state)];
  else if(game==='crate-v1')moves=push(api,code,state);
  else if(game==='sudoku-v1')moves=puzzle(games.get(game),code,state);
  else if(games.has(game))moves=[pick(games.get(game),code,state)?.action];
  else moves=[clearMine(code,state)];
  return {token,program:code,moves:moves.filter(Boolean)};
}

function compare2048(api,seed,code){
  const random=randomFor(seed), p=code.startsWith('R')?null:compile(code);
  let state=api.start(random),points=0,steps=0;
  for(;steps<136&&!api.won(state);steps++){
    const a=p?bestAction(api,state,p):slide(api,code,state);
    if(!a)break;
    const edge=api.preview(state,a);
    state=api.spawn(edge.state,random);
    points+=edge.gain;
  }
  const peak=Math.max(...state.grid.flat());
  return {metrics:[points+peak*3,peak,+api.won(state)],faults:[136-steps,peak,points,0]};
}
export function rustTrial({game,previous='',round,rust,levels},port){
  const api=port||games.get(game),globe=game==='globe-v1';
  let base=previous||defaults[game]||'W1D0000';
  if(!previous&&port){
    const preview=trial(api,{game,round:1},levels);
    base=accepted(preview)?preview.code:'P1Ga';
  }
  function run(code,i,validation){
    const isRust=code.startsWith('R'), seed=round*1009+i+(validation?101:0);
    if(game==='merge-v1') return compare2048(api,seed,code);
    if(game==='crate-v1'){
      const state=api.start(levels[2*i+Number(validation)].map);
      const moves=isRust?push(api,code,state):route(api,state,compile(code),30000).moves;
      const won=Number(moves.length>0);
      return {metrics:[won?10000-moves.length:0,won,won],faults:[1-won,moves.length,0,0]};
    }
    if(game==='sudoku-v1'){
      const state=api.start(randomFor(seed));
      const won=Number(isRust?puzzle(api,code,state).length>0:solve(state,program(code),3200).solved);
      return {metrics:[won,won,won],faults:[1-won,0,0,0]};
    }
    if(api){
      const p=isRust?{pick:state=>pick(api,code,state)}:program(code);
      return play(api,{start:api.start(randomFor(seed)),seed},p,true);
    }
    const p=isRust?s=>clearMine(code,s):self.petCompile(code);
    const e=mine(globe,seed+(globe?19000013:10007),p);
    return {metrics:e.row,faults:[0,1,2,3].map(k=>k===e.cause?e.loss:0)};
  }
  const batch=(code,n,validation)=>Array.from({length:n},(_,i)=>run(code,i,validation));
  const trainN=globe?32:10, testN=globe?262:10;
  const train=[base,rust].map(c=>batch(c,trainN,false));
  const test=[base,rust,rust].map(c=>batch(c,testN,true).map(r=>r.metrics));
  const preserved=(a,b)=>game==='merge-v1'?a.every((r,i)=>r[2]<=b[i][2]):safe(a,b);
  const wins=rows=>rows.reduce((n,r)=>n+r[2],0);
  const n=globe?6:10;
  const targets=test.map(rows=>rows.slice(0,n));
  const primary=rows=>rows.reduce((s,r)=>s+r[1],0);
  const audit=globe?test.map(rows=>wins(rows.slice(6))):undefined;
  const retained=preserved(targets[0],targets[1]);
  const reason=JSON.stringify(test[1])!==JSON.stringify(test[2])?'重放指标不一致'
    :targets[0].some((r,i)=>r[2]>targets[1][i][2])?'丢失原有胜局或提前结束'
    :!retained?'关键指标下降 '+primary(targets[0])+' → '+primary(targets[1])
    :globe&&audit[1]<=audit[0]?'256局复核通过数未提高 '+audit[0]+' → '+audit[1]
    :game==='crate-v1'&&!preserved(...train.map(rows=>rows.map(r=>r.metrics)))?'丢失已解关卡':'';
  const good=!reason;
  const faults=train[1].reduce((a,r)=>a.map((x,i)=>x+r.faults[i]),[0,0,0,0]);
  return {game,previous,round,code:rust,safe:good,reason,faults,audit,
    train:train.map(rows=>rows.map(r=>r.metrics[0]+(globe?4000*r.metrics[2]:0))),
    test:test.map(rows=>rows.map(r=>r[0]))};
}
