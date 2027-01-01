// Locate the exact expression in the transformed module. Comments/strings are not hooks.
import {ts} from './analyze-games.mjs';
import {dirname,relative} from 'node:path';

export function inject(code, file, {family,graph:g}){
  if(file!==g.file && file!==g.boot)return;
  const src=ts.createSourceFile(file,code,ts.ScriptTarget.Latest,true);
  if(src.parseDiagnostics.length)throw Error('cannot parse '+file);
  const road=family==='road', boot=file===g.boot, sites=[];
  const local=(arg,k)=>arg&&ts.isPropertyAccessExpression(arg)&&
    arg.expression.kind===ts.SyntaxKind.ThisKeyword&&arg.name.text===k;
  if(family==='actuator'){
    const visit=n=>{
      if(!boot&&ts.isMethodDeclaration(n)&&n.name?.text===g.frame&&n.body)sites.push(n.body);
      if(boot&&ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)&&n.expression.name.text==='then'&&
         ts.isCallExpression(n.expression.expression)&&n.expression.expression.expression.getText()===g.instance+'.init'&&
         n.arguments[0]&&ts.isArrowFunction(n.arguments[0])&&ts.isBlock(n.arguments[0].body))sites.push(n.arguments[0].body);
      ts.forEachChild(n,visit);
    };
    visit(src);
    if(sites.length!==1)throw Error('missing or duplicate actuator hook');
    const i=sites[0].getStart()+1;
    return code.slice(0,i)+(boot?'globalThis.petStart('+g.instance+');':'globalThis.petFrame?.(this);')+code.slice(i);
  }
  if(family==='dual'||family==='reversible'){
    const collect=n=>{
      if(ts.isCallExpression(n)){
        const f=n.expression;
        if(!boot&&family==='reversible'&&ts.isPropertyAccessExpression(f)&&local(f.expression,g.slot)&&f.name.text===g.update)sites.push(n);
        if(!boot&&ts.isIdentifier(f)&&f.text===g.pad&&n.arguments.length===0&&ts.isConditionalExpression(n.parent))sites.push(n);
        if(boot&&ts.isPropertyAccessExpression(f)&&f.expression.getText()===g.instance&&f.name.text==='init'&&ts.isAwaitExpression(n.parent))sites.push(n.parent.parent);
      }
      ts.forEachChild(n,collect);
    };
    collect(src);
    if(sites.length!==1)throw Error('expected one dual hook '+file);
    const n=sites[0];
    if(!boot){
      let frame=n;
      while(frame&&!ts.isArrowFunction(frame))frame=frame.parent;
      if(!frame||!ts.isBlock(frame.body))throw Error('missing frame');
      const i=frame.body.getStart()+1;
      if(family==='reversible')return code.slice(0,i)+'if(globalThis.petPaused?.())return;globalThis.petStep?.(this);'+code.slice(i);
      return code.slice(0,i)+'if(globalThis.petPaused?.())return;'+code.slice(i,n.getStart())+'globalThis.petPad(this,'+n.getText()+')'+code.slice(n.end);
    }
    const rules='./'+relative(dirname(g.boot),g.rules).replaceAll('\\','/').replace(/\.ts$/,'');
    if(!/^\.\/[\w./-]+$/.test(rules))throw Error('invalid module');
    let startup=n;
    while(startup&&!ts.isFunctionDeclaration(startup))startup=startup.parent;
    if(!startup?.body)throw Error('missing entry');
    const i=startup.body.getStart()+1;
    return code.slice(0,i)+'if(globalThis.petConfig?.stage==="sample"){globalThis.petStart(null,arenaRules);return;}'+code.slice(i,n.end)+' globalThis.petStart('+g.instance+',arenaRules);'+code.slice(n.end)+
      '\nimport * as arenaRules from "'+rules+'";';
  }
  function visit(n){
    if(ts.isCallExpression(n)){
      const args=n.arguments, f=n.expression;
      if(boot){
        if(ts.isPropertyAccessExpression(f)&&f.name.text==='init'&&
          ts.isIdentifier(f.expression)&&f.expression.text==='game'){
          if(road&&ts.isAwaitExpression(n.parent)&&ts.isExpressionStatement(n.parent.parent))
            sites.push(n.parent.parent);
          if(!road&&ts.isPropertyAccessExpression(n.parent)&&n.parent.name.text==='catch'&&
            ts.isCallExpression(n.parent.parent)&&ts.isVoidExpression(n.parent.parent.parent)&&
            ts.isExpressionStatement(n.parent.parent.parent.parent))sites.push(n);
        }
      }else if(ts.isIdentifier(f)&&f.text===g.step){
        if(road&&local(args[0],g.track)&&local(args[1],g.vehicle)&&(args.length===4||args.length===5)&&ts.isIdentifier(args[2]))
          sites.push(args[2]);
        if(!road&&local(args[0],g.state)&&args.length===2&&ts.isExpressionStatement(n.parent)&&
           ts.isBlock(n.parent.parent))sites.push(n.parent);
      }
    }
    ts.forEachChild(n,visit);
  }
  visit(src);
  if(sites.length!==1)throw Error('expected one '+file+' hook, got '+sites.length);
  const n=sites[0];
  const replace=(start,end,body)=>code.slice(0,start)+body+code.slice(end);
  if(!boot){
    return road?replace(n.getStart(),n.end,'globalThis.petDrive?.() ?? '+n.getText()):
      replace(n.end,n.end,' globalThis.petSweep?.();');
  }
  const rules='./'+relative(dirname(g.boot),g.rules).replaceAll('\\','/').replace(/\.ts$/,'');
  if(!/^\.\/(?:[\w./-]+)$/.test(rules))throw Error('invalid rules module');
  const symbol=road?'raceRules':'bladeRules';
  const call='globalThis.petStart(game,'+symbol+')';
  const sample='if(globalThis.petConfig?.stage==="sample")';
  const patched=road?replace(n.getStart(),n.end,sample+'{'+call+';return;}'+n.getText()+call+';'):
    replace(n.parent.parent.parent.getStart(),n.end,sample+call+';else void '+n.getText()+'.then(()=>'+call+')');
  return patched+'\nimport * as '+symbol+' from "'+rules+'";';
}
