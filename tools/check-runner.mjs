// Drive the original game's verification fixture through player input only after loading a course.
import {runChromeWebGpuFixture} from '../../Engine/scripts/webgpu-gate/chrome-runner.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
const probe=process.argv[2]==='--probe';
const dir=probe?resolve(process.argv[3]):resolve('evidence',process.argv[2]||'p06-local');
const plan=JSON.parse(readFileSync(dir+'/policy.json'));
const m=JSON.parse(readFileSync(probe?dir+'/origin.json':'games/whale-maker/origin.json'));
const width=60,height=32,floor=20;
const cells=Array(width*height).fill('.');
for(let x=0;x<width;x++)if(!m.gaps.some(([start,len])=>x>=start&&x<start+len))
    for(let y=floor;y<height;y++)cells[y*width+x]='#';
cells[(floor-1)*width+m.goal]='E';
const course={version:1,name:'双人潮汐赛道',width,height,cells,spawn:[3,floor-.8],properties:{},
    rules:{revision:1,rewards:'score',freezing:'timed',pipes:'reference'}};
const result=await runChromeWebGpuFixture({
    root:resolve('../Games'),fixture:'games/whale-maker/index.html',query:{verify:1},
    timeoutMs:120000,disableDx12InfoCollection:true,visualCapture:{viewportWidth:1280,viewportHeight:860},
    interact:async cdp=>{
        async function evaluate(expression){
            const {result}=await cdp.call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true});
            if(result.exceptionDetails)throw Error(result.exceptionDetails.exception?.description??result.exceptionDetails.text);
            return result.result.value;
        }
        for(let n=0;n<200;n++){
            if(await evaluate("document.body?.dataset.renderStatus==='passed'"))break;
            await delay(200);
        }
        assert.equal(await evaluate('document.body.dataset.renderStatus'),'passed');
        const game=(fn,...args)=>evaluate('('+fn+')(window.__whaleMaker,...'+JSON.stringify(args)+')');
        const checks=[];
        for(const [label,holds] of Object.entries({baseline:plan.baseline,trained:plan.trained})){
            await game((g,level)=>{
                g.controls.count=2;g.editAreaId='main';g.areaRoot=undefined;g.editing=false;g.campaignActive=false;
                g.state.phase='playing';g.level=level;g.restart();g.clearControls();g.paused=true;g.draw();
            },course);
            const data=await game((g,m,holds)=>{
                g.paused=false;
                const dt=1/m.physics.hz;
                for(let t=0;t<15;t++)g.tick(dt);
                const events=[],left=[0,0],idx=[0,0];
                let ticks=0;
                for(;ticks<1500&&g.state.phase==='playing';ticks++){
                    const coop=g.state.coop;
                    if(coop.recovery.some(Boolean))break;
                    const pair=[g.state.player,coop.players[1].player];
                    g.keys.clear();
                    for(const [i,p] of pair.entries()){
                        const k=m.players[i];
                        g.keys.add(k.right);
                        const flag=idx[i]===m.gaps.length && m.flag;
                        const next=flag?[m.goal,0]:m.gaps[idx[i]];
                        if(next&&p.x>=next[0]-(flag?m.flag.lead:i===0?0.85:0.65)){
                            left[i]=flag?m.flag.ticks:i===0?95:holds[idx[i]];
                            events.push({player:i+1,x:p.x,ticks,hold:left[i]});
                            idx[i]++;
                        }
                        if(left[i]>0){g.keys.add(k.jump);left[i]--;}
                    }
                    g.tick(dt);
                }
                g.clearControls();g.paused=true;g.draw();
                const c=g.state.coop;
                return {ticks,phase:g.state.phase,arrivals:c.arrivals.filter(Boolean).length,events,
                    recovered:c.recovery.some(Boolean),positions:[g.state.player,c.players[1].player].map(p=>[p.x,p.y])};
            },m,holds);
            console.log(label,JSON.stringify(data));
            checks.push({label,...data});
            await delay(160);
            const {result}=await cdp.call('Page.captureScreenshot',{format:'png'});
            writeFileSync(dir+'/'+label+'.png',Buffer.from(result.data,'base64'));
        }
        writeFileSync(dir+'/coop.json',JSON.stringify(checks,null,2));
        if(!probe){
        assert.notEqual(checks[0].phase,'won');
        assert.equal(checks[1].phase,'won');
        assert.equal(checks[1].arrivals,2);
        assert.equal(checks[1].events.filter(e=>e.player===2).length,m.flag?4:3);
        assert(!checks[1].recovered);
        }
        await game((g,checks)=>{
            g.destroy();
            const out=document.createElement('pre');out.id='result';out.hidden=true;
            out.dataset.status='passed';out.textContent=JSON.stringify({status:'passed',checks});document.body.append(out);
        },checks);
    }
});
assert.equal(result.status,'passed');
console.log(probe?'WebGPU co-op observation recorded':'PASS WebGPU original co-op, both players reached flag');
