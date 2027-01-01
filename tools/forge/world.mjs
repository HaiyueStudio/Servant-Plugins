import {readFileSync,lstatSync} from 'node:fs';
import {join} from 'node:path';
import {inflateSync} from 'node:zlib';
import assert from 'node:assert/strict';
import {source,sha,slug} from './graph.mjs';

const nouns=['baba','flag','rock','wall','lava','ice'];
const words=[...nouns,'is','you','win','push','stop','hot','melt','defeat'];
export function grid(dir,a,title){
    const {id,digest}=a;
    assert(slug(id)&&a.kind==='rule-grid');
    const read=name=>source(dir,id,'levels',name);
    const names=new Map([...read('catalog.ts').matchAll(/\["object\w+",(\d+),"(\w+)"/g)].map(([,code,name])=>[+code,name]));
    const intro=read('pack.ts').match(/const INTRO = \[([\s\S]+?)\] as const/);
    const ids=[...intro[1].matchAll(/\['([a-z-]+)',/g)].map(m=>m[1]);
    assert(ids.length>2&&ids.length<=16);
    const rooms=ids.map(key=>{
        assert(slug(key)&&/^author=HaiyueStudio$/m.test(read(key+'.ld')));
        const path=join(dir,id,'levels',key+'.l');
        const st=lstatSync(path);
        assert(st.isFile()&&st.size<65536);
        const b=readFileSync(path),o=b.indexOf('LAYR'),p=b.indexOf('MAIN');
        assert(o>0&&p>o+18&&b.readUInt16LE(o+8)===1);
        const w=b.readUInt32LE(o+10),h=b.readUInt32LE(o+14);
        assert(w>=5&&w<=16&&h>=5&&h<=10);
        const bytes=inflateSync(b.subarray(p+8,p+8+b.readUInt32LE(p+4)),{maxOutputLength:2*w*h});
        assert.equal(bytes.length,2*w*h);
        const units=[];
        for(let i=0;i<w*h;i++){
            const code=bytes.readUInt16LE(i*2);
            const x=i%w,y=Math.floor(i/w);
            if(!x||x===w-1||!y||y===h-1){assert.equal(code,0);continue;}
            if(code===65535)continue;
            const name=names.get(code);
            if(['grass','love','star','tile'].includes(name))continue;
            const k=name?.startsWith('text_')?16+words.indexOf(name.slice(5)):nouns.indexOf(name);
            assert(k>=0&&k!==15,'unknown unit '+name);
            units.push([k,y*16+x]);
        }
        assert(units.length&&units.length<=48);
        return {key,w,h,units,sha:sha(b)};
    });
    return {id,title,digest,contract:'rule-grid/v1',rooms};
}
export function gridRust(m){
    assert(slug(m.id)&&/^[\p{L}\p{N} -]{1,30}$/u.test(m.title));
    const levels=m.rooms.map(({w,h,units})=>{
        assert(Number.isInteger(w)&&Number.isInteger(h)&&w<=16&&h<=10);
        assert(units.flat().every(n=>Number.isInteger(n)&&n>=0&&n<160));
        return '    ('+w+', '+h+', &['+units.map(([k,pos])=>'('+k+', '+pos+')').join(', ')+']),';
    });
    return ['pub const ID: &str = '+JSON.stringify(m.id)+';','pub const NAME: &str = '+JSON.stringify(m.title)+';',
        'pub const N: usize = 3;','pub type Unit = (u8, u8);','pub const ROOMS: &[(u8,u8,&[Unit])] = &[',...levels,'];',''].join('\n');
}

// Syntax-directed search over integer expressions. Only typed nodes reach the Rust emitter.
export function invent(rows){
    assert(rows.length>=3&&rows.length<=256&&rows.every(r=>r.length===3&&r.every(n=>Number.isInteger(n)&&Math.abs(n)<=256)));
    const seen=new Set();
    let beam=[];
    function keep(expr,v,cost){
        const key=v.join(',');
        if(seen.has(key)||v.some(n=>Math.abs(n)>2048))return;
        seen.add(key);
        const loss=v.reduce((s,n,i)=>s+Math.abs(n-rows[i][2]),0);
        beam.push({expr,v,cost,loss});
    }
    for(const [i,x] of ['distance','risk'].entries())keep(x,rows.map(r=>r[i]),1);
    for(const n of [1,2,3,4,5,8,10,16,20])keep(String(n),rows.map(()=>n),1);
    const ops=[['+', (x,y)=>x+y],['-', (x,y)=>x-y],['*',(x,y)=>x*y]];
    const rank=()=>beam.sort((a,b)=>a.loss-b.loss||a.cost-b.cost);
    const terminals=beam.slice();
    for(let i=0;i<5;i++){
        const left=rank().slice(0,40);
        if(!left[0].loss)break;
        for(const a of left)for(const b of terminals)for(const [op,f] of ops)
            keep('('+a.expr+' '+op+' '+b.expr+')',a.v.map((x,j)=>f(x,b.v[j])),a.cost+2);
    }
    const {expr,loss}=rank()[0];
    return {expr,loss,explored:seen.size};
}
export function synthesize(m){
    const grid=m.contract==='rule-grid/v1';
    const rows=[];
    if(grid){
        // Preserve a shortest path bias but discourage each disturbed rule.
        for(const {w,h} of m.rooms.slice(0,-2))for(let i=0;i<w;i++)for(let k=0;k<3;k++)
            rows.push([i,k,i*2+k*Math.ceil(h/2)]);
    }else{
        const {hz,jump,rise,cut,fall,speed}=m.physics;
        assert([hz,jump,rise,cut,fall,speed].every(n=>Number.isFinite(n)&&n>0&&n<=240));
        for(let cells=2;cells<=5;cells++)for(let extra=0;extra<=2;extra++){
            let best=Infinity,ticks=1;
            for(let hold=1;hold<=hz;hold++){
                let y=0,v=jump,t=0;
                do{v-=(v>0?(t<hold?rise:cut):fall)/hz;y+=v/hz;t++;}while(y>0&&t<3*hz);
                const err=Math.abs(speed*t/hz-cells-1.3-extra*.1);
                if(err<best){best=err;ticks=hold;}
            }
            rows.push([cells,extra,ticks]);
        }
    }
    return invent(rows);
}
export function program(m){
    const {expr,loss,explored}=synthesize(m);
    return '// Synthesized from '+explored+' distinct behaviors. L1 error '+loss+'.\n'+
        '#[allow(unused_variables, unused_parens)]\npub fn priority(distance: i32, risk: i32) -> i32 {\n'+
        '    let distance = distance.clamp(0, 32);\n    let risk = risk.clamp(0, 4);\n    '+expr+'\n}\n';
}
