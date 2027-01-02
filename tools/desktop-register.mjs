// Register a reviewed, unpacked desktop.extension/v1. Never execute it here.
import assert from 'node:assert/strict';
import {join,resolve,isAbsolute} from 'node:path';
import {mkdirSync,lstatSync,readFileSync,writeFileSync,unlinkSync,readdirSync} from 'node:fs';
import {manifest} from '../packages/plugin-sdk/index.mjs';
const [op,dir,title]=process.argv.slice(2);
assert(['register','unregister'].includes(op) && dir && isAbsolute(process.env.LOCALAPPDATA??''));
const root=resolve(dir);
assert(lstatSync(root).isDirectory());
const meta=join(root,'manifest.json');
assert(lstatSync(meta).isFile());
const m=JSON.parse(readFileSync(meta,'utf8'));
assert(m.kind==='capability' && m.runtime==='native' && m.contract==='desktop.extension/v1');
assert(/^[a-z0-9-]{1,32}$/.test(m.id) && !['play','tools'].includes(m.id));
const registry=join(process.env.LOCALAPPDATA,'HaiyuePet','extensions');
const record=join(registry,m.id+'.json');
const executable=join(root,m.entry);
if(op==='unregister') {
  assert(lstatSync(registry).isDirectory() && lstatSync(record).isFile());
  const current=JSON.parse(readFileSync(record,'utf8'));
  assert(current.id===m.id && current.executable===executable &&
    current.sha256===m.files.find(f=>f.path===m.entry)?.sha256,'Different registration');
  unlinkSync(record);
} else {
  const files=m.files.map(f=>f.path);
  const pkg={private:true,name:m.name,version:m.version,servant:{...m,files}};
  const entries=readdirSync(root,{recursive:true,withFileTypes:true});
  assert(entries.every(e=>e.isDirectory()||e.isFile()),'Linked files are forbidden');
  assert.equal(entries.filter(e=>e.isFile()).length,files.length+1);
  const inventory=Object.fromEntries(files.map(p=>[p,join(root,p)]));
  assert.deepEqual(manifest(pkg,inventory),m,'Invalid manifest or changed package');
  const label=title??m.id;
  assert(label.trim() && Buffer.byteLength(label)<=96 && !/\p{Cc}/u.test(label));
  const bin=readFileSync(executable);
  assert(bin.length>=64 && bin.readUInt16LE(0)===0x5a4d && bin.readUInt32LE(bin.readUInt32LE(60))===0x4550,'Expected Windows PE');
  const data=JSON.stringify({id:m.id,title:label,version:m.version,executable,sha256:m.files.find(f=>f.path===m.entry).sha256});
  assert(Buffer.byteLength(data)<=8192);
  mkdirSync(registry,{recursive:true});
  assert(lstatSync(registry).isDirectory());
  writeFileSync(record,data,{flag:'wx'});
}
console.log(op,m.id);
