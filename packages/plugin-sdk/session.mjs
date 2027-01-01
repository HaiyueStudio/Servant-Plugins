// Integration driver for a locally audited, stdio-based game.session/v1 service.
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';

export async function withFixture(dir, test) {
  const manifest=JSON.parse(readFileSync(join(dir,'plugin.json')));
  const session=manifest.provides.find(p=>p.name==='game.session' && p.major===1);
  assert(session && manifest.id==='haiyue.partner' && manifest.entry==='game-partner.exe');
  const child=spawn(join(dir,manifest.entry),['--stdio','--buddy-test'],{stdio:['pipe','pipe','inherit']});
  const timer=setTimeout(()=>child.kill(),45000);
  const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]();
  let next=0;
  async function request(method,params) {
    const id=String(++next);
    child.stdin.write(JSON.stringify({jsonrpc:'2.0',id,method,params})+'\n');
    const line=await lines.next();
    assert(!line.done && Buffer.byteLength(line.value)<256*1024,'No valid reply');
    const reply=JSON.parse(line.value);
    assert.equal(reply.jsonrpc,'2.0');
    assert.equal(reply.id,id);
    if (reply.error) throw new Error(reply.error.message);
    return reply.result;
  }
  try {
    await request('initialize',{protocol:1,instance:'sdk-qa',mode:'live',grants:manifest.permissions});
    await test(params=>request(session.method,{session:'sdk-qa',...params}));
    await request('shutdown',{});
  } finally {
    clearTimeout(timer);
    child.stdin.end();
    if (child.exitCode===null) child.kill();
  }
}
