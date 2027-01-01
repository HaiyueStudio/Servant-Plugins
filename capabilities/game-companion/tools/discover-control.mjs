import {entries,collect,ts} from './analyze-games.mjs';
import './race-compiler.js';
import './blade-compiler.js';
import './arena-compiler.js';
import './cube-compiler.js';
import './table-compiler.js';
import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';
export function inspect(input){
  const matches=[];
  for (const [family,compiler] of [['road',RaceCompiler],['sweep',BladeCompiler],['dual',ArenaCompiler],['reversible',CubeCompiler],['actuator',TableCompiler]]){
    try{matches.push({family,graph:compiler.discover(ts,input)})}
    catch(e){if(!e.message.endsWith(' 0')&&!e.message.endsWith('(0)'))throw e}
  }
  if(matches.length>1)throw Error('ambiguous control family');
  return matches[0]??null;
}
export function scan(){
  return entries.map(e=>{
    try{
      const input=collect(e);
      const binding=inspect(input);
      return {id:e.id,files:Object.keys(input.files).length,status:binding?'review':'unsupported',...binding};
    }catch(e2){return {id:e.id,status:'rejected',reason:e2.message.slice(0,100)}}
  });
}
if(resolve(process.argv[1])===fileURLToPath(import.meta.url))console.log(JSON.stringify(scan(),null,2));
