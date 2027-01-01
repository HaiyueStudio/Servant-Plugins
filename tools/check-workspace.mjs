import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync, mkdirSync, renameSync, readdirSync, existsSync, readFileSync, writeFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {publishReport} from './forge/report.mjs';
import {registerWorkspace} from './forge/workspace.mjs';

const lock='package-lock.json';
const original=Buffer.from('{"packages":{}}\r\n');
const replacement=Buffer.from('{"packages":{"games/demo":{}}}\n');
const dir='games/demo';

function fixture(run) {
    const before=process.cwd();
    const work=mkdtempSync(join(tmpdir(),'servant-register-'));
    try {
        process.chdir(work);
        mkdirSync('games');
        mkdirSync('stage/src',{recursive:true});
        mkdirSync('stage/target/out',{recursive:true});
        for(const path of ['Cargo.toml','Cargo.lock','package.json','src/main.rs','target/out/demo.zip','origin.json']){
            writeFileSync('stage/'+path,path);
        }
        writeFileSync(lock,original);
        const options={stageDir:'stage',dir,original,replacement,development:'ready'};
        run(validate=>registerWorkspace(options,validate));
    } finally {
        process.chdir(before);
        rmSync(work,{recursive:true,force:true,maxRetries:3});
    }
}

test('promote only generated files and refuse duplicate registration',()=>fixture(register=>{
    register(()=>{
        assert.deepEqual(readFileSync(lock),replacement);
        for(const name of ['origin.json','src/main.rs','package.json','target/out/demo.zip']){
            assert.equal(readFileSync(join(dir,name),'utf8'),name);
        }
        assert.equal(readFileSync(dir+'/development.json','utf8'),'ready');
    });
    assert.throws(()=>register(()=>{}),{code:'EEXIST'});
    assert.deepEqual(readFileSync(lock),replacement);
    assert.equal(readFileSync(dir+'/src/main.rs','utf8'),'src/main.rs');
}));

test('validation failure restores exact CRLF bytes and supports retry',()=>fixture(register=>{
    assert.throws(()=>register(()=>{throw Error('validation failed');}),/validation failed/);
    assert.deepEqual(readFileSync(lock),original);
    assert(!existsSync(dir));
    register(()=>{});
}));

test('reject stale lock before listing the package',()=>fixture(register=>{
    writeFileSync(lock,'other');
    assert.throws(()=>register(()=>{}),/Lockfile changed/);
    assert.equal(readFileSync(lock,'utf8'),'other');
    assert(!existsSync(dir));
}));

test('retain concurrent edits on rollback',()=>fixture(register=>{
    assert.throws(()=>register(()=>{
        writeFileSync(lock,'other');
        writeFileSync(dir+'/src/main.rs','edited');
        writeFileSync(dir+'/notes','unrelated');
        throw Error('validation failed');
    }),AggregateError);
    assert.equal(readFileSync(lock,'utf8'),'other');
    assert.equal(readFileSync(dir+'/src/main.rs','utf8'),'edited');
    assert.equal(readFileSync(dir+'/notes','utf8'),'unrelated');
    assert(!existsSync(dir+'/package.json'));
}));

test('atomic progress retries transient reader locks, without deleting the last report',()=>{
    fixture(()=>{
        writeFileSync('status.json','old');
        let calls=0;
        publishReport('status.json','updated',(source,target)=>{
            assert.equal(readFileSync(target,'utf8'),'old');
            assert.equal(readFileSync(source,'utf8'),'updated');
            if(++calls<=2)throw Object.assign(new Error('reader'),{code:calls===1?'EPERM':'EBUSY'});
            renameSync(source,target);
        });
        assert.equal(calls,3);
        assert.equal(readFileSync('status.json','utf8'),'updated');
        assert.equal(readdirSync('.').some(s=>s.endsWith('.tmp')),false);
    });
});

test('a persistent lock or unrelated error leaves the last report intact',()=>{
    fixture(()=>{
        writeFileSync('status.json','old');
        for(const [code,count] of [['EACCES',7],['ENOENT',1]]){
            let calls=0;
            assert.throws(()=>publishReport('status.json','updated',()=>{
                calls++;
                throw Object.assign(new Error('blocked'),{code});
            }),{code});
            assert.equal(calls,count);
            assert.equal(readFileSync('status.json','utf8'),'old');
            assert.equal(readdirSync('.').some(s=>s.endsWith('.tmp')),false);
        }
    });
});
