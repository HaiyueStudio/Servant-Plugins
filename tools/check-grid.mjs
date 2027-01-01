// Replay only key events in the supplied game's unmodified renderer and rule engine.
import {runChromeWebGpuFixture} from '../../Engine/scripts/webgpu-gate/chrome-runner.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
import {setTimeout as delay} from 'node:timers/promises';
const dir=resolve('evidence',process.argv[2]||'p07-local');
const rooms=JSON.parse(readFileSync('games/dafeiyu/origin.json')).rooms;
const paths=JSON.parse(readFileSync(dir+'/routes.json'));
assert.equal(paths.length,rooms.length);
const result=await runChromeWebGpuFixture({
    root:resolve('../Games'),fixture:'games/dafeiyu/index.html',query:{verify:1,start:'coral',autoplay:1},
    timeoutMs:120000,disableDx12InfoCollection:true,visualCapture:{viewportWidth:1200,viewportHeight:800},
    interact:async cdp=>{
        const evaluate=async expression=>{
            const {result}=await cdp.call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});
            assert.ok(!result.exceptionDetails,result.exceptionDetails?.exception?.description);
            return result.result.value;
        };
        async function wait(expr){
            for(let i=0;i<250;i++){
                if(await evaluate(expr))return;
                await delay(55);
            }
            throw Error(expr+' '+JSON.stringify(await evaluate('[__dafeiyu.current,__dafeiyu.selectedLink,__dafeiyu.state.turn,__dafeiyu.state.won]')));
        }
        const key=async k=>{
            await wait('!__dafeiyu.transition');
            const code=({R:'ArrowRight',L:'ArrowLeft',D:'ArrowDown',U:'ArrowUp'})[k]||'Enter';
            for(const type of ['keyDown','keyUp'])await cdp.call('Input.dispatchKeyEvent',{type,key:code,code});
            await delay(95);
        };
        await wait('window.__dafeiyu?.bounds.cell>15');
        const checks=[];
        for(const [i,path] of paths.entries()){
            assert.match(path,/^[RLUD]{1,48}$/);
            const id=rooms[i].key;
            await wait('__dafeiyu.current==="coral-bay"&&!__dafeiyu.transition');
            for(const a of ['','RRR','UUU','RRR','DDD'][i])await key(a);
            await wait('__dafeiyu.selectedLink==='+JSON.stringify(id));
            await key('Enter');
            await wait('__dafeiyu.current==='+JSON.stringify(id));
            for(const a of path)await key(a);
            await wait('__dafeiyu.state.won');
            const turns=await evaluate('__dafeiyu.state.turn');
            assert.equal(turns,path.length);
            console.log('PASS',id,turns);
            checks.push({id,path,turns,won:true});
            const {result}=await cdp.call('Page.captureScreenshot',{format:'png'});
            writeFileSync(dir+'/'+id+'.png',Buffer.from(result.data,'base64'));
        }
        writeFileSync(dir+'/original.json',JSON.stringify(checks,null,2));
        await evaluate('(()=>{let e=document.createElement("pre");e.id="result";e.dataset.status="passed";e.textContent=JSON.stringify({status:"passed"});document.body.append(e)})()');
    }
});
assert.equal(result.status,'passed');
