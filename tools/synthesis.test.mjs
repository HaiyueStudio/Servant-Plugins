import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {tmpdir} from 'node:os';
import {mkdirSync,writeFileSync,mkdtempSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {analyze} from './forge/analyze.mjs';
import {fixLiteral,repairGoal,repairLanding,model} from './forge/synthesis.mjs';
import {sha} from './forge/graph.mjs';

const m=JSON.parse(readFileSync('games/whale-maker/origin.json'));
test('static discovery follows exports without executing the source',()=>{
    const dir=mkdtempSync(join(tmpdir(),'analyze-'));
    mkdirSync(join(dir,'demo'));
    writeFileSync(join(dir,'demo/main.ts'),"export * from './nested'; throw Error('do not run');");
    writeFileSync(join(dir,'demo/nested.ts'),"export * from './main'; export function move(){return 'KeyA'}");
    const a=analyze(dir,'demo');
    assert.equal(a.files,2);
    assert.deepEqual(a.keys,['KeyA']);
    assert.deepEqual(a.interfaces,['move']);
    assert.equal(a.kind,'keyboard');
    assert.throws(()=>analyze(dir,'../demo'));
});
test('rustc diagnostic repairs only numeric f64 declarations in the candidate',()=>{
    const dir=mkdtempSync(join(tmpdir(),'diagnostics-'));
    mkdirSync(join(dir,'src'));
    const compile=code=>{
        writeFileSync(join(dir,'src/model.rs'),code);
        return spawnSync('rustc',['--edition','2024','--error-format=json','--crate-type=lib','--emit=metadata','src/model.rs'],{cwd:dir,encoding:'utf8'});
    };
    const code=model(m);
    const wrong=code.replace('HZ: f64 = 120.0','HZ: f64 = 120');
    const result=compile(wrong);
    assert.equal(result.status,1,result.error?.message);
    const diagnostics=result.stderr.trim().split('\n').map(s=>({message:JSON.parse(s)}));
    assert.equal(fixLiteral(wrong,diagnostics),code);
    assert.equal(compile(code).status,0);
    assert.equal(fixLiteral(wrong,[]),undefined);
});
test('replayed failures reconstruct the exact published controller',()=>{
    const log=JSON.parse(readFileSync('games/whale-maker/development.json'));
    const [gap,flag,won]=log.revisions.filter(r=>r.cause!=='E0308');
    const start={...m,hold:undefined,flag:undefined};
    assert.equal(sha(model(start)),gap.sha);
    const fixed=repairLanding(start,'SHORT_LANDING margin='+gap.margin+' gap='+m.gaps[0][1]+' ticks='+gap.before);
    start.hold=fixed.hold;
    assert.equal(sha(model(start)),flag.sha);
    start.flag=repairGoal({...flag.observed,recovered:false},start);
    assert.equal(sha(model(start)),won.sha);
    assert.equal(won.observed.arrivals,2);
    assert.equal(won.observed.phase,'won');
    assert.throws(()=>repairGoal({...flag.observed,recovered:true},{...m,flag:undefined}));
    assert.equal(repairLanding(m,'unknown failure'),null);
});
