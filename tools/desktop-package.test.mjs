import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync, mkdirSync,writeFileSync,readFileSync,existsSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
const tools=fileURLToPath(new URL('.',import.meta.url));
test('ordinary desktop extension packages, registers and unregisters', {skip:process.platform!=='win32'},()=>{
  const dir=mkdtempSync(join(tmpdir(),'servant-desktop-'));
  try{
    const cwd=join(dir,'notes');
    const exe='dist/servant-notes.exe';
    const pkg={private:true,name:'@servant/notes',version:'1.2.3',servant:{
      api:1,id:'notes',kind:'capability',runtime:'native',entry:exe,files:[exe,'dist/help.txt']}};
    mkdirSync(join(cwd,'dist'),{recursive:true});
    writeFileSync(join(cwd,'package.json'),JSON.stringify(pkg));
    writeFileSync(join(cwd,'dist/help.txt'),'help');
    writeFileSync(join(cwd,'sample.cs'),String.raw`using System;
using System.Web.Script.Serialization;
using System.Collections.Generic;
class Notes {
  public static void Main(){
    var json=new JavaScriptSerializer();
    string line;
    while((line=Console.ReadLine())!=null){
      var req=json.Deserialize<Dictionary<string,object>>(line);
      var method=(string)req["method"];
      object result=new Dictionary<string,object>();
      if(method=="initialize")
        result=new {id="notes",version="1.2.3",protocol=1,services=new[]{"desktop.extension/v1"}};
      Console.WriteLine(json.Serialize(new{jsonrpc="2.0",id=req["id"],result}));
      if(method=="shutdown")break;
    }
  }
}`);
    const run=(bin,args,success=true)=>{
      const r=spawnSync(bin,args,{cwd,env:{...process.env,LOCALAPPDATA:dir},encoding:'utf8',timeout:30000});
      assert.equal(r.status===0,success,r.error?.message??(r.stdout+r.stderr));
      return r.stdout;
    };
    run(join(process.env.SystemRoot,'Microsoft.NET/Framework64/v4.0.30319/csc.exe'),
      ['/nologo','/r:System.Web.Extensions.dll','/out:'+exe,'sample.cs']);
    run('pwsh',['-NoProfile','-File',join(tools,'pack.ps1'),'-OutputDir',dir]);
    const target=join(dir,'unpacked','notes');
    run('tar',['-xf',join(dir,'notes-1.2.3.zip'),'-C',mkdir(dir)]);
    const register=join(tools,'desktop-register.mjs');
    run(process.execPath,[register,'register',target]);
    const file=join(dir,'HaiyuePet/extensions/notes.json');
    assert.equal(JSON.parse(readFileSync(file)).executable,join(target,exe));
    if(process.env.SERVANT_TEST_HOST) {
      assert.match(run(process.env.SERVANT_TEST_HOST,['--extension-test','notes']),/PASS notes/);
    }
    run(process.execPath,[register,'unregister',target]);
    assert(!existsSync(file));
    writeFileSync(join(target,'dist/help.txt'),'tampered');
    run(process.execPath,[register,'register',target],false);
    assert(!existsSync(file));
  } finally{rmSync(dir,{recursive:true,force:true});}
});
function mkdir(root){
  const path=join(root,'unpacked');
  mkdirSync(path);
  return path;
}
