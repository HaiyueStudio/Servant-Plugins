// Read-only 0.24 characterization, not an installer. Run from Pet with Node 24.
// --pong also opens a temporary Windows game window using the built-in QA mode.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const text = file => readFileSync(file, 'utf8');
const source = realpathSync('dist/HaiyuePet.exe');
console.log('exe', createHash('sha256').update(readFileSync(source)).digest('hex'));
const assets = new Set();
for (const [rs, prefix] of [['src/companion.rs', '../assets/arcade/'], ['assets/arcade/squad.rs', '']]) {
  for (const [, path] of text(rs).matchAll(/include_bytes!\(\s*"([^"]+)"/g)) {
    if (path.startsWith(prefix)) assets.add(join(dirname(rs), path));
  }
}
console.log('arcade include_bytes files', assets.size, 'bytes', [...assets].reduce((n, p) => n + statSync(p).size, 0));
console.log('sibling contracts', text('src/planner.rs').match(/\.\.\/\.\.\/Games\/[^"]+contract\.json/g));
const base = realpathSync(tmpdir());
const root = mkdtempSync(join(base, 'pet-024-'));
try {
  const exe = join(root, 'HaiyuePet.exe');
  copyFileSync(source, exe);
  function run(...args) {
    const result = spawnSync(exe, args, {
      cwd: root, windowsHide: true, encoding: 'utf8', timeout: 60_000,
      env: { ...process.env, LOCALAPPDATA: root, TEMP: root, TMP: root }
    });
    if (result.error) throw result.error;
    const log = (result.stdout + result.stderr).trim();
    console.log(args.at(-1), result.status, log.slice(-320));
    return { code: result.status, log };
  }
  // No plugin, game, or avatar folders beside this copy of the executable.
  if (process.argv.includes('--pong')) {
    const game = run('--buddy-test', '--pong', '--maple');
    assert.equal(game.code, 0);
    assert.match(game.log, /controller ready role=maple/);
    assert.match(game.log, /PASS pong-v1/);
  }
  for (const role of ['whale', 'maple']) {
    assert.equal(run('--check-pack', realpathSync('dist/packs/' + role + '/bow'), role).code, 0);
  }
  // Rebind only the fixed-width identity in the HYA JSON header of private copies.
  // Same PNG, tracks, offsets and atlas name. No need to edit the original pack.
  const dir = join(root, '离线 对照');
  mkdirSync(dir);
  const pack = JSON.parse(text('packs/whale/bow/pack.json'));
  const role = 'guest';
  writeFileSync(join(dir, 'pack.json'), JSON.stringify({ ...pack, role }));
  copyFileSync('assets/atlas.png', join(dir, 'atlas.png'));
  for (const name of ['idle.hya', 'wave.hya', 'bow.hya']) {
    const bytes = readFileSync((name === 'bow.hya' ? 'packs/whale/bow/' : 'assets/') + name);
    const header = bytes.subarray(48, 48 + bytes.readUInt32LE(12));
    const before = JSON.parse(header.toString());
    assert.equal(before[0][6][0], 'whale');
    before[0][6][0] = role;
    const offset = header.indexOf('"whale"');
    assert.ok(offset >= 0);
    header.write(role, offset + 1);
    assert.deepEqual(JSON.parse(header.toString()), before);
    writeFileSync(join(dir, name), bytes);
  }
  const third = run('--check-pack', dir, role);
  assert.equal(third.code, 1, '0.24 baseline changed, review the new role loader');
  assert.match(third.log, /未知角色/);
} finally {
  if (dirname(root) === base && realpathSync(root) === root) {
    rmSync(root, { recursive: true, maxRetries: 5, retryDelay: 300 });
  }
}
