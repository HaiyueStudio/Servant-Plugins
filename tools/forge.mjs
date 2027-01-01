import {grid,gridRust,program,synthesize} from './forge/world.mjs';
import {analyze,course} from './forge/analyze.mjs';
import {model,certify} from './forge/synthesis.mjs';
import {lstatSync,copyFileSync,readFileSync,writeFileSync,existsSync,mkdirSync,mkdtempSync,renameSync,unlinkSync,closeSync,openSync,readdirSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {createInterface} from 'node:readline/promises';
import assert from 'node:assert/strict';
import {compile,inspect,rust,slug,source,sha} from './forge/graph.mjs';
const root=fileURLToPath(new URL('../',import.meta.url));
process.chdir(root);
const games=resolve('../Games/games');
const read=f=>readFileSync(f,'utf8').replace(/\r\n/g,'\n');
const encode=x=>JSON.stringify(x,null,2)+'\n';
const template=(name,{id,title})=>read('tools/forge/'+name+'.in').replaceAll('@@ID@@',id).replaceAll('@@TITLE@@',title);
const fromSource=g=>g.analysis.kind==='rule-grid'?grid(games,g.analysis,g.title):course(g.analysis,g.title);
function files(m){
    if(['rule-grid/v1','coop-runner/v1'].includes(m.contract)){
        const grid=m.contract==='rule-grid/v1';
        const result={'src/model.rs':grid?gridRust(m):model(m),'src/program.rs':program(m)};
        for(const f of ['package.json','Cargo.toml','Cargo.lock'])result[f]=template(f,m);
        for(const f of grid?['main.rs','policy.rs']:['main.rs','policy.rs','navigation.rs'])result['src/'+f]=template((grid?'grid/':'runner/')+f,m);
        return result;
    }
    const result={'src/model.rs':rust(m)};
    for(const f of ['package.json','Cargo.toml','Cargo.lock','src/main.rs','src/policy.rs'])result[f]=template(f.split('/').pop(),m);
    return result;
}
function verify(id,live){
    const dir='games/'+id;
    const m=JSON.parse(read(dir+'/origin.json'));
    assert(m.id===id && slug(id));
    if(live)assert.deepEqual(m,live,'Game source drift');
    for(const [file,s] of Object.entries(files(m))){
        const actual=read(dir+'/'+file);
        // Version upgrades may change package metadata, never silently rewrite the policy.
        if(file.startsWith('src/'))assert.equal(actual,s,'Generated source drift: '+file);
    }
    console.log('PASS',id,m.contract,sha(encode(m)));
}
function list(filter){
    return JSON.parse(source(games,'manifest.json')).entries.filter(g=>slug(g.id)&&(!filter||filter===g.id)&&g.entry===g.id+'/main.ts').map(g=>{
        const title=g.title.split('·')[0].trim();
        const installed=existsSync('games/'+g.id);
        try{inspect(games,g.id);return {id:g.id,title,installed,ready:true};}
        catch(e){
            try{
                const a=analyze(games,g.id);
                return {id:g.id,title:title.split('/')[0].trim(),installed,ready:['coop-runner','rule-grid'].includes(a.kind),analysis:a,reason:['coop-runner','rule-grid'].includes(a.kind)?undefined:'需要适配规则 · '+a.kind};
            }catch(error){
                return {id:g.id,title,installed,ready:false,reason:error.message.slice(0,140)};
            }
        }
    });
}
function run(cwd,cmd,...args){
    const r=spawnSync(cmd,args,{cwd,timeout:240000,windowsHide:true,encoding:'utf8',maxBuffer:2**21});
    const output=(r.stdout||'')+(r.stderr||'');
    if(r.status!==0)throw Error(cmd+' '+(r.error?.message||'failed')+'\n'+output.slice(-2500));
    console.log(output.trim());
    return output;
}
function example(id,title){
    assert(slug(id) && /^[\p{L}\p{N} -]{1,30}$/u.test(title) && typeof title==='string','Invalid example metadata');
    const result={};
    for(const file of ['Cargo.toml','Cargo.lock','package.json','src/main.rs','src/tides.rs']){
        result[file]=read('games/tide-rescue/'+file)
          .replaceAll('tide-rescue',id).replaceAll('ServantTideRescue','Servant-'+id)
          .replaceAll('TIDE RESCUE','SDK EXAMPLE').replaceAll('潮汐救援',title);
    }
    result['Cargo.toml']+='\n[package.metadata.servant]\nreproducible-msvc=true\n';
    return result;
}
async function generate(id,exampleTitle,upgrade=false){
    assert(slug(id),'Invalid game ID');
    mkdirSync('dist',{recursive:true});
    mkdirSync('target',{recursive:true});
    const guard='target/forge.lock';
    const lock=openSync(guard,'wx');
    const result='dist/forge-'+id+'.json';
    const report={id,started:new Date(),steps:[]};
    function stage(name){
        report.steps.push(name);
        writeFileSync(result+'.tmp',encode({...report,status:name}));
        renameSync(result+'.tmp',result);
    }
    try{
        stage('discover');
        const dir='games/'+id;
        assert(upgrade?existsSync(dir+'/origin.json'):!existsSync(dir),'Check game workspace and generation mode');
        let m;
        if(exampleTitle===undefined){
            const g=list(id)[0];
            assert(g?.ready,g?.reason||'Game contract unavailable');
            if(g.analysis){
                report.analysis=g.analysis;
                m=fromSource(g);
                report.source=m.digest;report.synthesis=synthesize(m);
            }else{
                m=await compile(inspect(games,id),id,g.title);
                report.states=m.states.length;report.goals=m.goal.filter(Boolean).length;report.source=m.rules;
            }
        }else report.example='tide-rescue';
        stage('generate');
        const stageDir=mkdtempSync(resolve('target/forge-'));
        mkdirSync(join(stageDir,'src'));
        if(m)writeFileSync(join(stageDir,'origin.json'),encode(m));
        for(const [path,s] of Object.entries(m?files(m):example(id,exampleTitle)))writeFileSync(join(stageDir,path),s);
        if(upgrade){
            const prior=JSON.parse(read(dir+'/origin.json'));
            assert(m&&prior.contract===m.contract&&prior.id===m.id);
            for(const f of ['package.json','Cargo.toml','Cargo.lock'])copyFileSync(join(dir,f),join(stageDir,f));
        }
        stage('compile');
        if(m?.contract==='coop-runner/v1'){
            report.tests=certify(stageDir,m,report,stage);
            writeFileSync(join(stageDir,'origin.json'),encode(m));
        }else report.tests=run(stageDir,'cargo','test','--locked','--release','--target-dir','target').match(/test result: ok. \d+ passed/)?.[0];
        assert(report.tests);
        stage('package');
        run(stageDir,'pwsh','-NoProfile','-File',resolve('tools/pack.ps1'),'-OutputDir',join(stageDir,'target/out'));
        const exe=join(stageDir,'target/release/driver.exe');
        const d=JSON.parse(run(stageDir,exe,'--describe'));
        assert.equal(d.id,'adapter.'+id);
        const input=join(stageDir,'target/test.json');
        writeFileSync(input,encode({op:'train',api:1,budget:2048,current:null}));
        const [trained]=JSON.parse(run(stageDir,exe,'--standalone','--input',input));
        assert(trained.length===(m?.states?.length??3) && trained.some(x=>x>0));
        if(upgrade){
            assert.deepEqual(JSON.parse(read(join(stageDir,'origin.json'))),m);
            for(const [f,s] of Object.entries(files(m)))if(f.startsWith('src/'))assert.equal(read(join(stageDir,f)),s);
            report.candidate=stageDir;
            report.artifacts=readdirSync(join(stageDir,'target/out'));
            console.log('Candidate',stageDir,report.synthesis);
            stage('candidate');
            return;
        }
        stage('register');
        const lockfile=read('package-lock.json');
        const updated=JSON.parse(lockfile);
        const {name,version,license}=JSON.parse(read(join(stageDir,'package.json')));
        assert(!updated.packages[dir]&&!updated.packages['node_modules/'+name]&&!existsSync(dir));
        updated.packages[dir]={name,version,license};
        updated.packages['node_modules/'+name]={resolved:dir,link:true};
        // A recently executed MSVC image can remain locked. Never promote a build tree.
        const clean=mkdtempSync(resolve('target/ready-'));
        mkdirSync(join(clean,'src'));
        mkdirSync(join(clean,'target/out'),{recursive:true});
        for(const file of ['Cargo.toml','Cargo.lock','package.json',...(m?['origin.json']:[]),
             ...readdirSync(join(stageDir,'src')).map(f=>'src/'+f),
             ...readdirSync(join(stageDir,'target/out')).map(f=>'target/out/'+f)]){
            copyFileSync(join(stageDir,file),join(clean,file));
        }
        for(let i=0;;i++){
            try{renameSync(clean,dir);break;}
            catch(e){
                if(!['EPERM','EBUSY','EACCES'].includes(e.code)||i===5||existsSync(dir))throw e;
                await new Promise(r=>setTimeout(r,100*(i+1)));
            }
        }
        try{
            writeFileSync('package-lock.json',encode(updated));
            run(root,process.execPath,'tools/validate.mjs');
            if(m){
                verify(id,m);
                if(report.revisions)writeFileSync(dir+'/development.json',encode({source:report.source,revisions:report.revisions}));
            }
        }catch(e){
            writeFileSync('package-lock.json',lockfile);
            renameSync(dir,clean);
            throw e;
        }
        report.artifacts=readdirSync(dir+'/target/out');
        stage('ready');
    }catch(e){report.error=e.message;stage('failed');throw e;}
    finally{closeSync(lock);unlinkSync(guard);}
}
async function wizard(){
    const entries=existsSync(join(games,'manifest.json')) ? list().filter(g=>!g.installed):[];
    const supported=entries.filter(g=>g.ready);
    console.table(entries.map(g=>({game:g.id,name:g.title,status:g.ready?'可生成 · '+(g.analysis?.kind||'投影解谜'):g.reason})));
    console.log('输入 new 从 SDK 示例创建可编辑的独立驱动，或选择已审核规则自动生成。');
    if(!process.stdin.isTTY)return;
    const rl=createInterface({input:process.stdin,output:process.stdout});
    try{
        const id=(await rl.question('选择可生成的游戏 ID（回车取消） ')).trim();
        if(!id)return;
        if(id==='new'){
            const key=(await rl.question('新插件 ID ')).trim();
            const title=(await rl.question('游戏名 ')).trim();
            if((await rl.question('创建并编译救援示例 games/'+key+'？[y/N] ')).toLowerCase()==='y')await generate(key,title);
            return;
        }
        const g=supported.find(g=>g.id===id);
        assert(g,'未识别受支持的规则');
        const model=g.analysis?fromSource(g):await compile(inspect(games,id),id,g.title);
        console.log(g.title,model.contract,'权限 game.window / presentation.suggest，输出 games/'+id);
        if((await rl.question('生成并编译测试？[y/N] ')).toLowerCase()==='y')await generate(id);
    }finally{rl.close();}
}
const [mode,id]=process.argv.slice(2);
if(mode==='--game')await generate(id);
else if(mode==='--evolve')await generate(id,undefined,true);
else if(mode==='--new')await generate(id,process.argv[4]||'');
else if(mode==='--inspect'){
    assert(slug(id));console.log(encode(analyze(games,id)));
}
else if(mode==='--scan')console.log(encode(list().filter(g=>!g.installed||g.ready)));
else if(mode==='--list')console.log(encode(list().filter(g=>!g.installed)));
else if(mode==='--verify'){
    const generated=readdirSync('games').filter(s=>slug(s)&&existsSync('games/'+s+'/origin.json'));
    assert(generated.length);
    for(const s of generated){
        const g=id?list(s)[0]:null;
        if(id)assert(g?.ready);
        if(g?.analysis){
            const live=fromSource(g);
            const m=JSON.parse(read('games/'+s+'/origin.json'));
            verify(s,live.rooms?live:{...live,hold:m.hold,...(m.flag?{flag:m.flag}:{})});
        }else verify(s,id?await compile(inspect(games,s),s,g.title):null);
    }
}else{assert(!mode);await wizard();}
