import assert from 'node:assert/strict';
import {setTimeout as delay} from 'node:timers/promises';
import {withFixture} from '../packages/plugin-sdk/session.mjs';

// The shipped QA fixture makes one legal opening move on the player's board.
await withFixture(process.argv[2],async call=>{
  let s=await call({op:'start',game:'path-v1',spec:'guard',command_id:1});
  const phases=[];
  let samples=0;
  while (s.open) {
    if (phases.at(-1)!==s.phase) {
      phases.push(s.phase);
      console.log('path-v1',s.phase);
    }
    if (s.playing) samples++;
    if (samples>0 && s.phase==='waiting') break;
    await delay(30);
    s=await call({op:'poll',frames:0});
  }
  assert(s.open && s.phase==='waiting' && samples>0,JSON.stringify(s));
  console.log('PASS game.entanglement-path human opening, AI response and handoff',samples,phases);
});
