import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync, mkdirSync, existsSync, readFileSync, writeFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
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
