// Only the isolated test installation provides its own reference digest.
import {withToolbox} from '@servant/plugin-sdk/tools';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';

const executable=process.argv[2];
const sha256=createHash('sha256').update(readFileSync(executable)).digest('hex');
const config={executable,sha256,scope:'maple/sdk',allow:['text.unique','text.tasks','office.document']};
await assert.rejects(withToolbox({...config,sha256:'0'.repeat(64)},()=>{}), {code:'integrity'});
let stale;
const output=await withToolbox(config, async ({tools,call})=>{
  assert.deepEqual(tools.map(t=>t.id).sort(),[...config.allow].sort());
  stale=call;
  tools.push({id:'window.invoke'});
  await assert.rejects(call('window.invoke',{ticket:'fake'}),{code:'forbidden'});
  await assert.rejects(call('text.tasks',{text:'not sent'},{signal:AbortSignal.abort()}),{name:'AbortError'});
  await assert.rejects(call('text.tasks',{text:'x'.repeat(65536)}), {code:'size'});
  const job=call('text.tasks',{text:'- [ ] 复查预算\n- [x] 完成排版\n- [ ] 复查预算'});
  await assert.rejects(call('text.unique',{text:'overlap'}),{code:'busy'});
  const tasks=await job;
  const lines=await call('text.unique',{text:tasks.data.text});
  assert.equal(lines.data.text,'- [ ] 复查预算');
  return call('office.document',{title:'工作清单',body:lines.data.text});
});
await withToolbox({...config,allow:['office.recent','office.locate']},async ({call})=>{
  const recent=await call('office.recent',{format:'docx',page:1});
  const [entry]=recent.data.items;
  assert.equal(entry.format,'docx');
  assert(!entry.path);
  const located=await call('office.locate',{id:entry.id});
  assert.equal(located.data.path,output.data.path);
  await assert.rejects(call('office.handoff',{id:entry.id}),{code:'forbidden'});
});
assert.equal(output.data.format,'docx');
assert.equal(output.data.bytes,readFileSync(output.data.path).length);
await assert.rejects(stale('text.tasks',{text:'stale'}),{code:'closed'});
console.log('PASS Node SDK integrity, scoped discovery, abort, busy, result chaining and disposal');

// Explicitly review the two IDs in this test. A listing grant alone cannot
// cause copying, and the bundle grant cannot enumerate or transfer files.
const reviewed=await withToolbox({...config,allow:['office.recent','office.document']},async ({call})=>{
  await call('office.document',{title:'值班表',body:'测试副本'});
  const items=(await call('office.recent',{format:'docx'})).data.items;
  assert.equal(items.length,2);
  const ids=items.map(item=>item.id);
  await assert.rejects(call('office.bundle',{ids}),{code:'forbidden'});
  return ids;
});
const bundle=await withToolbox({...config,allow:['office.bundle']},async ({tools,call})=>{
  assert.equal(tools.length,1);
  assert.equal(tools[0].inputSchema.properties.ids.maxItems,8);
  await assert.rejects(call('office.recent',{format:'docx'}),{code:'forbidden'});
  return (await call('office.bundle',{ids:reviewed})).data;
});
assert.equal(bundle.format,'zip');
assert.match(bundle.id,/^z[0-9a-f]{10}$/);
const receipt=await withToolbox({...config,allow:['office.locate']},async ({call})=>{
  return (await call('office.locate',{id:bundle.id})).data;
});
assert.deepEqual(receipt.items.map(entry=>entry.id),reviewed);
assert.equal(receipt.sha256.toLowerCase(),createHash('sha256').update(readFileSync(bundle.path)).digest('hex'));
console.log('PASS Node SDK ordered bundle, permission separation and verified member list');
