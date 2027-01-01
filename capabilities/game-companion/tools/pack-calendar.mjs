// Use the game's real Rollup build, rules and rendering. Add the local bridge only to Pet's copy.
import {fileURLToPath,pathToFileURL} from 'node:url';
import {readFileSync,writeFileSync,mkdirSync,copyFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
const pet=fileURLToPath(new URL('..',import.meta.url));
const out=resolve(pet,'assets/calendar');
mkdirSync(out,{recursive:true});
process.chdir(resolve(pet,'../../../Games'));
const id='triangle-calendar-puzzle';
process.env.GAME_FILTER=id;
const game=resolve('games',id);
const rules=await import(pathToFileURL(resolve(game,'rules/triangleCalendarLogic.ts')));
const cells=rules.positionBoardCells(rules.createTriangleCalendarBoard(),{x:600,y:154},62);
const rows=[];
const empty=new Set();
rules.TRIANGLE_CALENDAR_PIECES.forEach((part,i)=>{
  const seen=new Set();
  for(const flip of [false,true])for(let rot=0;rot<6;rot++){
    const shape=rules.orientTrianglePiece(part,rot,flip,62);
    for(const pos of cells){
      const keys=rules.matchPieceAtAnchor(shape,pos,cells,empty,empty);
      if(!keys)continue;
      const mask=keys.reduce((m,k)=>m|1n<<BigInt(cells.findIndex(p=>p.key===k)),1n<<(50n+BigInt(i)));
      if(seen.has(mask))continue;
      seen.add(mask);
      assert(Number.isSafeInteger(Number(mask&((1n<<50n)-1n))));
      rows.push([i,rot,flip,pos.x,pos.y,Number(mask&((1n<<50n)-1n))]);
    }
  }
});
assert.equal(cells.length,50);assert(rows.length>300);
writeFileSync(resolve(out,'rows.json'),JSON.stringify({keys:cells.map(x=>x.key),rows}));
copyFileSync(resolve(game,'index.html'),resolve(out,'index.html'));
console.log('exported',rows.length,'legal oriented placements from',id);
const {rollup}=createRequire(resolve('package.json'))('rollup');
const [config]= (await import(pathToFileURL(resolve('rollup.config.js')))).default;
const {output,...options}=config;
// The native WebView owns the page lifecycle. Omit the separate website mounting wrapper.
options.plugins=options.plugins.filter(p=>p.name!=='haiyue-mountable-game');
let patched=false;
options.plugins.push({name:'pet-cooperation',transform(code,file){
  if(!file.replaceAll('\\','/').endsWith('/triangle-calendar-puzzle/app/bootstrap.ts'))return;
  assert(code.includes('const game = new TriangleCalendarGame'));
  patched=true;
  return {code:code+'\n'+readFileSync(resolve(pet,'tools/calendar-bridge.js'),'utf8'),map:null};
}});
const bundle=await rollup(options);
assert(patched);
const {output:[chunk]}=await bundle.generate({...output,sourcemap:'hidden'});
writeFileSync(resolve(out,'bundle.js'),chunk.code);
await bundle.close();
console.log('PASS original Haiyue game + local co-play bridge');
