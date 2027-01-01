// Reserve a new game without moving a populated directory (which can stay
// locked on Windows). Detectable by workspace scans only after package.json.
import assert from 'node:assert/strict';
import {lstatSync, mkdirSync, readFileSync, readdirSync, renameSync, rmdirSync, unlinkSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';

export function registerWorkspace({stageDir, dir, original, replacement, development}, validate) {
    const folders=[], files=[];
    const create = (path, content) => {
        writeFileSync(path,content,{flag:'wx'});
        files.push([path,content]);
    };
    const copy = name => {
        const source=join(stageDir,name);
        assert(lstatSync(source).isFile());
        create(join(dir,name),readFileSync(source));
    };
    function replaceLock(expected, updated) {
        const tmp = join(stageDir,'workspace-lock.tmp');
        writeFileSync(tmp,updated,{flag:'wx'});
        try {
            assert(lstatSync('package-lock.json').isFile() &&
                   readFileSync('package-lock.json').equals(expected),'Lockfile changed during generation');
            renameSync(tmp,'package-lock.json');
        } catch (e) {
            unlinkSync(tmp);
            throw e;
        }
    }
    let wroteLock=false;
    try {
        for (const path of [dir,join(dir,'src'),join(dir,'target'),join(dir,'target/out')]) {
            mkdirSync(path);
            folders.push(path);
        }
        for (const name of ['Cargo.toml','Cargo.lock']) copy(name);
        if (readdirSync(stageDir).includes('origin.json')) copy('origin.json');
        for (const folder of ['src','target/out']) {
            for (const name of readdirSync(join(stageDir,folder))) copy(join(folder,name));
        }
        if (development) create(join(dir,'development.json'),Buffer.from(development));
        replaceLock(original,replacement);
        wroteLock=true;
        copy('package.json');
        validate();
    } catch (error) {
        const issues=[error];
        const attempt=fn=>{try{fn();}catch(e){if(e.code!=='ENOENT')issues.push(e);}};
        // Never remove files we did not create or overwrite intervening edits.
        for(const [file,bytes] of files.reverse()) attempt(()=>{
            assert(lstatSync(file).isFile() && readFileSync(file).equals(bytes),'Changed file: '+file);
            unlinkSync(file);
        });
        if(wroteLock) attempt(()=>replaceLock(replacement,original));
        for(const path of folders.reverse()) attempt(()=>rmdirSync(path));
        if(issues.length>1) throw new AggregateError(issues,'Registration failed, review remaining files in '+dir);
        throw error;
    }
}
