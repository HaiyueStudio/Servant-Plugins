import {test} from 'node:test';
import assert from 'node:assert/strict';
import {descriptor,safePath,manifest} from './index.mjs';
import {readFileSync} from 'node:fs';

import {fileURLToPath} from 'node:url';
const fixture = name=>fileURLToPath(new URL(name,import.meta.url));
const pkg = JSON.parse(readFileSync(fixture('../../games/pong/package.json')));
test('API, runtime, driver, identity and entry are bound together',()=>{
  assert.equal(descriptor(pkg).driver,'pong-v1');
  for (const wrong of [{driver:'local.pong'},{api:2},{kind:'avatar'},{runtime:'kit'},{id:'game.other'},{entry:'../index.html'}])
    assert.throws(()=>descriptor({...pkg,servant:{...pkg.servant,...wrong}}));
});
test('unsafe Windows paths, aliases and missing entry are rejected',()=>{
  for (const file of ['../x','/x','js\\x','x:ads','a//b','nul.png','aux','CON.txt','LPT1.x','x.'])
    assert.equal(safePath(file),false,file);
  assert.throws(()=>manifest(pkg,{}));
  assert.throws(()=>manifest(pkg,{'index.html':fixture('package.json'),'Index.html':fixture('package.json')}));
});
test('manifest is stable and ordered',()=>{
  const a=manifest(pkg,{'index.html':fixture('package.json'),'bundle.js':fixture('index.mjs')});
  assert.deepEqual(a,manifest(pkg,{'bundle.js':fixture('index.mjs'),'index.html':fixture('package.json')}));
  assert.equal(a.files[0].sha256.length,64);
});

test('third-party desktop capability has its own executable and inventory',()=>{
  const notes = entry => ({private:true, name:'@example/notes',version:'1.2.3',
    servant:{api:1,id:'notes',kind:'capability',runtime:'native',entry}});
  const valid=notes('dist/servant-notes.exe');
  assert.equal(descriptor(valid).contract,'desktop.extension/v1');
  assert.equal(manifest(valid,{'dist/servant-notes.exe':fixture('index.mjs')}).files.length,1);
  assert.throws(()=>manifest(valid,{'dist/other.exe':fixture('index.mjs')}));
  for (const entry of ['dist/servant-play.exe','dist/Servant-Tools.EXE','../other.exe','dist/foo.ps1','dist/nul.exe'])
    assert.throws(()=>descriptor(notes(entry)));
});

import {feedManifest,feedBatch} from './feed.mjs';
test('work.feed/v1 release and card constraints are distinct from desktop extensions',()=>{
  const m={manifest_version:1,id:'external.sample',version:'1.0.0',target:'x86_64-pc-windows-msvc',
    entry:'sample.exe',args:['--stdio'],protocol:{min:1,max:1},provides:[{name:'work.feed',major:1,method:'feed.poll'}],
    requires:[],permissions:[],activation:'on_demand',state_schema:1};
  feedManifest(m);
  for(const bad of [{entry:'../x.exe'},{permissions:['read']},{optional_permissions:[]},{provides:[...m.provides,...m.provides]}])
    assert.throws(()=>feedManifest({...m,...bad}));
  const item={key:'one',revision:1,state:'waiting',title:'item',next:'wait',evidence:['msg-opaque']};
  const check=items=>feedBatch({baseline:true,next_cursor:'c1',items});
  check([item]);
  for(const bad of [{evidence:['msg/path']},{evidence:['issue/path']},{revision:0},{next:'a'.repeat(241)}])
    assert.throws(()=>check([{...item,...bad}]));
  assert.throws(()=>check([item,item]));
  assert.throws(()=>check(Array.from({length:256},(_,i)=>({...item,key:String(i),next:'鲸'.repeat(240),title:'鲸'.repeat(100)}))));
});

test('desktop inventories disallow aliases, reserved names and escape paths',()=>{
  const entry='dist/notes.exe';
  for(const files of [[entry,'dist/NOTES.exe'],[entry,'dist/../secret'],[entry,'dist/servant-play.exe'],['dist/missing.txt']]){
    assert.throws(()=>descriptor({name:'@servant/notes',version:'1.2.3',private:true,
      servant:{kind:'capability',api:1,id:'notes',runtime:'native',entry,files}}));
  }
});

import {collectorBatch} from './collector.mjs';
test('collector preserves keys and versions opaque evidence deterministically',()=>{
  const cards=[4,3,3,1].map((n,k)=>({key:'task-'+k,revision:2,title:'Synthetic',next:'Review',
    state:'waiting',evidence:Array.from({length:n},(_,i)=>(k===3?'issue/':'msg/')+k+'-'+i)}));
  const first=collectorBatch(1,cards), next=collectorBatch(2,cards);
  assert.equal(first.baseline,true);
  assert.equal(next.baseline,false);
  assert.deepEqual(first.items,next.items);
  assert.equal(new Set(first.items.flatMap(i=>i.evidence)).size,11);
  assert(first.items.every((item,i)=>item.key===cards[i].key&&item.revision>cards[i].revision));
  assert(!JSON.stringify(first).includes('/'));
});
