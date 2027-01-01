// Trusted release step only. No Rollup hooks or repo scripts run on a user's device.
import {ts,entries,games,project,collect} from './analyze-games.mjs';
import {writeFileSync,mkdirSync,copyFileSync,existsSync} from 'node:fs';
import {resolve,dirname,relative} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
const e=entries.find(e=>e.id===process.argv[2]);
assert(e,'select an approved game from manifest');
const {files,entry}=collect(e);
const graph=AdapterCompiler.analyze(ts,files,entry);
const source={entry,files:Object.fromEntries([entry,graph.bootstrap,graph.controllerFile,graph.rules].map(k=>[k,files[k]]))};
const expected=AdapterCompiler.compile(ts,source);
const out=resolve(project,'assets/source');
mkdirSync(out,{recursive:true});
const kit={id:'local.'+e.id.split('-')[0],name:e.title.split(' · ')[0],game:e.id,goal:'优先替我旋转拼块',bonus:0,donor:'local.calendar',source,data:{features:[],train:[],hold:[]}};
assert(Buffer.byteLength(JSON.stringify(kit))<220*1024);
writeFileSync(resolve(out,'kit.json'),JSON.stringify(kit));
writeFileSync(resolve(out,'expected.json'),JSON.stringify(expected));
const sdk=resolve(games,'../node_modules/typescript');
for(const f of ['LICENSE.txt','ThirdPartyNoticeText.txt','lib/typescript.js'])copyFileSync(resolve(sdk,f),resolve(out,f.split('/').at(-1)));
const resources=[];
function include(file,mime){
  assert(/^[a-zA-Z0-9_./-]+$/.test(file)&&!file.includes('..'));
  const target=resolve(out,file);
  mkdirSync(dirname(target),{recursive:true});
  copyFileSync(resolve(games,e.id,file),target);
  resources.push('"/'+file+'"=>("'+mime+'",include_bytes!("'+file+'") as &[u8]),');
}
include('index.html','text/html; charset=utf-8');
if(existsSync(resolve(games,e.id,'hya-import.worker.js')))include('hya-import.worker.js','text/javascript');
for(const f of e.assets){
  assert(f.startsWith(e.id+'/'));
  const type={png:'image/png',svg:'image/svg+xml',wav:'audio/wav',hya:'application/octet-stream'}[f.split('.').at(-1)];
  if(type)include(f.slice(e.id.length+1),type);
}
writeFileSync(resolve(out,'resources.rs'),'match path {\n'+resources.join('\n')+'\n_=>return None,\n}');
process.chdir(resolve(games,'..'));
process.env.GAME_FILTER=e.id;
const {rollup}=createRequire(resolve('package.json'))('rollup');
const configs=(await import(pathToFileURL(resolve('rollup.config.js')))).default;
const {output,...options}=configs.find(c=>c.input.replaceAll('\\','/').endsWith(e.entry))??configs[0];
assert(options.input.replaceAll('\\','/').endsWith(e.entry));
options.plugins=options.plugins.filter(p=>p.name!=='haiyue-mountable-game');
let patched=false;
options.plugins.push({name:'source-family',transform(code,file){
  if(file.replaceAll('\\','/').endsWith('/'+e.id+'/ui/JigsawHud.ts')){
    const rotated=code.replace(/(id:\s*'mode',\s*value:\s*)'fixed'/,"$1'rotate'");
    assert.notEqual(rotated,code);
    return {code:rotated,map:null};
  }
  if(!file.replaceAll('\\','/').endsWith('/'+e.id+'/'+graph.bootstrap))return;
  const rules='./'+relative(dirname(graph.bootstrap),graph.rules).replaceAll('\\','/').replace(/\.ts$/,'');
  patched=true;
  return {code:code+'\nimport * as api from "'+rules+'";globalThis.__desk={game:'+graph.receiver+',rules:api};',map:null};
}});
const bundle=await rollup(options);
assert(patched);
const {output:[chunk]}=await bundle.generate({...output,sourcemap:'hidden'});
writeFileSync(resolve(out,'bundle.js'),chunk.code);
await bundle.close();
console.log('PASS',e.id,graph,chunk.code.length);
