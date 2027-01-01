import {teamRules,teamView} from './team-hooks.mjs';
import {project,games,entries,ts,collect} from './analyze-games.mjs';
import './world-compiler.js';
import {resolve,dirname} from 'node:path';
import {inject} from './control-hooks.mjs';
import {tmpdir} from 'node:os';
import {mkdtempSync,readdirSync,rmSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {mkdirSync,writeFileSync,copyFileSync,readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
let id=process.argv[2];
if(id==='--discover'){
  const {scan}=await import('./discover-control.mjs');
  const matches=scan().filter(x=>x.status==='review'&&x.family===process.argv[3]);
  assert.equal(matches.length,1,'need one reviewed match');
  id=matches[0].id;
  console.log('DISCOVER',id,matches[0].graph.controller);
}
const maze=id==='gravity-maze';
const ink=id==='ink-pinball';
const race=id==='neon-circuit';
const table=id==='pinball';
const cube=id==='rubiks-cube';
const arena=id==='ak47-range';
const fruit=id==='fruit-ninja';
if(race||fruit||arena||cube||table)await import('./discover-control.mjs');
assert(table||cube||arena||fruit||race||ink||maze||id==='sky-strike');
if(ink)await import('./ink-compiler.js');
const e=entries.find(x=>x.id===id),input=collect(e);
const discovered=race||fruit||arena||cube||table?(await import('./discover-control.mjs')).inspect(input):null;
if(race||fruit||arena||cube||table)assert.equal(discovered?.family,table?'actuator':cube?'reversible':arena?'dual':fruit?'sweep':'road');
const binding=discovered?.graph;
const names=binding?[input.entry,binding.boot,binding.file,binding.rules,binding.sessionFile].filter(Boolean):ink?['main.ts','game/InkPinballGame.ts','input/InkInput.ts']:maze?['main.ts','game/GravityMazeGame.ts','rules/MazeRules.ts','input/MazeTiltSystem.ts','rules/MazeConfig.ts']:['main.ts','game/SkyStrikeGame.ts','rules/rules.ts'];
const source={entry:input.entry,files:Object.fromEntries(names.map(f=>[f,input.files[f]]))};
const compiler=table?TableCompiler:cube?CubeCompiler:arena?ArenaCompiler:fruit?BladeCompiler:race?RaceCompiler:ink?InkCompiler:WorldCompiler;
const artifact=compiler.compile(ts,source);
assert.deepEqual(compiler.compile(ts,input),artifact);
const name=table?'paper':cube?'cube':arena?'arena':fruit?'fruit':race?'race':ink?'ink':maze?'maze':'strike',reference=resolve(project,'assets',name);
const check=process.argv.includes('--verify');
const out=check?mkdtempSync(resolve(tmpdir(),'pet-bind-')):reference;
if(check&&dirname(out)===resolve(tmpdir()))process.once('exit',()=>rmSync(out,{recursive:true,force:true}));
mkdirSync(out,{recursive:true});
const kit={id:'local.'+name,game:id,name:fruit?'水果忍者':ink?'墨游·龙鲤':e.title,goal:table?'预判落点并及时回击':cube?'从当前盘面合成还原动作':arena?'提高命中并保持生命':fruit?'优先安全连切':race?'提高安全巡航速度':ink?'高速来球提前挥板':maze?'弯道提前减速':'优先预判高速目标',bonus:1,source,data:{features:[],train:[],hold:[]}};
const raw=JSON.stringify(kit);
assert(Buffer.byteLength(raw)<225*1024);
writeFileSync(resolve(out,'kit.json'),raw);
writeFileSync(resolve(out,'expected.json'),JSON.stringify(artifact));
const resources=[];
function include(file,mime){
  assert(/^[A-Za-z0-9_./-]+$/.test(file)&&!file.includes('..'));
  const dst=resolve(out,file);mkdirSync(dirname(dst),{recursive:true});
  if(file==='index.html')writeFileSync(dst,readFileSync(resolve(games,id,file),'utf8').replace('./dist/bundle.js','./bundle.js'));
  else copyFileSync(resolve(games,id,file),dst);
  resources.push('"/'+file+'"=>("'+mime+'",include_bytes!("'+file+'") as &[u8]),');
}
if(ink)copyFileSync(resolve(games,id,'THIRD_PARTY_NOTICES.md'),resolve(out,'THIRD_PARTY_NOTICES.txt'));
include('index.html','text/html; charset=utf-8');
for(const asset of e.assets){
  assert(asset.startsWith(id+'/'));
  if(arena&&asset.endsWith('.glb'))continue;
  const mime={jpg:'image/jpeg',bin:'application/octet-stream',gltf:'model/gltf+json',glb:'model/gltf-binary',png:'image/png',css:'text/css',otf:'font/otf',json:'application/json',rgba:'application/octet-stream',wav:'audio/wav',txt:'text/plain'}[asset.split('.').at(-1)];
  if(mime)include(asset.slice(id.length+1),mime);
}
writeFileSync(resolve(out,'resources.rs'),'match path {\n'+resources.join('\n')+'\n_=>return None,\n}');
process.chdir(resolve(games,'..'));
process.env.GAME_FILTER=id;
const {rollup}=createRequire(resolve('package.json'))('rollup');
const configs=(await import(pathToFileURL(resolve('rollup.config.js')))).default;
const {output,...options}=configs.find(c=>c.input.replaceAll('\\','/').endsWith(e.entry));
options.plugins=options.plugins.filter(p=>p.name!=='haiyue-mountable-game');
let bound=false;const hooks=new Set();
options.plugins.push({name:'world-binding',transform(code,file){
  if(discovered){
    const path=file.replaceAll('\\','/');
    if(arena&&path.endsWith('/'+id+'/'+binding.rules))return {code:teamRules(code),map:null};
    const target=[binding.file,binding.boot].find(f=>path.endsWith('/'+id+'/'+f));
    if(!target)return;
    assert(!hooks.has(target),'duplicate module '+target);
    const raw=inject(code,target,discovered);
    const patched=arena&&target===binding.file?teamView(raw):raw;
    hooks.add(target);
    bound=hooks.size===2;
    return {code:patched,map:null};
  }
  if(!file.replaceAll('\\','/').endsWith('/'+e.entry))return;
  if(ink){
    const marker='void game.init(canvas).then(async () => {';
    assert(code.includes(marker));
    bound=true;
    return {code:code.replace(marker,marker+'\nglobalThis.__world={game};const frame=game.frame.bind(game);game.frame=dt=>{globalThis.worldTick?.(dt*1000);frame(dt)};document.body.dataset.renderStatus="passed";'),map:null};
  }
  const marker=maze?'engine.switchScene(scene);':'await game.init();';
  assert(code.includes(marker));
  const scope=maze?'game,engine,tilt,ballTransform,physics,ballBody,config':'game,engine';
  code=code.replace(marker,marker+'\nglobalThis.__world={rules,'+scope+'};');
  if(maze)code=code.replace(marker,marker+'\nengine.on("after-update",e=>globalThis.worldTick?.(e.detail.delta));');
  else{
    assert(code.includes('game.update(delta);'));
    code=code.replace('game.update(delta);','globalThis.worldTick?.(delta); game.update(delta); globalThis.worldRelease?.();');
  }
  bound=true;
  return {code:code+'\nimport * as rules from "./'+artifact.graph.rules.replace(/\.ts$/,'')+'";'+(maze?'\nimport * as config from "./rules/MazeConfig";':''),map:null};
}});
const bundle=await rollup(options);
assert(bound);
const {output:chunks}=await bundle.generate({...output,inlineDynamicImports:true,sourcemap:'hidden'});
assert.equal(chunks.filter(x=>x.type==='chunk').length,1);
writeFileSync(resolve(out,'bundle.js'),chunks[0].code);
await bundle.close();
if(check)for(const f of readdirSync(out,{recursive:true,withFileTypes:true})){
  if(!f.isFile())continue;
  const file=resolve(f.parentPath,f.name);
  const shipped=resolve(reference,file.slice(out.length+1));
  assert(readFileSync(file).equals(readFileSync(shipped)),'regenerated asset differs '+shipped);
}
console.log('PASS',id,Buffer.byteLength(raw),chunks[0].code.length,artifact.repairs);
