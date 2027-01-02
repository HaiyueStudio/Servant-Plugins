import {test} from 'node:test';
import assert from 'node:assert/strict';
import {descriptor,safePath,manifest} from './index.mjs';
import {readFileSync} from 'node:fs';

const pkg = JSON.parse(readFileSync('../../games/pong/package.json'));
test('API, runtime, driver, identity and entry are bound together',()=>{
  assert.equal(descriptor(pkg).driver,'pong-v1');
  for (const wrong of [{driver:'local.pong'},{api:2},{kind:'avatar'},{runtime:'kit'},{id:'game.other'},{entry:'../index.html'}])
    assert.throws(()=>descriptor({...pkg,servant:{...pkg.servant,...wrong}}));
});
test('unsafe Windows paths, aliases and missing entry are rejected',()=>{
  for (const file of ['../x','/x','js\\x','x:ads','a//b','nul.png','aux','CON.txt','LPT1.x','x.'])
    assert.equal(safePath(file),false,file);
  assert.throws(()=>manifest(pkg,{}));
  assert.throws(()=>manifest(pkg,{'index.html':'package.json','Index.html':'package.json'}));
});
test('manifest is stable and ordered',()=>{
  const a=manifest(pkg,{'index.html':'package.json','bundle.js':'index.mjs'});
  assert.deepEqual(a,manifest(pkg,{'bundle.js':'index.mjs','index.html':'package.json'}));
  assert.equal(a.files[0].sha256.length,64);
});

test('third-party desktop capability has its own executable and inventory',()=>{
  const notes = entry => ({private:true, name:'@example/notes',version:'1.2.3',
    servant:{api:1,id:'notes',kind:'capability',runtime:'native',entry}});
  const valid=notes('dist/servant-notes.exe');
  assert.equal(descriptor(valid).contract,'desktop.extension/v1');
  assert.equal(manifest(valid,{'dist/servant-notes.exe':'index.mjs'}).files.length,1);
  assert.throws(()=>manifest(valid,{'dist/other.exe':'index.mjs'}));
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
