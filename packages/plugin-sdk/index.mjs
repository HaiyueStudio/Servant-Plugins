import assert from 'node:assert/strict';
import {lstatSync, readdirSync, readFileSync} from 'node:fs';
import {join,basename} from 'node:path';
import {createHash} from 'node:crypto';

export const api = 1;
const runtimes = {avatar:['hya'],capability:['native'],game:['arcade','kit','provider','driver']};
export function safePath(s) {
  return typeof s === 'string' && s.length <= 180 && s.split('/').every(p =>
    /^[a-z0-9_-][a-z0-9_.-]*$/i.test(p) && !p.endsWith('.') &&
    !/^(con|nul|prn|com\d|lpt\d|aux)(\.|$)/i.test(p));
}
export function descriptor(pkg) {
  const {name,version,servant:s} = pkg;
  assert(pkg.private === true && s.api === api && Object.hasOwn(runtimes,s.kind)
    && runtimes[s.kind].includes(s.runtime), 'Unsupported plugin API/runtime');
  assert(/^[a-z0-9_-]+(\.[a-z0-9_-]+)*$/.test(s.id) && s.id.length <= 64 && safePath(s.entry));
  assert(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)
    && version.split('.').every(x => Number(x) <= 65535));
  const base = {api,kind:s.kind,id:s.id,name,version,runtime:s.runtime,entry:s.entry};
  if (s.kind === 'game') {
    const slug = s.id.slice(5);
    assert(/^game\.[a-z0-9-]+$/.test(s.id) && name === '@servant/game-' + slug);
    assert(typeof s.title === 'string' && s.title.length <= 80 && s.title.trim() && !/[\x00-\x1f]/.test(s.title));
    const valid = {driver:/^adapter\.[a-z0-9-]+$/,arcade:/^[a-z0-9-]+-v\d+$/,kit:/^local\.[a-z0-9-]+$/,provider:/^[a-z0-9-]+\.[a-z0-9-]+$/};
    assert(valid[s.runtime].test(s.driver));
    if (s.runtime==='driver') assert.equal(s.driver,'adapter.'+slug);
    const entry = {driver:'provider/plugin.json',arcade:(slug === 'tank-battle' ? '' : slug + '/') + 'index.html', kit:'kit.json',provider:'provider/plugin.json'};
    assert.equal(s.entry, entry[s.runtime]);
    Object.assign(base,{title:s.title,driver:s.driver});
  } else if (s.kind === 'avatar') assert.equal(s.entry,'avatar.json');
  else {
    assert.match(s.id,/^[a-z0-9-]{1,32}$/);
    assert(safePath(s.id+'.json'));
    assert.match(s.entry, /^dist\/[a-z0-9_-][a-z0-9_.-]*\.exe$/i);
    // Prevent accidental aliasing of the official executable names.
    for (const id of ['play','tools']) {
      if (s.entry.toLowerCase() === 'dist/servant-'+id+'.exe') assert.equal(s.id,id);
      if (s.id===id) assert.equal(s.entry,'dist/servant-'+id+'.exe');
    }
  }
  if(s.kind==='capability' && !['tools','play'].includes(s.id)) {
    const files=s.files===undefined?[s.entry]:s.files;
    assert(Array.isArray(files) && files.length<=256 && files.includes(s.entry));
    assert(files.every(path=>safePath(path) && path.startsWith('dist/') &&
      !/^servant-(play|tools)\.exe$/i.test(basename(path))));
    assert.equal(new Set(files.map(path=>path.toLowerCase())).size,files.length);
  }
  const contract={driver:'game.session',arcade:'game.session',kit:'game.kit',provider:'game.session',native:'desktop.extension',hya:'avatar'};
  return {...base,contract:contract[s.runtime]+'/v1',requires:s.kind==='game'?[s.runtime==='driver'?'play/adapters-v2':'play/adapters-v1']:[]};
}
export function checkArcade(dir, driver) {
  const base = join(dir,'content');
  let total = 0;
  assert(lstatSync(base).isDirectory());
  const files = readdirSync(base,{recursive:true}).map(s => s.replaceAll('\\','/'));
  assert(files.length <= 512 && new Set(files.map(n=>n.toLowerCase())).size === files.length);
  for (const file of files) {
    const st = lstatSync(join(base,file));
    assert(safePath(file),file);
    if (st.isDirectory()) continue;
    assert(st.isFile() && st.size && /\.(html|css|js|png|jpg|glb|wasm|wav|ogg|json|txt|md|doc)$|^LICENSE$/i.test(file),file);
    total += st.size;
  }
  const bundle=readFileSync(join(base,'bundle.js'),'utf8');
  assert(bundle.includes(driver) && bundle.includes('petPolicyBytes'),'Missing companion protocol '+driver);
  assert(readFileSync(join(base,'index.html'),'utf8').includes('bundle.js'),'Missing game script');
  assert(total < 128*1024*1024 && files.includes('index.html') && files.includes('bundle.js'),basename(dir));
}
export function manifest(pkg, inventory) {
  const d = descriptor(pkg);
  const seen = new Set();
  const files = Object.keys(inventory).sort().map(path => {
    assert(safePath(path) && !seen.has(path.toLowerCase()));
    seen.add(path.toLowerCase());
    const f = inventory[path];
    assert(lstatSync(f).isFile());
    const data = readFileSync(f);
    return {path,bytes:data.length,sha256:createHash('sha256').update(data).digest('hex')};
  });
  assert(files.some(f => f.path === (d.runtime === 'arcade' ? basename(d.entry) : d.entry)));
  if(d.runtime==='native' && !['tools','play'].includes(d.id)) {
    assert.deepEqual(files.map(f=>f.path),[...(pkg.servant.files??[d.entry])].sort());
  }
  if (['kit','provider','driver'].includes(d.runtime)) {
    const m=JSON.parse(readFileSync(inventory[d.entry],'utf8'));
    assert.equal(m.id,d.driver);
    if (d.runtime==='driver') {
      assert.equal(m.version,d.version);
      assert.equal(m.entry,'driver.exe');
      assert.deepEqual(m.permissions,['game.window','presentation.suggest']);
    }
    if (d.runtime==='kit') {
      assert.equal(m.game,d.id.slice(5));
      assert.equal(m.name,d.title);
      assert(seen.has('game-runtime.exe'));
    } else {
      assert(seen.has("provider/"+m.entry) && m.provides.some(p=>p.name==='game.session' && p.major===1));
    }
  }
  return {...d, files};
}
