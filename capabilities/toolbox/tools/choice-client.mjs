// Receives only synthetic credentials from choices.py via stdin.
import {withToolbox} from '@servant/plugin-sdk/tools';
import assert from 'node:assert/strict';

let line='';
for await (const chunk of process.stdin) line+=chunk;
const {executable,sha256,scope,check,select}=JSON.parse(line);
const allow=['window.check','window.select'];
await withToolbox({executable,sha256,scope,allow}, async ({tools,call})=>{
  assert.deepEqual(tools.map(t=>t.id).sort(),allow);
  for(const tool of tools){
    assert.equal(tool.effect,'interact');
    assert.equal(tool.oneUseTicket,true);
    assert.equal(tool.cancel,'none');
    assert.deepEqual(tool.inputSchema.required,['ticket']);
    assert.equal(tool.inputSchema.additionalProperties,false);
  }
  await assert.rejects(call('window.invoke',{ticket:check}),{code:'forbidden'});
  await assert.rejects(call('window.check',{ticket:check},{signal:AbortSignal.abort()}),{name:'AbortError'});
  const first=await call('window.check',{ticket:check});
  assert.deepEqual(first.data,{verified:true,changed:true,submitted:false});
  assert.ok(!first.message.includes('提醒'));
  await assert.rejects(call('window.select',{ticket:select}),{code:'unverified'});
  await assert.rejects(call('window.select',{ticket:select}),{code:'tool_error'});
});
console.log('PASS Node SDK choice scopes, schema, pre-cancel, verified state and unverified outcome');
