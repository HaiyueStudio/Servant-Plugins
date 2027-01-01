import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
import {sha} from './graph.mjs';

export function model(m){
    if(m.flag)assert(Number.isInteger(m.flag.ticks)&&m.flag.ticks>0&&m.flag.ticks<=240&&Number.isFinite(m.flag.lead)&&m.flag.lead>0&&m.flag.lead<6);
    assert(!m.hold||(Number.isInteger(m.hold)&&m.hold>0&&m.hold<=240));
    const {speed,accel,jump,rise,cut,fall,hz}=m.physics;
    const data={SPEED:speed,ACCEL:accel,JUMP:jump,RISE:rise,CUT:cut,FALL:fall,HZ:hz,LEAD:0.65,GOAL:m.goal,FLAG_LEAD:m.flag?.lead??0};
    const constants=Object.entries(data).map(([k,v])=>{
        assert(Number.isFinite(v)&&v>=0&&v<=240);
        return 'pub const '+k+': f64 = '+(Number.isInteger(v)?v+'.0':v)+';';
    });
    const gaps=m.gaps.map(([x,w])=>'('+x+'.0, '+w+'.0)').join(', ');
    return [
        'pub const ID: &str = '+JSON.stringify(m.id)+';',
        'pub const NAME: &str = '+JSON.stringify(m.title)+';',
        'pub const N: usize = 3;',
        'pub const FLAG_TICKS: i32 = '+(m.flag?.ticks??0)+';',
        ...constants,'pub const GAPS: [(f64, f64); N] = ['+gaps+'];',
        'pub fn jump_program(ticks: i32) -> i32 {',
        m.hold?'    if ticks > 0 { ticks } else { '+m.hold+' }':'    let _ = ticks;\n    1',
        '}',''
    ].join('\n');
}

// Search attainable durations with the extracted gravity branches. Never inject a diagnostic as code.
export function repairLanding(m,diagnostic){
    const match=diagnostic.match(/SHORT_LANDING margin=(-[\d.]+) gap=(\d+) ticks=(\d+)/);
    if(!match||+match[2]!==m.gaps[0][1])return null;
    const {hz,jump,rise,cut,fall,speed}=m.physics;
    for(let hold=+match[3]+1;hold<=hz;hold++){
        let vy=jump,y=0,t=0;
        do{
            vy-=(vy>0?(t<hold?rise:cut):fall)/hz;
            y+=vy/hz;
            t++;
        }while(y>0 && t<3*hz);
        if(t*speed/hz>=+match[2]+0.65+0.35)
            return {hold,cause:'SHORT_LANDING',margin:+match[1],before:+match[3],after:hold};
    }
    return null;
}
export function fixLiteral(code,messages){
    for(const {message:d} of messages){
        if(d?.code?.code!=='E0308'||!d.message.includes('mismatched types'))continue;
        for(const span of d.spans){
            if(!span.is_primary||!span.file_name.replaceAll('\\','/').endsWith('src/model.rs'))continue;
            const line=code.split('\n')[span.line_start-1];
            if(!/^pub const [A-Z_]+: f64 = [0-9]+;$/.test(line))continue;
            const start=span.byte_start,end=span.byte_end;
            const bytes=Buffer.from(code);
            if(!/^\d+$/.test(bytes.subarray(start,end).toString()))continue;
            return Buffer.concat([bytes.subarray(0,end),Buffer.from('.0'),bytes.subarray(end)]).toString();
        }
    }
}
export function certify(dir,m,report,stage){
    const path=join(dir,'src/model.rs');
    report.revisions=[];
    for(let i=0;i<4;i++){
        stage('test');
        const result=spawnSync('cargo',['test','--release','--locked','--target-dir','target','--message-format=json','--','--nocapture'],{
            cwd:dir,encoding:'utf8',timeout:160000,windowsHide:true,maxBuffer:4*1024*1024});
        const log=(result.stdout||'')+(result.stderr||'');
        const messages=log.split('\n').filter(s=>s.startsWith('{')).map(s=>{try{return JSON.parse(s);}catch{return {};}});
        const source=readFileSync(path,'utf8');
        const record={attempt:i+1,sha:sha(source)};
        report.revisions.push(record);
        if(result.status===0){
            assert.equal(source,model(m),'Generated Rust drift');
            record.result=log.match(/test result: ok. [1-9]\d* passed/)?.[0];
            assert(record.result);
            if(m.id==='whale-maker'){
                const match=log.match(/CANDIDATE (\[[\d, ]+\])/);
                assert(match,'Training trace missing');
                const probe=join(dir,'target');
                writeFileSync(join(probe,'policy.json'),JSON.stringify({baseline:Array(3).fill(m.hold),trained:JSON.parse(match[1])}));
                writeFileSync(join(probe,'origin.json'),JSON.stringify(m));
                stage('replay');
                const run=spawnSync(process.execPath,[resolve('tools/check-runner.mjs'),'--probe',probe],{encoding:'utf8',timeout:90000,windowsHide:true});
                assert(run.status===0,String(run.stderr).slice(0,640));
                const [,actual]=JSON.parse(readFileSync(join(probe,'coop.json')));
                record.observed={ticks:actual.ticks,phase:actual.phase,arrivals:actual.arrivals,positions:actual.positions};
                if(actual.phase!=='won'||actual.arrivals!==2){
                    m.flag=repairGoal(actual,m);
                    record.cause='FLAG_BLOCKED';
                    record.fix=m.flag;
                    writeFileSync(path,model(m));
                    stage('repair');
                    continue;
                }
            }
            return record.result;
        }
        const patch=fixLiteral(source,messages);
        const rule=repairLanding(m,log);
        if(patch){
            record.cause='E0308';record.result='integer → f64';
            writeFileSync(path,patch);
        }else if(rule){
            Object.assign(record,rule);
            m.hold=rule.hold;
            writeFileSync(path,model(m));
        }else{
            const error=messages.find(x=>x.message?.level==='error');
            throw Error((error?.message?.rendered||log||String(result.error)).slice(-1600));
        }
        stage('repair');
    }
    throw Error('Repair budget exhausted');
}

export function repairGoal(trace,m){
    assert(!m.flag && trace.phase==='playing' && !trace.recovered && trace.ticks>=1500 && trace.positions.length===2);
    const distances=trace.positions.map(([x])=>m.goal-x);
    assert(distances.every(x=>x>0&&x<1.5),'Goal was not reached, no safe repair');
    const {speed,hz,jump,rise}=m.physics;
    const lead=Math.max(...distances)+speed*jump/(rise*3);
    return {lead:Math.round(lead*100)/100,ticks:Math.ceil(lead*hz/speed)};
}
