// Offline author checks. This never executes the submitted binary.
import assert from 'node:assert/strict';
import {lstatSync, readFileSync, readdirSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {safePath} from './index.mjs';

function exact(o,keys) {
  assert(o && typeof o==='object' && !Array.isArray(o));
  assert.deepEqual(Object.keys(o).sort(),keys.split(' ').sort());
}
function plain(s,n) {
  assert(typeof s==='string' && s.trim() && [...s].length<=n &&
    !/[\p{Cc}\u202a-\u202e\u2066-\u2069]/u.test(s));
}
function reference(s) {
  plain(s,128);
  assert(!/[\\/<>@ &?=]/u.test(s),'Use an opaque reference without path separators');
}
export function feedManifest(m) {
  exact(m,'manifest_version id version target entry args protocol provides requires permissions activation state_schema'+
    (Object.hasOwn(m,'snapshot_pages')?' snapshot_pages':'')+
    (Object.hasOwn(m,'collector_input')?' collector_input':''));
  if(Object.hasOwn(m,'collector_input')) {
    assert.equal(typeof m.collector_input,'boolean');
    assert(!(m.collector_input && m.snapshot_pages));
  }
  if(Object.hasOwn(m,'snapshot_pages')) assert.equal(typeof m.snapshot_pages,'boolean');
  assert.equal(m.manifest_version,1);
  assert.equal(m.state_schema,1);
  assert.equal(m.target,'x86_64-pc-windows-msvc');
  assert.equal(m.activation,'on_demand');
  assert(typeof m.id==='string' && m.id.includes('.') && m.id.length<=64 &&
    !/^(haiyue\.|source\.(codex|studio)$)/.test(m.id) &&
    m.id.split('.').every(p=>/^[a-z][a-z0-9-]*$/.test(p) && !/^(con$|prn$|aux$|nul$|com1|lpt1)/.test(p)));
  assert(typeof m.version==='string' && m.version.length<32 && /^\d+\.\d+\.\d+$/.test(m.version) &&
    m.version.split('.').every(n=>Number(n)<=4294967295));
  assert(safePath(m.entry) && /^[a-zA-Z0-9_-]{1,76}\.exe$/.test(m.entry));
  exact(m.protocol,'min max');
  assert(m.protocol.min===1 && Number.isInteger(m.protocol.max) && m.protocol.max>=1 && m.protocol.max<=4294967295);
  assert.deepEqual(m.args,['--stdio']);
  assert.deepEqual(m.provides,[{name:'work.feed',major:1,method:'feed.poll'}]);
  assert.deepEqual(m.requires,[]);
  assert.deepEqual(m.permissions,[]);
  return m;
}
export function feedBatch(batch) {
  exact(batch,'baseline next_cursor items');
  plain(batch.next_cursor,512);
  assert(typeof batch.baseline==='boolean' && Array.isArray(batch.items) && batch.items.length<=256);
  const keys=new Set();
  for(const item of batch.items){
    exact(item,'key revision state title next evidence');
    reference(item.key);
    assert(!keys.has(item.key));
    keys.add(item.key);
    assert(Number.isSafeInteger(item.revision) && item.revision>0);
    assert(['waiting','unknown','actionable','done','withdrawn'].includes(item.state));
    plain(item.title,100);
    plain(item.next,240);
    assert(Array.isArray(item.evidence) && item.evidence.length>=1 && item.evidence.length<=8);
    item.evidence.forEach(reference);
  }
  assert(Buffer.byteLength(JSON.stringify({jsonrpc:'2.0',id:'h-18446744073709551615',result:batch}))+1<=262144);
}
export function checkFeed(directory) {
  assert(lstatSync(directory).isDirectory());
  const names=readdirSync(directory);
  const file=(name,max)=>{
    const path=join(directory,name);
    const st=lstatSync(path);
    assert(st.isFile() && st.size>0 && st.size<=max);
    return readFileSync(path);
  };
  const m=feedManifest(JSON.parse(file('plugin.json',16384)));
  assert.deepEqual(names.sort(),['plugin.json',m.entry].sort());
  const exe=file(m.entry,64*1024*1024);
  assert(exe.length>=64 && exe.readUInt16LE(0)===0x5a4d);
  const i=exe.readUInt32LE(60);
  assert(i+6<=exe.length && exe.readUInt32LE(i)===0x4550 && exe.readUInt16LE(i+4)===0x8664);
  return m;
}
if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href){
  const m=checkFeed(process.argv[2]);
  for(const file of process.argv.slice(3))feedBatch(JSON.parse(readFileSync(file,'utf8')));
  console.log('PASS work.feed/v1',m.id,m.version);
}
