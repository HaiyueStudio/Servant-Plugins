// Read only TypeScript text. Never import game code, tsconfig, plugins or package scripts.
import {readFileSync,lstatSync,mkdirSync,writeFileSync,existsSync} from 'node:fs';
import {dirname,resolve,relative,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createRequire} from 'node:module';
import './source-compiler.js';
import './skill-compiler.js';
export const project=fileURLToPath(new URL('..',import.meta.url));
export const games=resolve(project,'../../../Games/games');
export const ts=createRequire(resolve(games,'../package.json'))('typescript');
const read=(path,limit)=>{
  const s=lstatSync(path);if(s.isSymbolicLink()||!s.isFile()||s.size>limit)throw Error('invalid source file');
  return readFileSync(path,'utf8').replace(/\r\n/g,'\n');
};
export const entries=JSON.parse(read(resolve(games,'manifest.json'),2**20)).entries;
export function collect(e){
  if(!/^[a-z0-9-]+$/.test(e.id))throw Error('invalid game id');
  const root=resolve(games,e.id);
  if(lstatSync(root).isSymbolicLink())throw Error('linked root');
  const files=Object.create(null);let bytes=0;
  function load(path){
    const local=relative(root,path);
    if(local.startsWith('..')||!local||/[:<>]/.test(local)||!path.endsWith('.ts'))return;
    const key=local.split(sep).join('/');
    if(Object.hasOwn(files,key)||!existsSync(path))return;
    let dir=root;
    for(const part of key.split('/').slice(0,-1)){
      dir=resolve(dir,part);if(lstatSync(dir).isSymbolicLink())throw Error('linked subdir');
    }
    if(Object.keys(files).length>=128)throw Error('graph too large');
    const text=read(path,512*1024);bytes+=Buffer.byteLength(text);
    if(bytes>3*1024*1024)throw Error('source budget exceeded');
    files[key]=text;
    for(const {fileName} of ts.preProcessFile(text,true,true).importedFiles){
      if(fileName.startsWith('.'))load(resolve(dirname(path),fileName.replace(/\.(js|ts)$/,'')+'.ts'));
    }
  }
  const main=resolve(games,e.entry);load(main);
  return {entry:relative(root,main).split(sep).join('/'),files};
}
if(process.argv[1] && resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  const id=process.argv[2],out=process.argv[3];let ok=0;
  for(const e of entries.filter(e=>!id||e.id===id)){
    try{
      const data=collect(e);let artifact;
      try{artifact=SkillCompiler.compile(ts,data)}
      catch(error){if(!error.message.includes('暂不支持'))throw error;artifact=AdapterCompiler.compile(ts,data)}
      console.log('MATCH',e.id,JSON.stringify(artifact.graph));
      if(id&&out){
        mkdirSync(out,{recursive:true});
        for(const [file,body] of [['adapter.ts',artifact.source],['adapter.js',artifact.js],['graph.json',JSON.stringify(artifact.graph,null,2)]]){
          writeFileSync(resolve(out,file),body);
        }
      }
      ok++;
    }catch(e2){console.log('SKIP',e.id,e2.message.slice(0,130))}
  }
  console.log('SUPPORTED',ok,'manifest games',entries.length);
  if(!ok)process.exitCode=1;
}
