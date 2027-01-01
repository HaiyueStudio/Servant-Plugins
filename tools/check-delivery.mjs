// Real, offline-repeatable HTTP lifecycle. Serve only the pinned Pong test releases.
import assert from 'node:assert/strict';
import {mkdtempSync,cpSync,appendFileSync,readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {json,root} from './validate.mjs';

const work=mkdtempSync(join(tmpdir(),'servant-delivery-'));
const host=resolve(process.argv[2] || '../Servant/dist/HaiyuePet.exe');
const dist=join(root,'dist');
const catalog=readFileSync(join(dist,'catalog.json'));
const {plugins}=JSON.parse(catalog);
const play=plugins.find(p=>p.id==='play');
const pong=plugins.find(p=>p.id==='game.pong');
const sha=b=>createHash('sha256').update(b).digest('hex');
async function run(cwd,...args) {
  const child=spawn('pwsh',['-NoProfile',...args],{cwd,stdio:'inherit',windowsHide:true,env:{...process.env,PLAY_PACKAGE:archive}});
  const [code]=await once(child,'exit');
  assert.equal(code,0,'PowerShell failed');
}
const archive=join(dist,play.file);
assert.equal(sha(readFileSync(archive)),play.sha256);
await run(work,'-Command',"[IO.Compression.ZipFile]::ExtractToDirectory($env:PLAY_PACKAGE,$PWD.Path)");
cpSync(host,join(work,'HaiyuePet.exe'));
const fixture=join(work,'pong');
cpSync(join(root,'games/pong'),fixture,{recursive:true});
const pkg=json(join(fixture,'package.json'));
const [major,minor,patch]=pkg.version.split('.').map(Number);
const version=[major,minor,patch+1].join('.');
writeFileSync(join(fixture,'package.json'),JSON.stringify({...pkg,version}));
appendFileSync(join(fixture,'content/style.css'),'\n/* delivery-test */ canvas {outline:2px solid #79bdf2; outline-offset:-2px}\n');
const out=join(work,'release');
mkdirSync(out);
await run(fixture,'-File',join(root,'tools/pack.ps1'),'-OutputDir',out);
const file=pong.id+'-'+version+'.zip';
const data=readFileSync(join(out,file));
const updated=Buffer.from(JSON.stringify({format:1,plugins:[{...pong,file,version,bytes:data.length,sha256:sha(data)}]}));
const corrupt=Buffer.from(data);
corrupt[0]^=1;
const routes=new Map([
  ['/v1/catalog.json',catalog],['/v1/'+pong.file,readFileSync(join(dist,pong.file))],
  ['/v2/catalog.json',updated],['/v2/'+file,data],
  ['/bad/catalog.json',updated],['/bad/'+file,corrupt]
]);
const requests=[];
const server=createServer((req,res)=>{
  requests.push(req.url);
  const b=routes.get(req.url);
  res.writeHead(b?200:404,{'Content-Length':b?.length??0});
  res.end(b);
});
server.listen(0,'127.0.0.1');
await once(server,'listening');
try {
  const url='http://127.0.0.1:'+server.address().port;
  await run(work,'-File','play/tools/check-extension.ps1','-HostExe',join(work,'HaiyuePet.exe'),
    '-Catalog',url+'/v1/catalog.json','-Sha256',sha(catalog),
    '-Next',url+'/v2/catalog.json','-NextSha',sha(updated),'-Broken',url+'/bad/catalog.json');
  assert.deepEqual(requests,['/v1/catalog.json','/v1/'+pong.file,'/bad/catalog.json','/bad/'+file,'/v2/catalog.json','/v2/'+file]);
  console.log('PASS HTTP on-demand, corrupted upgrade isolation, upgrade, offline rollback, uninstall',requests);
} finally {server.close()}
