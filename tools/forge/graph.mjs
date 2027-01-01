import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {stripTypeScriptTypes} from 'node:module';
import {readFileSync,lstatSync} from 'node:fs';
import {join} from 'node:path';

// Only reviewed, pure rules are ever imported. The UI and the game's scripts never run here.
const reviewed = new Set(['8416add203c295000361dd02c06122138591724032df3c743dbea23381282e29']);
export const sha = s => createHash('sha256').update(s).digest('hex');
export const slug = s => typeof s==='string' && /^[a-z][a-z0-9-]{0,47}$/.test(s)
    && !/^(con|prn|aux|nul|com\d|lpt\d)$/.test(s);
export function source(dir,...parts){
    let path=dir;
    for(const part of parts){
        path=join(path,part);
        assert(!lstatSync(path).isSymbolicLink(),'Symlink in game source');
    }
    const st=lstatSync(path);
    assert(st.isFile() && st.size<2_000_000);
    return readFileSync(path,'utf8').replace(/^\uFEFF/,'').replace(/\r\n/g,'\n');
}
export function inspect(dir,id){
    assert(slug(id));
    const rules=source(dir,id,'rules','rules.ts');
    const main=source(dir,id,'main.ts');
    assert(['snapAngle','snapOffset','route','project','paths','joins','initialState','canManipulate']
        .every(name=>rules.includes('export function '+name+'(')||rules.includes('export const '+name+' ')),'Unknown rules contract');
    const controls=main.replace(/\s+/g,'');
    for(const expr of ["(e.code==='KeyQ'?-1:1)*Math.PI/2","(e.code==='KeyA'?-.5:.5)","'KeyE'","'KeyD'","'Space'","this.walk('gate')"])
        assert(controls.includes(expr),'Unrecognized controls');
    const digest=sha(rules);
    assert(reviewed.has(digest),'Review pure rule source first: '+digest);
    return {rules,digest,entry:sha(main)};
}
export async function compile({rules,digest,entry},id,title){
    assert(slug(id)&&/^[\p{L}\p{N} -]{1,30}$/u.test(title));
    assert(digest===sha(rules)&&reviewed.has(digest));
    const r=await import('data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(rules)).toString('base64'));
    const states=[r.initialState()], next=[], goal=[], links=[], paths=[];
    const encode=s=>JSON.stringify([s.angle,s.offset]);
    const ids=new Map([[encode(states[0]),0]]);
    for(const s of states){
        assert(states.length<=64 && r.isPuzzleState(s) && s.at==='home');
        const edges=[];
        for(const [field,delta] of [['turn',-Math.PI/2],['turn',Math.PI/2],['slide',-.5],['slide',.5]]){
            assert(r.canManipulate(s,field,false));
            const to=field==='turn'?{...s,angle:r.snapAngle(s.angle+delta)}:{...s,offset:r.snapOffset(s.offset+delta)};
            if(!ids.has(encode(to))){ids.set(encode(to),states.length);states.push(to);}
            edges.push(ids.get(encode(to)));
        }
        next.push(edges);
        goal.push(!!r.route(s,'gate'));
        links.push(r.joins(s).length);
        const roads=r.paths(s);
        assert.deepEqual(roads.map(p=>p.id),['home','turn','landing','slide','gate']);
        paths.push(roads.map(p=>[...r.project(p.a),...r.project(p.b)]));
    }
    assert(goal.some(Boolean)&&!goal[0]);
    const x=paths.flat().flatMap(p=>[p[0],p[2]]),y=paths.flat().flatMap(p=>[p[1],p[3]]);
    const center=v=>(Math.max(...v)+Math.min(...v))/2;
    const scale=Math.min(490/(Math.max(...x)-Math.min(...x)),154/(Math.max(...y)-Math.min(...y)));
    const roads=paths.map(row=>row.map(p=>p.map((v,i)=>Math.round(i%2?218-(v-center(y))*scale:322+(v-center(x))*scale))));
    const model={id,title,contract:'projection-v1',rules:digest,entry,
        states:states.map(({angle,offset})=>[angle,offset]),next,goal,links,roads};
    return model;
}
export function rust(m){
    assert(slug(m.id)&&/^[\p{L}\p{N} -]{1,30}$/u.test(m.title));
    return [['NAME','&str',m.title],['ID','&str',m.id],['N','usize',m.states.length],['START','usize',0],
        ['NEXT','[[usize;4];N]',m.next],['LINKS','[u8;N]',m.links],['GOAL','[bool;N]',m.goal],['ROADS','[[[i32;4];5];N]',m.roads]]
        .map(([key,ty,val])=>'pub const '+key+': '+ty+' = '+(Array.isArray(val)?'[\n'+val.map(x=>'    '+JSON.stringify(x)+',').join('\n')+'\n]':JSON.stringify(val))+';\n').join('');
}
