// Read-only review across all games, including those with no compatible compiler.
import {entries,collect,ts} from './analyze-games.mjs';
import {inspect} from './discover-control.mjs';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

export function inventory(input){
  const inputCalls=new Set(), loops=new Set(), commands=new Set(), states=new Set(),paths=new Map();
  for(const [file,src] of Object.entries(input.files)){
    const ast=ts.createSourceFile(file,src,ts.ScriptTarget.Latest,true);
    if(ast.parseDiagnostics.length)throw Error('parse error '+file);
    function visit(n){
      if(ts.isCallExpression(n)){
        const f=n.expression, key=ts.isPropertyAccessExpression(f)?f.name.text:ts.isIdentifier(f)?f.text:'';
        const arg=n.arguments[0], literal=arg&&ts.isStringLiteral(arg)?arg.text:'';
        const site=file+'#'+(ast.getLineAndCharacterOfPosition(n.getStart()).line+1);
        if(key==='addEventListener'&&/^(key|mouse|pointer|touch|wheel)/.test(literal))inputCalls.add(literal);
        if(/^(gamepadFrame|readGamepad|installGamepad|getGamepads)$/.test(key))inputCalls.add('gamepad');
        if(/^(step|tick|advance|update|requestAnimationFrame|run|frame)$/.test(key))loops.add(key+' '+site);
        if(key==='on'&&/update|frame|tick/.test(literal))loops.add(literal+' '+site);
        if(/^(move|launch|rotate|jump|shoot|fire|cut|attack|reload|aim|setFiring|take|down|play|drop|drag|slide)$/i.test(key))commands.add(key+' '+site);
        if(ts.isPropertyAccessExpression(f)&&ts.isPropertyAccessExpression(f.expression)&&
          f.expression.expression.kind===ts.SyntaxKind.ThisKeyword&&key){
          const obj=file+':'+f.expression.name.text;
          if(!paths.has(obj))paths.set(obj,new Set());
          paths.get(obj).add(key);
        }
      }
      if(ts.isInterfaceDeclaration(n)||ts.isClassDeclaration(n)){
        const terms=n.members.map(x=>x.name?.text).filter(k=>/^(health|score|position|lives|phase|player|enemies|turn|ammo|velocity|balls|targets|board|kills|hits)$/.test(k));
        if(terms.length>=2)states.add(file+'#'+n.name?.text+'('+terms.join(',')+')');
      }
      ts.forEachChild(n,visit);
    }
    visit(ast);
  }
  const components=[...paths].filter(([,v])=>v.size>=2&&[...v].some(x=>/^(step|advance|update|tick|move|hit|shoot|launch)$/.test(x)))
    .map(([name,v])=>({name,methods:[...v].sort()}));
  return {input:[...inputCalls].sort(),states:[...states],commands:[...commands].slice(0,30),loops:[...loops].slice(0,30),components};
}
export function review(){
  return entries.map(e=>{
    try{
      const input=collect(e),map=inventory(input),d=inspect(input);
      const needs=Object.entries(map).filter(([,v])=>!v.length).map(([k])=>k);
      return {id:e.id,title:e.title,status:d?'review':'unbound',family:d?.family,needs,...map};
    }catch(e2){return {id:e.id,status:'rejected',reason:e2.message.slice(0,150)}}
  });
}
if(resolve(process.argv[1])===fileURLToPath(import.meta.url))console.log(JSON.stringify(review(),null,2));
