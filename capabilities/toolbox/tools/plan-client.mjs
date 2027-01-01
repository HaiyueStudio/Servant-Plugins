// Only the synthetic fixture issues these credentials, via stdin.
import {withToolbox} from '@servant/plugin-sdk/tools';
import assert from 'node:assert/strict';

let line='';
for await (const chunk of process.stdin) line+=chunk;
const {executable,sha256,scope,plan}=JSON.parse(line);
await withToolbox({executable,sha256,scope,allow:['window.plan']}, async ({tools,call})=>{
  assert.deepEqual(tools.map(t=>t.id),['window.plan']);
  assert.equal(tools[0].cancel,'none');
  const input={ticket:plan};
  await assert.rejects(call('window.check',input),{code:'forbidden'});
  await assert.rejects(call('window.plan',input,{signal:AbortSignal.abort()}),{name:'AbortError'});
  await assert.rejects(call('window.plan',input),error=>{
    assert.equal(error.code,'unverified');
    assert.ok(Object.isFrozen(error.progress));
    assert.deepEqual(error.progress,{total:3,conflict:1,completed:1,attempted:2,unstarted:1});
    assert.ok(!error.message.includes('姓名')&&!error.message.includes('小鲸'));
    return true;
  });
  await assert.rejects(call('window.plan',input),{code:'tool_error'});
});
console.log('PASS Node SDK immutable partial progress, pre-cancel and no replay');
