// The collector supplies already redacted text. No credential or platform API is needed here.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {join,isAbsolute} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {mkdirSync,copyFileSync,writeFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {checkFeed,feedBatch,feedManifest} from './feed.mjs';

export function collectorBatch(sequence,items){
  assert(Number.isSafeInteger(sequence) && sequence>0 && Array.isArray(items));
  const batch={baseline:sequence===1,next_cursor:String(sequence),items:items.map(item=>{
    assert(Number.isSafeInteger(item.revision) && item.revision>0);
    const evidence=item.evidence.map(value=>{
      assert(typeof value==='string' && value.trim());
      return 'ref-'+createHash('sha256').update(value,'utf8').digest('hex');
    });
    // A new wire revision for the change to opaque evidence. Always pass original source revisions.
    return {...item,evidence,revision:item.revision*2+1};
  })};
  feedBatch(batch);
  return batch;
}

export function submitPage(host,{id,account,area,secret,sequence,items}){
  assert(isAbsolute(host));
  const input=JSON.stringify({id,account,area,secret,sequence,batch:collectorBatch(sequence,items)});
  assert(Buffer.byteLength(input)<=262144);
  const result=spawnSync(host,['--feed-import'],{input,timeout:15000,windowsHide:true,stdio:['pipe','ignore','ignore']});
  if(result.status!==0)throw new Error('Import not confirmed. Check binding and sequence before retrying.');
}

export function buildCollector(id,version,destination){
  const m=feedManifest({manifest_version:1,id,version,target:'x86_64-pc-windows-msvc',entry:'servant-feed.exe',
    args:['--stdio'],protocol:{min:1,max:1},provides:[{name:'work.feed',major:1,method:'feed.poll'}],
    activation:'on_demand',requires:[],permissions:[],state_schema:1,collector_input:true});
  const cwd=fileURLToPath(new URL('./collector/',import.meta.url));
  const r=spawnSync('cargo',['build','--release','--locked','--target-dir','target'],{cwd,stdio:'inherit'});
  assert.equal(r.status,0);
  mkdirSync(destination);
  copyFileSync(join(cwd,'target/release',m.entry),join(destination,m.entry));
  writeFileSync(join(destination,'plugin.json'),JSON.stringify(m));
  checkFeed(destination);
}
if(import.meta.main ?? (process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href)){
  const [, ,command,id,version,out]=process.argv;
  assert.equal(command,'build');
  buildCollector(id,version,out);
}
