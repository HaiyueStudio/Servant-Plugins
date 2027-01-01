import {createHash} from 'node:crypto';
import {createReadStream, renameSync, statSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
import {all, root, json} from './validate.mjs';

const dist = join(root,'dist');
const plugins = all();
for (const plugin of plugins) {
  const file = join(dist,plugin.file);
  const {files,...meta} = json(file+'.manifest.json');
  const {file:_,...expected} = plugin;
  assert.deepEqual(meta,expected);
  assert(files.length > 0);
  const hash = createHash('sha256');
  for await (const block of createReadStream(file)) hash.update(block);
  plugin.sha256 = hash.digest('hex');
  plugin.bytes = statSync(file).size;
}
const tmp = join(dist,'catalog.' + process.pid + '.tmp');
writeFileSync(tmp, JSON.stringify({format:1,plugins},null,2) + '\n');
renameSync(tmp,join(dist,'catalog.json'));
console.log('Wrote dist/catalog.json with',plugins.length,'artifacts');
