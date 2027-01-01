// Offline release adapter for a reviewed game's Rollup build.
import {project,games,entries,ts,collect} from './analyze-games.mjs';
import {resolve,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import {mkdirSync,writeFileSync,copyFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
const e=entries.find(x=>x.id==='glass-rush');
const input=collect(e),full=SkillCompiler.compile(ts,input),g=full.graph;
assert.equal(g.family,'orbit');
const source={entry:g.entry,files:Object.fromEntries([g.entry,g.rules].map(k=>[k,input.files[k]]))};
const artifact=SkillCompiler.compile(ts,source);
assert.deepEqual(artifact,full);
const out=resolve(project,'assets/orbit');
mkdirSync(out,{recursive:true});
const kit={id:'local.glass',game:e.id,name:e.title.split(' / ')[0],goal:'过门时多留安全距离',bonus:1,source,data:{features:[],train:[],hold:[]}};
writeFileSync(resolve(out,'kit.json'),JSON.stringify(kit));
writeFileSync(resolve(out,'expected.json'),JSON.stringify(artifact));
const assets=[];
function include(file,mime){
  assert(/^[A-Za-z0-9_.\/-]+$/.test(file)&&!file.includes('..'));
  const dst=resolve(out,file);mkdirSync(dirname(dst),{recursive:true});
  copyFileSync(resolve(games,e.id,file),dst);
  assets.push('"/'+file+'"=>("'+mime+'",include_bytes!("'+file+'") as &[u8]),');
}
include('index.html','text/html; charset=utf-8');
for(const f of e.assets){
  assert(f.startsWith(e.id+'/'));
  if(f.endsWith('.svg')||f.endsWith('.wav'))include(f.slice(e.id.length+1),f.endsWith('.wav')?'audio/wav':'image/svg+xml');
}
writeFileSync(resolve(out,'resources.rs'),'match path {\n'+assets.join('\n')+'\n_=>return None,\n}');
process.chdir(resolve(games,'..'));
process.env.GAME_FILTER=e.id;
const {rollup}=createRequire(resolve('package.json'))('rollup');
const configs=(await import(pathToFileURL(resolve('rollup.config.js')))).default;
const {output,...options}=configs.find(c=>c.input.replaceAll('\\','/').endsWith(e.entry));
options.plugins=options.plugins.filter(p=>p.name!=='haiyue-mountable-game');
let hooks=0;
options.plugins.push({name:'orbit-input',transform(code,file){
  if(!file.replaceAll('\\','/').endsWith('/'+e.entry))return;
  // Add a virtual axis at the normal input boundary. Real held controls take priority.
  const sf=ts.createSourceFile(file,code,ts.ScriptTarget.Latest,true,ts.ScriptKind.JS);
  function walk(n){
    if(ts.isCallExpression(n)&&n.expression.getText()===g.update&&n.arguments[0].getText()===g.controller){
      const a=n.arguments[2];
      const expression=a.getText();
      assert(expression.includes(g.axis));
      code=code.slice(0,a.pos)+expression.replace(new RegExp('\\b'+g.axis+'\\b'),
        '(globalThis.petAxis?.('+[g.controller,g.dt,g.axis,g.keys+'.size','pointers.size'].join(',')+') ?? '+g.axis+')')+code.slice(a.end);
      hooks++;
    }
    ts.forEachChild(n,walk);
  }
  walk(sf);
  return {code:code+'\nimport * as rules from "./'+g.rules.replace(/\.ts$/,'')+'";globalThis.__pilot={get state(){return '+g.controller+'},action:'+g.action+',rules};',map:null};
}});
const bundle=await rollup(options);
assert.equal(hooks,1);
const {output:[chunk]}=await bundle.generate({...output,sourcemap:'hidden'});
writeFileSync(resolve(out,'bundle.js'),chunk.code);
await bundle.close();
console.log('PASS',e.id,chunk.code.length,artifact.repairs);
