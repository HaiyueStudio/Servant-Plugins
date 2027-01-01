// Exercise trusted, locally compiled driver builds. Never run a downloaded binary here.
import {execFileSync} from 'node:child_process';
import {resolve} from 'node:path';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const out=resolve('evidence','debug');
mkdirSync(out,{recursive:true});
const request=resolve(out,'request.json');
function run(id,p){
    writeFileSync(request,JSON.stringify(p));
    return JSON.parse(execFileSync(resolve('games',id,'target/release/driver.exe'),['--standalone','--input',request],{timeout:10000,windowsHide:true}))[0];
}
const [id,runner]=['dafeiyu','whale-maker'];
const parameters=run(id,{op:'train',api:1,budget:2048,current:null});
const grid=run(id,{op:'explore',parameters});
const baseline=run(id,{op:'explore',parameters:null});
for(const [i,q] of grid.entries()){
    assert(q.solved&&q.frames.length===q.actions.length+1&&q.expanded<=baseline[i].expanded);
    q.before=baseline[i].expanded;
}
const courses=[1,17,43,64].map(seed=>run(runner,{op:'explore',seed}));
assert(courses.every(q=>q.solved));
for(const [slug,data] of [[id,grid],[runner,courses]]){
    const origin=JSON.parse(readFileSync('games/'+slug+'/origin.json'));
    writeFileSync(resolve(out,slug+'.json'),JSON.stringify({digest:origin.digest,data}));
    console.log(slug,data.map(q=>[q.level||q.seed,q.before||q.gaps.map(g=>g[1]),q.expanded||q.holds]));
}
