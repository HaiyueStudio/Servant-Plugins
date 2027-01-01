import {strict as assert} from 'node:assert';
import {inspect} from './discover-control.mjs';
import {entries,collect} from './analyze-games.mjs';
import {inject} from './control-hooks.mjs';

for(const id of ['fruit-ninja','neon-circuit']){
  const input=collect(entries.find(e=>e.id===id));
  const d=inspect(input);
  const g=d.graph,road=d.family==='road';
  const player=road?'this.'+g.track+', this.'+g.vehicle+', drive, 1/120, true':'this.'+g.state+', tick';
  const rival=road?'this.'+g.track+', other, ai, 1/120, false':'this.other, tick';
  const call=args=>g.step+' /* gap */ (\n'+args+'\n);';
  const fake='// '+g.step+'(this.'+(road?g.track:g.state)+', dt);\n';
  const code=c=>fake+'class T{step(){'+c+call(rival)+'}}';
  const patched=inject(code(call(player)),g.file,d);
  assert.ok(patched.startsWith(fake)&&patched.includes(call(rival)));
  assert.equal(patched.split(road?'globalThis.petDrive?.() ?? drive':'globalThis.petSweep?.()').length,2);
  assert.throws(()=>inject(code(''),g.file,d),/expected one/);
  assert.throws(()=>inject(code(call(player).repeat(2)),g.file,d),/expected one/);
  assert.throws(()=>inject(input.files[g.boot].replaceAll('game.init','other.init'),g.boot,d),/expected one/);
  console.log('PASS',id,'player only, whitespace, comments, absent and duplicate calls');
}
