// Run only with pairing.py's transient, local synthetic profile.
import assert from 'node:assert/strict';
import {ListRootsRequestSchema} from '@modelcontextprotocol/sdk/types.js';
import {Client} from '@modelcontextprotocol/sdk/client/index.js';
import {StdioClientTransport} from '@modelcontextprotocol/sdk/client/stdio.js';

let raw = '';
for await (const chunk of process.stdin) raw += chunk;
const options = JSON.parse(raw);
const client = new Client({name: 'servant-qa', version: '1.0.0'}, {capabilities:{roots:{listChanged:true}}});
let roots = [];
let checks = 0;
client.setRequestHandler(ListRootsRequestSchema, async () => {
  checks++;
  return {roots};
});
const transport = new StdioClientTransport(options);
async function tool(name, args) {
  const result = await client.callTool({name, arguments: args});
  return JSON.parse(result.content[0].text);
}
async function probe(bound){
  const {check, checkUntil, ...permissions} = await tool('servant_probe', {});
  assert.deepEqual(permissions,{ok:true,rootChecked:bound,canSend:true,canFetch:true});
  assert.match(check,/^P-[0-9A-F]{10}$/);
  assert.ok(Math.abs(checkUntil - Date.now()/1000 - 120)<3);
}
try {
  await client.connect(transport);
  const {tools} = await client.listTools();
  assert.deepEqual(tools.map(t => t.name).sort(), ['servant_ack', 'servant_next', 'servant_probe', 'servant_send', 'servant_status']);
  if (process.argv.includes('--bound')) {
    const expected = {uri:'file:///D:/Fixtures/Synthetic%20Studio'};
    const other = {uri:'file:///D:/Fixtures/Other'};
    for (const candidates of [[],[other],[other,expected],[{uri:expected.uri+'/Nested'}]]) {
      roots = candidates;
      await assert.rejects(tool('servant_send', {text:'root mismatch'}));
    }
    roots=[other];
    await assert.rejects(tool('servant_probe', {}));
    roots=[expected];
    await probe(true);
    await tool('servant_send', {text:'bound OK'});
    roots=[other];
    await assert.rejects(tool('servant_next', {}));
    assert.equal(checks,8);
    console.log('PASS MCP SDK workspace checks per operation, switched, empty and ambiguous roots rejected');
  } else {
    await probe(false);
    await assert.rejects(tool('servant_probe',{project:'other'}));
    const {message} = await tool('servant_next', {});
    assert.equal(message.body, '来自本机测试宿主');
    assert.equal((await tool('servant_ack', {id: message.id})).ack, true);
    assert.equal((await tool('servant_next', {})).message, null);
    await assert.rejects(tool('servant_send', {text:'denied', project:'elsewhere'}));
    await assert.rejects(tool('servant_manage', {op:'list'}));
    assert.equal(tools.find(t=>t.name==='servant_send').inputSchema.properties.replyTo.minimum, 1);
    const sent = await tool('servant_send', {text:'MCP synthetic reply',replyTo:message.id});
    assert.ok(sent.queued > 0);
    assert.equal((await tool('servant_status', {id:sent.queued})).status, 'queued');
    console.log('PASS MCP SDK stdio handshake, bounded tool discovery, delivery and acknowledgement');
  }
} finally {
  await client.close();
}
