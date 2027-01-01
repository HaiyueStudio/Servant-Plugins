// Developer CLI. Run only with a trusted test program. No registry or account access.
import assert from 'node:assert/strict';
import {spawn,spawnSync} from 'node:child_process';
import {once} from 'node:events';
import {readFileSync,readdirSync,lstatSync,mkdtempSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {createInterface} from 'node:readline';
import {randomUUID} from 'node:crypto';
import {setTimeout as sleep} from 'node:timers/promises';

const dir=resolve(process.argv[2]??'dist/game-providers/orbital.relay-1.0.0');
const load=leaf=>{
  const f=join(dir,leaf);
  assert(lstatSync(f).isFile()&&!lstatSync(f).isSymbolicLink());
  return f;
};
const file=load('plugin.json');
assert(lstatSync(file).size<=32768);
const manifest=JSON.parse(readFileSync(file,'utf8'));
const m=manifest;
assert(['win32','darwin'].includes(process.platform));
assert(lstatSync(dir).isDirectory()&&!lstatSync(dir).isSymbolicLink());
assert.match(m.entry,process.platform==='win32'?/^[A-Za-z0-9_-]+\.exe$/:/^[A-Za-z0-9_-]+$/);
assert(m.entry.length<=80);
assert.match(m.id,/^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)+$/);
assert(!m.id.startsWith('haiyue.')&&m.id.length<=72);
assert.match(m.version,/^(0|[1-9]\d*)(\.(0|[1-9]\d*)){2}$/);
assert(m.version.split('.').every(v=>Number(v)<=4294967295));
assert([1,2].includes(m.state_schema));
assert.equal(m.activation,'on_demand');
assert.deepEqual(m.requires,[]);
assert.deepEqual(Object.keys(m).sort(),'activation args entry id manifest_version permissions protocol provides requires state_schema target version'.split(' '));
assert.equal(m.target,process.platform==='win32'?'x86_64-pc-windows-msvc':process.arch==='arm64'?'aarch64-apple-darwin':'x86_64-apple-darwin');
assert.equal(m.manifest_version,1);
assert.deepEqual(m.protocol,{min:1,max:1});
assert.deepEqual(m.args,['--stdio']);
assert.deepEqual(m.permissions,['game.window','presentation.suggest']);
assert.deepEqual(m.provides[0],{name:'game.session',major:1,method:'game.request'});
assert(Array.isArray(m.provides)&&[1,2].includes(m.provides.length));
const policy=m.provides.length===2;
if(policy)assert.deepEqual(m.provides[1],{name:'game.policy',major:1,method:'game.request'});
assert.deepEqual(readdirSync(dir).sort(),['plugin.json',m.entry].sort());
const binary=load(m.entry);
const size=lstatSync(binary).size;
assert(size>=2&&size<=240*1024*1024);
if(!process.argv.includes('--run')){
  console.log('Static checks passed. Use --run for a trusted provider to open a real game window.');
  process.exit(0);
}
const cwd=mkdtempSync(join(tmpdir(),'pet-bridge-'));
const env={TEMP:cwd,TMP:cwd,TMPDIR:cwd};
for(const k of ['SystemRoot','SystemDrive','WINDIR'])if(process.env[k])env[k]=process.env[k];
const options={cwd,env,windowsHide:true,stdio:['pipe','pipe','ignore']};
const describe=flag=>spawnSync(binary,[flag],{...options,encoding:'utf8',timeout:5000}).stdout.trim();
assert.deepEqual(JSON.parse(describe('--describe')),m);
assert.equal(describe('--version'),m.version);
const child=spawn(binary,m.args,options);
const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]();
const exited=once(child,'exit');
let requestId=0,seq=0,command_id=0;
const session=randomUUID();
async function call(method,params){
  const id='h-'+(++requestId);
  child.stdin.write(JSON.stringify({jsonrpc:'2.0',id,method,params})+'\n');
  const timer=setTimeout(()=>child.kill(),params.op==='start'?15000:5000);
  try{
    const line=(await lines.next()).value;
    assert(line&&Buffer.byteLength(line)<262144);
    const result=JSON.parse(line);
    assert(result.id===id&&result.jsonrpc==='2.0'&&result.result!=null&&!result.error);
    return result.result;
  }finally{clearTimeout(timer)}
}
const send=p=>call('game.request',p);
const command=(op,fields={})=>({session,command_id:++command_id,op,...fields});
function snapshot(v,phase){
  assert(v.session===session&&v.seq>seq&&v.round>=1);
  if(phase)assert.equal(v.phase,phase);
  assert(v.stats==null&&v.lease==null);
  if(v.target){const {x,y}=v.target[1];assert(x>=0&&x<=1&&y>=0&&y<=1)}
  seq=v.seq;
}
try{
  const init=await call('initialize',{instance:randomUUID(),protocol:1,mode:'replay',grants:m.permissions});
  assert.deepEqual(init,{id:m.id,version:m.version,protocol:1,services:m.provides.map(s=>s.name+'/v'+s.major)});
  const catalog=await send({op:'catalog'});
  assert(catalog.games.length>0&&catalog.games.length<=32&&typeof catalog.help==='string');
  assert.equal(new Set(catalog.games.map(g=>g.id)).size,catalog.games.length);
  assert(Buffer.byteLength(catalog.help)<=20000);
  const owners=new Map();
  for(const g of catalog.games){
    assert.match(g.id,/^[A-Za-z0-9-]{1,64}$/);
    assert(g.adaptive===false&&g.tactical===false&&typeof g.modes==='boolean');
    assert(Array.isArray(g.aliases)&&g.aliases.length<=32);
    assert(typeof g.controls==='string'&&Buffer.byteLength(g.controls)<=512&&!/\p{Cc}/u.test(g.controls));
    for(const name of [g.name,...g.aliases]){
      assert(typeof name==='string'&&name&&Buffer.byteLength(name)<=96&&!/[\p{Cc}&/\\]/u.test(name));
      const k=name.toLowerCase();
      assert(!owners.has(k)||owners.get(k)===g.id,'ambiguous alias');
      owners.set(k,g.id);
    }
  }
  const settings={avoid:0,yield_lane:0};
  if(policy){
    const board={rewards:[1,2,4,3,1],danger:4,user:3,pet:2,manual:0};
    const cases=['auto','locked','manual'].map(mode=>[board,mode]);
    assert.deepEqual(await send({op:'evaluate',policy:settings,cases}),[2,3,0]);
    assert.deepEqual(await send({op:'evaluate',policy:{avoid:3,yield_lane:1},cases}),[1,3,0]);
  }
  const start=command('start',{game:catalog.games[0].id,...(policy?{policy:settings}:{})});
  const v=await send(start);snapshot(v);
  assert(v.open);assert.deepEqual(await send(start),v);
  await sleep(200);
  snapshot(await send({op:'poll',session,after:seq,ack:0}));
  snapshot(await send(command('pause')),'paused');
  snapshot(await send(command('resume')));
  snapshot(await send(command('takeover')),'manual');
  if(m.provides.some(s=>s.name==='game.policy'))snapshot(await send(command('lock')),'locked');
  const end=await send(command('stop'));snapshot(end);assert.equal(end.open,false);
  await call('shutdown',{});child.stdin.end();
  const timeout=setTimeout(()=>child.kill(),1500);
  try{assert.equal((await exited)[0],0)}finally{clearTimeout(timeout)}
  console.log('PASS',m.id,m.version,'catalog',catalog.games.length,'start/retry, poll, pause, resume, takeover, stop, shutdown');
}finally{
  if(child.exitCode==null)child.kill();
  rmSync(cwd,{recursive:true,force:true,maxRetries:2});
}
