import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,basename} from 'node:path';
import {all, checkHya, json, root} from './validate.mjs';

test('P01 packages are independently addressable', () => {
  const plugins = all();
  for (const id of ['play','haiyue.whale','haiyue.maple','haiyue.swordsman']) {
    const p = plugins.find(p => p.id === id);
    assert(p && p.file === id + '-' + p.version + '.zip');
    assert.equal(basename(p.file), p.file);
  }
});

test('reject wrong role, wrong image, truncated frames and forged HYA length', () => {
  const base = join(root, 'avatars/whale/content');
  const m = json(join(base,'avatar.json'));
  const t = m.clips.idle;
  const page = m.pages[t.page];
  const bytes = readFileSync(join(base,t.file));
  assert.throws(() => checkHya(bytes,{...page,binding:'other'},'idle'), /binding/);
  assert.throws(() => checkHya(bytes,{...page,image:'other.png'},'idle'), /binding/);
  assert.throws(() => checkHya(bytes.subarray(0,-4),page,'idle'), /header/);
  bytes.writeUInt32LE(0xffffffff,12);
  assert.throws(() => checkHya(bytes,page,'idle'), /header/);
});

test('every supported arcade driver has exactly one matching adapter workspace',()=>{
  const src=readFileSync(join(root,'capabilities/game-companion/src/arcade.rs'),'utf8');
  const drivers=[...src.matchAll(/pub const \w+: Game = Game \{([^}]+?)\n\};/g)].map(([,body])=>
    ['id','name','entry'].map(field=>body.match(new RegExp('\\b'+field+': "([^"]+)"'))[1]));
  const packages=all().filter(p=>p.runtime==='arcade').map(p=>[p.driver,p.title,p.entry]);
  assert(drivers.length >= 16);
  assert.deepEqual(packages.sort(),drivers.sort());
});
