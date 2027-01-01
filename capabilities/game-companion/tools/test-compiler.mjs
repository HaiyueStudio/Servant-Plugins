import assert from 'node:assert/strict';
import {ts,entries,collect} from './analyze-games.mjs';
const base=collect(entries.find(e=>e.id==='jigsaw-puzzle'));
const compile=x=>AdapterCompiler.compile(ts,x);
const a=compile(base),{controllerFile,rules}=a.graph;
assert.equal(a.diagnostics,0);
assert.equal(a.graph.actions.snap,'snap');
assert.deepEqual(a.graph.board,['scene','puzzle']);
function change(path,fn){
  const data=structuredClone(base);
  data.files[path]=fn(base.files[path]);
  assert.notEqual(data.files[path],base.files[path]);
  return data;
}
const renamed=compile(change(controllerFile,s=>s.replace(/\bsnap\(/g,'applyCluster(')));
assert.match(renamed.js,/c\.applyCluster\(\)/);
assert.notEqual(a.js,renamed.js);
assert.throws(()=>compile(change(controllerFile,s=>s.replaceAll('snapGroup','unknownDrop')+'\n// snapGroup(game,g,1)')),/吸附/);
assert.throws(()=>compile(change(controllerFile,s=>s.replace("if (this.interact(e, 'release'))","this.other=null; void this.other.group; if (this.interact(e, 'release'))"))),/拖动锁/);
assert.throws(()=>compile(change(rules,s=>s.replace('interface Group','interface Different'))),/拼块类型/);
assert.throws(()=>compile(change(rules,s=>s.replace('steps: number','steps: string'))),/旋转参数/);
assert.throws(()=>compile(change(rules,s=>s.replace('groups: Group[]','groups: number[]'))),/棋盘字段/);
assert.throws(()=>compile(change(rules,s=>s+'\n!!{')),/语法错误/);
assert.throws(()=>compile(change(controllerFile,s=>s.replace(/\bsnap\(/g,'__proto__('))),/不安全/);
assert.throws(()=>compile(change(controllerFile,s=>s.replace(/\bsnap\(/g,'drag('))),/Duplicate identifier|modifier|must be|already|Duplicate/);
assert.equal(compile(change(rules,s=>s+'\n// pretend API: snapGroup()')).js,a.js);
console.log('PASS real graph, rename regenerates binding, ambiguity, comments, schema, parse, unsafe identifier, TypeScript diagnostics');
