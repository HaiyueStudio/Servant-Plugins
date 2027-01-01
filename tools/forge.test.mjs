import test from 'node:test';
import assert from 'node:assert/strict';
import {compile,slug,sha} from './forge/graph.mjs';
import {all,root,json} from './validate.mjs';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';

test('never execute unreviewed source or accept paths',async()=>{
    for(const id of ['../x','--eval','nul','a;cmd','a/b','con','a'.repeat(49)])assert(!slug(id));
    const rules='throw Error("unexpected execution")';
    await assert.rejects(compile({rules,digest:sha(rules)},'demo','Demo'),{name:'AssertionError'});
});
test('legacy game implementations belong to their adapter workspace',()=>{
    const kits=all().filter(g=>g.runtime==='kit');
    assert(kits.length>=11);
    for(const g of kits){
        const code=readFileSync(join(root,'games',g.id.slice(5),'src/runtime.rs'),'utf8');
        assert.match(code,/fn (title|main)\(/);
    }
});
test('projection graph is closed, reachable and has a shortest path to the gate',()=>{
    const m=json(join(root,'games/valley-of-light/origin.json'));
    const seen=new Set([0]);
    for(const s of seen){
        assert.equal(m.next[s].length,4);
        for(const n of m.next[s])seen.add(n);
    }
    assert.equal(seen.size,36);
    const distance=m.goal.map(g=>g?0:Infinity);
    for(const _ of seen)for(const s of seen)
        distance[s]=Math.min(distance[s],1+Math.min(...m.next[s].map(n=>distance[n])));
    assert.equal(distance[0],5);
    assert(distance.every(Number.isFinite));
});
