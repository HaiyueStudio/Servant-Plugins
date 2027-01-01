// Change one workspace and its native metadata, without tagging or publishing.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {join,relative,sep} from 'node:path';
import {root, workspaces, json, validate} from './validate.mjs';

const [, , name, next] = process.argv;
assert(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(next) &&
  next.split('.').every(n => +n <= 65535), 'Expected scope and major.minor.patch');
const dir = workspaces().find(d => json(join(d,'package.json')).name === name);
assert(dir, 'Unknown workspace ' + name);
const current = validate(dir);
const key = relative(root,dir).split(sep).join('/');
const updates = new Map();

function change(path, transform) {
  const before = readFileSync(path,'utf8');
  updates.set(path,{before,after:transform(before)});
}
function jsonVersion(source) {
  assert.equal(JSON.parse(source).version,current.version);
  const updated = source.replace(/("version"\s*:\s*")[^"]+(")/, (_,prefix,end) => prefix + next + end);
  assert.equal(JSON.parse(updated).version,next);
  return updated;
}
change(join(dir,'package.json'),jsonVersion);
change(join(root,'package-lock.json'), s => {
  const lock = JSON.parse(s);
  assert.equal(lock.packages[key].version,current.version, 'Stale package-lock.json');
  lock.packages[key].version = next;
  return JSON.stringify(lock,null,2) + '\n';
});
if (current.kind === 'avatar') {
  change(join(dir,'content/avatar.json'),jsonVersion);
} else if (current.kind === 'capability' || current.runtime === 'driver') {
  const manifest = join(dir,'Cargo.toml');
  const crate = readFileSync(manifest,'utf8').match(/^name\s*=\s*"([a-zA-Z0-9_-]+)"/m)?.[1];
  assert(crate, 'Missing crate name');
  change(manifest, s => s.replace(/^(version\s*=\s*")[^"]+(")/m, (_,prefix,end) => prefix + next + end));
  change(join(dir,'Cargo.lock'), s => {
    const oldEntry = new RegExp('(^name = "' + crate + '"\\r?\\nversion = ")([^"]+)(")', 'm');
    assert.equal(s.match(oldEntry)?.[2],current.version, 'Stale Cargo.lock');
    return s.replace(oldEntry, (_,prefix,v,end) => prefix + next + end);
  });
}
const written = [];
try {
  for (const [path,update] of updates) {
    writeFileSync(path,update.after);
    written.push(path);
  }
  assert.equal(validate(dir).version,next);
  console.log(name,current.version,'->',next);
} catch (error) {
  for (const path of written.reverse()) writeFileSync(path,updates.get(path).before);
  throw error;
}
