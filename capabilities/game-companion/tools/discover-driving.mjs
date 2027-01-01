// No game modules or build hooks are run by discovery. Only inspect local manifest sources.
import {entries,collect,ts} from './analyze-games.mjs';
import './race-compiler.js';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

export function search(){
  return entries.map(({id,entry,title})=>{
    try{
      const input=collect({id,entry});
      const files=Object.keys(input.files).length;
      if(!Object.values(input.files).some(s=>s.includes('headingOffset')&&s.includes('lateral')))
        return {id,files,status:'no road-relative pose'};
      const graph=RaceCompiler.discover(ts,input);
      return {id,title,files,entry,status:'review',graph};
    }catch(e){return {id,status:'skipped',reason:e.message.slice(0,110)}}
  });
}
if(resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  console.log(JSON.stringify(search(),null,2));
}
