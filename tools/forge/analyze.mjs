// Parse local TypeScript as data. Never import an unreviewed game's scripts.
import {createRequire} from 'node:module';
import {existsSync} from 'node:fs';
import {join,posix} from 'node:path';
import {source,sha,slug} from './graph.mjs';
import assert from 'node:assert/strict';
const require=createRequire(import.meta.url);
let parser;
function typescript(){
    return parser??=require('typescript');
}
export function analyze(root,id,entry='main.ts'){
    assert(slug(id));
    const ts=typescript(),files={},keys=new Set(),fn=[],symbols={},bindings={},calls=new Set();
    let budget=4000000;
    const pending=[entry];
    while(pending.length){
        const path=pending.shift();
        if(Object.hasOwn(files,path))continue;
        assert(Object.keys(files).length<180 && /^[\w./-]+\.ts$/.test(path)&&!path.startsWith('/')&&!path.includes('..'));
        const code=source(root,id,...path.split('/'));
        assert((budget-=code.length)>=0,'Source budget exceeded');
        const tree=ts.createSourceFile(path,code,ts.ScriptTarget.Latest,true);
        assert(!tree.parseDiagnostics.length,'Syntax error in '+path);
        files[path]=sha(code);
        const unwrap=n=>ts.isAsExpression(n)||ts.isParenthesizedExpression(n)?unwrap(n.expression):n;
        function stringList(node){
            if(!ts.isArrayLiteralExpression(node))return;
            const xs=node.elements.map(n=>ts.isStringLiteral(n)?n.text:stringList(n));
            if(xs.every(x=>x!==undefined))return xs;
        }
        function visit(n){
            if((ts.isImportDeclaration(n)||ts.isExportDeclaration(n)) && n.moduleSpecifier){
                const spec=n.moduleSpecifier.text;
                if(spec.startsWith('.')){
                    const rel=posix.normalize(posix.join(posix.dirname(path),spec.replace(/\.js$/,'')));
                    if(!rel.startsWith('..') && /^[\w./-]+$/.test(rel)){
                        for(const file of [rel+'.ts',rel+'/index.ts'])if(existsSync(join(root,id,file))){pending.push(file);break;}
                    }
                }
            }
            if(ts.isStringLiteral(n)&&/^(Key[A-Z]|Digit\d|Space|Enter|Arrow\w+|Shift\w+)$/.test(n.text))keys.add(n.text);
            if(ts.isCallExpression(n)){
                const target=n.expression;
                if(ts.isIdentifier(target))calls.add(target.text);
                if(ts.isPropertyAccessExpression(target))calls.add(target.name.text);
            }
            if(ts.isFunctionDeclaration(n)&&n.name&&n.modifiers?.some(t=>t.kind===ts.SyntaxKind.ExportKeyword)){
                const params=n.parameters.map(p=>p.name.getText(tree));
                const last=n.parameters.at(-1)?.initializer;
                const hz=last&&ts.isBinaryExpression(last)&&last.operatorToken.kind===ts.SyntaxKind.SlashToken&&last.left.getText(tree)==='1'&&ts.isNumericLiteral(last.right)?+last.right.text:null;
                fn.push({name:n.name.text,file:path,params,hz});
            }
            if(ts.isVariableDeclaration(n)&&ts.isIdentifier(n.name)&&n.initializer){
                const v=unwrap(n.initializer),name=n.name.text;
                if(['keyboardDefaults','ACTIONS','TOOLS'].includes(name)){
                    bindings[name]=ts.isArrayLiteralExpression(v)&&name==='TOOLS'?v.elements.filter(ts.isStringLiteral).map(x=>x.text):stringList(v);
                }
                if(ts.isNumericLiteral(v)&&/^[A-Z_]+$/.test(name)){
                    (symbols[name]??=[]).push({file:path,value:+v.text});
                }
                if(name==='gravity' && ts.isConditionalExpression(v)){
                    function branches(e){
                        e=unwrap(e);
                        if(!ts.isConditionalExpression(e))return;
                        const key=e.condition.getText(tree).split('.').at(-1);
                        if(ts.isNumericLiteral(e.whenTrue)&&['jumpSustain','jumpCut'].includes(key))
                            (symbols[key]??=[]).push({file:path,value:+e.whenTrue.text});
                        if(e.condition.getText(tree).replaceAll(' ','').endsWith('.vy<0')&&ts.isNumericLiteral(e.whenFalse))
                            (symbols.fall??=[]).push({file:path,value:+e.whenFalse.text});
                        branches(e.whenTrue);branches(e.whenFalse);
                    }
                    branches(v);
                }
            }
            ts.forEachChild(n,visit);
        }
        visit(tree);
    }
    const selected=fn.filter(f=>/^(createRuleReader|step|tick|update|move|route|project|configureCoop|create|transition|advance|apply|simulate|resolve|reset|paths|snap)/i.test(f.name));
    const step=selected.find(f=>f.name==='stepCoop'&&f.params.length===3&&calls.has(f.name));
    const brief={id,files:Object.keys(files).length,digest:sha(JSON.stringify(files)),keys:[...keys].sort(),interfaces:selected.slice(0,28).map(f=>f.name)};
    if(brief.interfaces.includes("createRuleReader")&&brief.interfaces.includes("advance"))return {...brief,kind:"rule-grid"};
    if(!step||!selected.some(f=>f.name==='configureCoop')||!bindings.ACTIONS||!bindings.keyboardDefaults){
        return {...brief,kind:brief.interfaces.includes('route')?'navigation':keys.size?'keyboard':'unknown'};
    }
    const physics={hz:step.hz};
    for(const [name,key] of Object.entries({speed:'WALK_SPEED',accel:'WALK_ACCELERATION',jump:'JUMP_SPEED',rise:'jumpSustain',cut:'jumpCut',fall:'fall'})){
        const candidates=symbols[key]?.filter(x=>x.file===step.file);
        assert(candidates?.length===1,'Missing/ambiguous motion binding '+key);
        physics[name]=candidates[0].value;
    }
    assert(physics.hz>=30 && physics.hz<=240 && Object.values(physics).every(v=>v>0&&v<=240));
    const players=bindings.keyboardDefaults.slice(0,2).map(row=>Object.fromEntries(['left','right','jump'].map(k=>[k,row[bindings.ACTIONS.indexOf(k)]])));
    assert(players.length===2 && new Set(players.flatMap(Object.values)).size===6 && players.every(p=>Object.values(p).every(v=>keys.has(v))));
    assert(['#','.','E'].every(x=>bindings.TOOLS.includes(x)));
    return {...brief,kind:'coop-runner',step,physics,players};
}

export function course(analysis,title){
    assert(analysis.kind==='coop-runner');
    const {id,digest,step,physics,players}=analysis;
    const name=title.split('/')[0].trim();
    assert(/^[\p{L}\p{N} -]{1,30}$/u.test(name));
    const reach=physics.speed*physics.jump*(1/physics.rise+1/Math.sqrt(physics.rise*physics.fall));
    const max=Math.floor(reach)-1;
    assert(max>=5 && max<10,'Unsupported jump span');
    const gaps=[max-2,max-1,max].map((span,i)=>[11+i*13,span]);
    return {id,title:name,contract:'coop-runner/v1',digest,step,physics,players,gaps,goal:49};
}
