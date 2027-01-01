// Independent validation of every elimination, not just the final score.
// The generator's answer stays in this test harness, never in the tutor.
import assert from 'node:assert/strict';
import {generateSudokuPuzzle} from '../../../../Games/games/sudoku/rules/rules.ts';
import {lesson,verify} from '../../../../Games/games/sudoku/rules/logic.ts';
const stats={games:0,byLogic:0,fallbacks:0,placements:0,eliminations:0,techniques:{}};
let seed=0;
const rng=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/2**32);
const add=key=>stats.techniques[key]=(stats.techniques[key]??0)+1;
for(let i=0;i<300;i++){
  const {puzzle,solution}=generateSudokuPuzzle('hard',rng);
  const b=puzzle.flat(),ans=solution.flat();
  let local=true;
  for(let j=0;j<81&&b.includes(0);j++){
    const snapshot=b.slice();
    let step=lesson(b);
    assert.deepEqual(snapshot,b);
    for(const proof of step.proof){
      add(proof.title);
      assert.ok(proof.removed.length);
      for(const [index,mask] of proof.removed){
        assert.equal(b[index],0);
        assert.equal(mask & (1<<(ans[index]-1)),0,JSON.stringify({i,b,proof}));
        stats.eliminations++;
      }
    }
    if(step.kind==='stuck'){
      step=verify(b);
      local=false;
      stats.fallbacks++;
    }
    assert.equal(step.kind,'move',JSON.stringify({i,b,step}));
    assert.equal(b[step.cell],0);
    assert.equal(step.digit,ans[step.cell]);
    add(step.title);
    b[step.cell]=step.digit;
    stats.placements++;
  }
  assert.deepEqual(b,ans);
  stats.byLogic+=Number(local);
  stats.games++;
}
console.log(JSON.stringify(stats,null,2));
