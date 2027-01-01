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
