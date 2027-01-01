import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
const path=process.argv[2]||'dist/HaiyuePet-Search.exe';
const root=process.argv[3]||'evidence/search';
const dest=join(root,'plugins');
const samples=[];
mkdirSync(dest,{recursive:true});
for(const game of ['mine','globe','sudoku','blocks','gems','merge','crate','tank','pong','pool','pool3','fps','mcr','ink','path','spider']){
  const log=readFileSync(join(root,'release','lab-test-'+game+'.log'),'utf8');
  const report=log.match(/PASS ([a-z0-9]+-v1) installed, reopened, active ([A-Za-z0-9]+), moved, rollback/);
  assert.equal(report?.[1],game+'-v1',game);
  const [,id,code]=report;
  const bytes=execFileSync(path,['--game-wasm',code]);
  assert(log.includes('WASM '+id+' '+bytes.length+' bytes'));
  const module=new WebAssembly.Module(bytes);
  assert.equal(WebAssembly.Module.imports(module).length,0);
  const file=id+'.wasm';
  writeFileSync(join(dest,file),bytes);
  samples.push({id,code,file,size:bytes.length,exports:WebAssembly.Module.exports(module).map(e=>e.name)});
}
writeFileSync(join(dest,'index.json'),JSON.stringify(samples,null,2)+'\n');
console.log('PASS',samples.length,'import-free plugins reproduced from verified programs');

