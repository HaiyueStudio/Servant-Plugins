// Use Games' own WebGPU acceptance fixture. Every keystroke comes from the installed sandbox.
import {runChromeWebGpuFixture} from '../../Engine/scripts/webgpu-gate/chrome-runner.mjs';
import {createInterface} from 'node:readline';
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync} from 'node:fs';
import {resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
const moves=[];
const dir=resolve('evidence',process.argv[3]||'projection');
mkdirSync(dir,{recursive:true});
const result=await runChromeWebGpuFixture({root:resolve('../Games'),fixture:'games/valley-of-light/index.html',
    query:{verify:1},timeoutMs:90000,visualCapture:{viewportWidth:1280,viewportHeight:800},
    interact:async cdp=>{
        async function evaluate(expression){
            const res=await cdp.call('Runtime.evaluate',{expression,returnByValue:true});
            assert(!res.result?.exceptionDetails);
            return res.result?.result?.value;
        }
        const read=()=>evaluate('window.__valley?.snapshot()');
        async function wait(predicate){
            for(let i=0;i<300;i++){
                const state=await read();
                if(predicate(state))return state;
                await delay(100);
            }
            throw Error('WebGPU state timeout '+JSON.stringify(await read()));
        }
        const initial=await wait(s=>s?.ready);
        assert(!initial.state.completed);
        const pet=spawn('python',['-X','utf8','tools/check-projection.py',process.argv[2],'--guide'],
            {stdio:['pipe','pipe','inherit'],windowsHide:true});
        const timer=setTimeout(()=>pet.kill(),65000);
        const closed=new Promise(resolve=>pet.on('close',resolve));
        try{
            let done=false;
            for await(const input of createInterface({input:pet.stdout})){
                if(input==='done'){done=true;continue;}
                assert.match(input,/^(Q|E|A|D|SPACE)$/);
                const before=await read();
                const code=input==='SPACE'?'Space':'Key'+input;
                await cdp.call('Input.dispatchKeyEvent',{type:'keyDown',code,key:code==='Space'?' ':input.toLowerCase()});
                await cdp.call('Input.dispatchKeyEvent',{type:'keyUp',code});
                const next=await wait(s=>input==='SPACE'?s.walking&&s.animation==='Walk':s.state.moves>before.state.moves);
                moves.push({input,joins:next.joins.length,state:next.state,animation:next.animation});
                pet.stdin.write('ok\n');
            }
            assert.equal(await closed,0);
            assert(done);
        }finally{clearTimeout(timer);pet.kill();}
        const last=await wait(s=>s.state.completed&&!s.walking);
        assert.equal(last.state.at,'gate');
        await evaluate("document.querySelector('#result').textContent=JSON.stringify({status:'passed',snapshot:window.__valley.snapshot()})");
        writeFileSync(resolve(dir,'route.json'),JSON.stringify({moves,last:last.state},null,2));
    }});
assert.equal(result.status,'passed');
writeFileSync(resolve(dir,'complete.png'),Buffer.from(result.visualCapture.pngBase64,'base64'));
console.log('PASS original WebGPU game',moves.map(m=>m.input).join(' '),'→ gate',dir);
