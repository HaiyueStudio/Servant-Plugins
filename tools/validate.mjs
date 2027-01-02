import {descriptor, checkArcade} from '../packages/plugin-sdk/index.mjs';
import assert from 'node:assert/strict';
import { existsSync, globSync, lstatSync, readFileSync, readdirSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const root = fileURLToPath(new URL('../', import.meta.url));
export const json = file => JSON.parse(readFileSync(file, 'utf8'));
const idPattern = /^[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$/;
const identifier = s => typeof s === 'string' && s.length <= 64 && idPattern.test(s);
const gestures = new Set('ponder blast run lift carry toss clap ready sad tap'.split(' '));
const actions = new Set([...gestures, ...'idle wave think play sleep eat pat controller celebrate praise typing'.split(' ')]);

export function workspaces() {
  const patterns = json(join(root, 'package.json')).workspaces.filter(p => !p.startsWith("packages/")).map(p => p + '/package.json');
  return globSync(patterns, {cwd:root}).sort().map(file => dirname(join(root, file)));
}

function regular(path) {
  const stat = lstatSync(path);
  assert(stat.isFile() && !stat.isSymbolicLink(), 'Expected regular file ' + path);
  return stat.size;
}

export function checkHya(bytes, page, label) {
  assert(bytes.length >= 48 && bytes.length <= 1024 * 1024, 'Invalid HYA size ' + label);
  const h = Array.from({length:12}, (_, i) => bytes.readUInt32LE(i * 4));
  const end = 48 + h[3], pool = Math.ceil(end / 4) * 4;
  assert.deepEqual(h, [0x31415948,3,48,h[3],pool,h[5],bytes.length,0,bytes.length,0,0,0], 'HYA header ' + label);
  assert(pool + h[5] * 4 === bytes.length && bytes.subarray(end,pool).every(v => v === 0), 'HYA pool ' + label);
  const [clip] = JSON.parse(bytes.toString('utf8',48,end));
  assert.deepEqual(clip[6].slice(0,3), [page.binding,page.image,'image/png'], 'HYA binding ' + label);
}

function avatar(dir, pkg) {
  const base = join(dir, 'content');
  assert(lstatSync(base).isDirectory());
  const file = join(base, 'avatar.json');
  let size = regular(file);
  assert(size <= 32768);
  const m = json(file);
  assert.equal(m.id, pkg.servant.id, 'avatar id mismatch');
  assert.equal(m.version, pkg.version, 'avatar version mismatch');
  assert.equal(m.avatar_format, 1);
  assert.equal(m.profile, 'hya1-v3-sprite-512');
  for (const anchor of [m.anchors.head,m.anchors.feet])
    assert(anchor.length === 2 && anchor.every(x => Number.isFinite(x) && x >= 0 && x <= 1));
  assert(m.anchors.head[1] < m.anchors.feet[1]);
  assert(m.clips.idle && m.clips.wave && m.clips.idle.page === m.clips.wave.page);
  assert(Object.keys(m.pages).length <= 16);
  const files = new Set(['avatar.json']);
  function read(name, suffix) {
    assert(identifier(name) && name.endsWith(suffix) && !/^(con|nul|prn|com\d|lpt\d|aux)\./.test(name), 'Unsafe resource ' + name);
    const path = join(base, name);
    if (!files.has(name)) {
      files.add(name);
      size += regular(path);
      assert(size <= 64 * 1024 * 1024, 'Avatar exceeds 64 MiB');
    }
    return readFileSync(path);
  }
  for (const [key, page] of Object.entries(m.pages)) {
    assert(identifier(key) && identifier(page.binding));
    const png = read(page.image, '.png');
    assert.equal(png.subarray(0,8).toString('hex'),'89504e470d0a1a0a');
    assert.equal(png.readUInt32BE(16),1536);
    assert.equal(png.readUInt32BE(20),1024);
  }
  for (const [key, track] of Object.entries(m.clips)) {
    assert(actions.has(key) && Object.hasOwn(m.pages, track.page), 'Unknown action/page ' + key);
    if (track.layout != null) assert(gestures.has(key) && track.layout === 'gesture-v1');
    checkHya(read(track.file, '.hya'), m.pages[track.page], key);
  }
  assert.deepEqual(readdirSync(base).sort(), [...files].sort(), 'Unexpected files in ' + base);
}

export function validate(dir) {
  const pkg = json(join(dir, 'package.json'));
  const {kind, id} = pkg.servant;
  const d = descriptor(pkg);
  if (kind === 'game') {
    assert.equal(id,'game.'+basename(dir));
    if (d.runtime === 'arcade') checkArcade(dir,d.driver);
    if (d.runtime === 'driver') {
      const cargo=readFileSync(join(dir,'Cargo.toml'),'utf8');
      assert.equal(cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1],pkg.version,'Cargo driver version mismatch');
      regular(join(dir,'Cargo.lock'));
    }
  } else if (kind === 'avatar') {
    assert.equal(pkg.name, '@servant/avatar-' + basename(dir));
    avatar(dir, pkg);
  } else {
    assert.equal(kind, 'capability');
    if (['tools','play'].includes(id)) assert.equal(d.entry,'dist/servant-'+id+'.exe');
    assert.match(id, /^[a-z0-9-]{1,32}$/);
    assert.equal(pkg.name, '@servant/' + basename(dir));
    if (['tools','play'].includes(id) || existsSync(join(dir,'Cargo.toml'))) {
      const cargo = readFileSync(join(dir, 'Cargo.toml'), 'utf8').split(/^\[(?!package\])/m)[0];
      const version = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
      assert.equal(version, pkg.version, 'Cargo version mismatch');
    }
  }
  return {...d, file:id + '-' + pkg.version + '.zip'};
}

export function all() {
  const dirs = workspaces();
  const entries = dirs.map(validate);
  const lock = json(join(root,'package-lock.json'));
  for (const [i,dir] of dirs.entries()) {
    const key = basename(dirname(dir)) + '/' + basename(dir);
    assert.equal(lock.packages[key]?.version,entries[i].version,'Stale lockfile for ' + key);
  }
  assert(entries.length > 0);
  for (const field of ['id','name']) assert.equal(new Set(entries.map(e => e[field])).size, entries.length, 'Duplicate ' + field);
  const drivers = entries.filter(e => e.kind === 'game').map(e=>e.driver);
  assert.equal(new Set(drivers).size,drivers.length,'Duplicate game driver');
  return entries;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const packages = process.argv[2] ? [validate(resolve(process.argv[2]))] : all();
  for (const entry of packages) console.log('OK',entry.name,entry.version,entry.id);
}
