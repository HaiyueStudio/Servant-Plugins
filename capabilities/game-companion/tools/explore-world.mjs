// Untrusted sources are parsed only. A proposal is a test plan, never an execution grant.
import {entries,collect,ts} from './analyze-games.mjs';
import {inspect} from './discover-control.mjs';
import './world-graph.js';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const K=ts.SyntaxKind;
const literal=n=>n&&(ts.isStringLiteral(n)||ts.isNumericLiteral(n)||[K.TrueKeyword,K.FalseKeyword].includes(n.kind))?n.getText():null;
function guard(e,truth){
  if(!e||!ts.isBinaryExpression(e))return [];
  if(e.operatorToken.kind===(truth?K.AmpersandAmpersandToken:K.BarBarToken))return [...guard(e.left,truth),...guard(e.right,truth)];
  if(!((truth?[K.EqualsEqualsEqualsToken,K.EqualsEqualsToken]:[K.ExclamationEqualsEqualsToken,K.ExclamationEqualsToken]).includes(e.operatorToken.kind)))return [];
  const value=literal(e.right);
  return value==null?[]:[[e.left.getText(),value]];
}
function exits(n){
  if(ts.isBlock(n))n=n.statements.at(-1);
  return !!n&&(ts.isReturnStatement(n)||ts.isThrowStatement(n));
}
export function explore(input){
  const systems=new Map(),controls=new Set();
  for(const [file,text] of Object.entries(input.files)){
    const src=ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true);
    if(src.parseDiagnostics.length)throw Error('parse error '+file);
    const visit=(n,assumptions=[],scope='',owner='')=>{
      if(ts.isClassDeclaration(n))owner=n.name?.text??'';
      if(ts.isFunctionLike(n)){
        scope=n.name?.getText()??n.parent.name?.getText()??'';
        assumptions=[];
      }
      if(ts.isBlock(n)){
        let a=assumptions;
        for(const s of n.statements){
          visit(s,a,scope,owner);
          if(ts.isIfStatement(s)&&!s.elseStatement&&exits(s.thenStatement))a=a.concat(guard(s.expression,false));
        }
        return;
      }
      if(ts.isIfStatement(n)){
        visit(n.thenStatement,assumptions.concat(guard(n.expression,true)),scope,owner);
        if(n.elseStatement)visit(n.elseStatement,assumptions.concat(guard(n.expression,false)),scope,owner);
        return;
      }
      if(ts.isCaseClause(n)&&literal(n.expression)!=null){
        assumptions=assumptions.concat([[n.parent.parent.expression.getText(),literal(n.expression)]]);
      }
      if(ts.isStringLiteral(n)&&/^(Key[A-Z]|Arrow(Left|Right|Up|Down)|Digit\d|Enter|Escape|Space|pointer(down|move|up))$/.test(n.text))controls.add(n.text);
      if(ts.isBinaryExpression(n)&&n.operatorToken.kind===K.EqualsToken&&literal(n.right)!=null&&scope){
        const field=n.left.getText(),to=literal(n.right);
        const from=assumptions.findLast(([k])=>k===field)?.[1];
        if(from!=null&&from!==to&&ts.isPropertyAccessExpression(n.left)){
          const key=[file,owner,field].join('#');
          if(!systems.has(key))systems.set(key,[]);
          const edges=systems.get(key);
          if(edges.length<64)edges.push({from,to,via:scope,line:src.getLineAndCharacterOfPosition(n.getStart()).line+1});
        }
      }
      ts.forEachChild(n,c=>visit(c,assumptions,scope,owner));
    };
    visit(src);
  }
  const graphs=[];
  for(const [key,edges] of systems){
    const world={key:x=>x,actions:x=>edges.filter(e=>e.from===x),next:(_,e)=>e.to};
    const plans=[];
    for(const start of new Set(edges.map(e=>e.from))){
      for(const {state,path} of WorldGraph.explore(world,start,6,64).seen.values()){
        if(path.length>1)plans.push({start,goal:state,steps:path.map(e=>e.line)});
      }
    }
    graphs.push({key,edges,plans:plans.slice(0,16)});
  }
  return {controls:[...controls].sort(),graphs};
}
export function survey(){
  return entries.map(e=>{
    try{
      const input=collect(e),result=explore(input),known=inspect(input);
      return {id:e.id,family:known?.family??null,status:known?'binding-review':result.graphs.length?'transition-review':'inputs-only',...result};
    }catch(err){return {id:e.id,status:'rejected',error:err.message}}
  });
}
if(resolve(process.argv[1])===fileURLToPath(import.meta.url))console.log(JSON.stringify(survey(),null,2));
