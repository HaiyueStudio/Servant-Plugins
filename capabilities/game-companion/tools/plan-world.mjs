// Generate a reviewable draft entirely from a source graph. No titles, package scripts or imports from the target.
import {entries,collect,ts} from './analyze-games.mjs';
import {inspect} from './discover-control.mjs';
import {explore} from './explore-world.mjs';
import {inject} from './control-hooks.mjs';
import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
const hash=x=>createHash('sha256').update(x).digest('hex');
export function draft(input){
  const binding=inspect(input),survey=explore(input);
  const common={format:'pet.draft/v1',permission:'review-only',fingerprint:hash(JSON.stringify(input)),...survey};
  if(!binding)return {...common,status:survey.graphs.length?'transition-review':'inputs-only'};
  const {family,graph}=binding;
  const compiler={dual:ArenaCompiler,road:RaceCompiler,sweep:BladeCompiler,reversible:CubeCompiler,actuator:TableCompiler}[family];
  const artifact=compiler.compile(ts,input);
  const hooks=[graph.boot,graph.file].map(file=>{
    const raw=input.files[file];
    const bound=inject(raw,file,binding);
    if(!bound||bound===raw)throw Error('missing binding');
    const module=ts.createSourceFile(file,bound,ts.ScriptTarget.Latest,true);
    if(module.parseDiagnostics.length)throw Error('invalid binding');
    return {file,source:hash(raw),bound:hash(bound)};
  });
  return {...common,status:'binding-review',family,hooks,artifact};
}
if(resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  const id=process.argv[2],list=entries.filter(e=>!id||e.id===id);
  if(!list.length)throw Error('unknown manifest entry');
  const result=list.map(e=>{
    try{
      const p=draft(collect(e));
      if(id)return p;
      return {id:e.id,status:p.status,family:p.family,graph:p.artifact?.graph,diagnostics:p.artifact?.diagnostics,hooks:p.hooks,plans:p.graphs.reduce((n,g)=>n+g.plans.length,0)};
    }catch(error){process.exitCode=1;return {id:e.id,status:'rejected',reason:error.message}}
  });
  console.log(JSON.stringify(id?result[0]:result,null,2));
}
