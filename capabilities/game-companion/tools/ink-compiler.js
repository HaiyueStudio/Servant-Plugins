// The program search space consists solely of pure flight models + a bounded input pulse.
(function(root){
'use strict';
const check=(c,m)=>{if(!c)throw Error(m)};
function one(rows,role){check(rows.length===1,'ambiguous or missing '+role);return rows[0]}
// Interpret a tiny arithmetic subset of TypeScript. No eval, property access, calls or declarations.
// Coefficients are normalized before emission to a reviewed controller program.
function formula(ts,expr){
  check(typeof expr==='string'&&expr.length<=96&&/^[a-z0-9.*+() /-]+$/.test(expr),'expression rejected');
  const f=ts.createSourceFile('model.ts','('+expr+')',ts.ScriptTarget.Latest,true);
  check(!f.parseDiagnostics.length&&f.statements.length===1,'expression syntax');
  function lower(n){
    if(ts.isParenthesizedExpression(n))return lower(n.expression);
    if(ts.isIdentifier(n)&&['x','y','vx','vy','t','g'].includes(n.text))return [[n.text,1]];
    if(ts.isNumericLiteral(n)&&[.5,1,2].includes(Number(n.text)))return [['',Number(n.text)]];
    check(ts.isBinaryExpression(n),'expression syntax');
    const a=lower(n.left),b=lower(n.right);
    const op=n.operatorToken.getText();
    if(op==='+')return a.concat(b);
    if(op==='/'){check(b.length===1&&b[0][0]===''&&b[0][1]===2,'only scalar halves');return a.map(([k,v])=>[k,v/2])}
    check(op==='*'&&a.length*b.length<=8,'operator or budget');
    return a.flatMap(([k,v])=>b.map(([l,z])=>[[k,l].filter(Boolean).join(' ').split(' ').sort().join(' '),v*z]));
  }
  return lower(f.statements[0].expression).sort(([a],[b])=>a<b?-1:a>b?1:0);
}
function compile(ts,input,proposal={}){
  const files=Object.entries(input.files).map(([path,s])=>ts.createSourceFile(path,s,ts.ScriptTarget.Latest,true));
  check(files.every(f=>!f.parseDiagnostics.length),'syntax');
  const classes=files.flatMap(f=>f.statements.filter(ts.isClassDeclaration));
  const owner=one(classes.filter(c=>c.members.some(m=>m.initializer?.getText()==='newGame()')),'state');
  const key=one(classes.filter(c=>c.members.some(m=>m.name?.getText()==='releasedCharge')),'key');
  const evidence={},mapping={};
  function bind(role,c,find){
    const item=one(c.members.filter(find),role),name=item.name.getText(),f=item.getSourceFile();
    check(/^[A-Za-z_$][\w$]*$/.test(name)&&!['constructor','prototype','__proto__'].includes(name),'unsafe identifier');
    evidence[role]={name,file:f.fileName,line:f.getLineAndCharacterOfPosition(item.getStart()).line+1};
    mapping[role]=proposal[role]??role;
    check([name,role].includes(mapping[role]),'unapproved member');
    return name;
  }
  const sphere=bind('sphere',owner,x=>x.type?.getText()==='Piece');
  const controls=bind('controls',owner,x=>x.type?.getText()===key.name.text);
  const board=bind('board',owner,x=>x.initializer?.getText()==='newGame()');
  const press=bind('push',key,x=>ts.isMethodDeclaration(x)&&x.parameters[0]?.type?.getText()==='Control'&&x.parameters[1]?.type?.getText()==='number');
  const release=bind('lift',key,x=>ts.isMethodDeclaration(x)&&x.parameters[1]?.initializer?.getText()==='true');
  const anchors=[],gravity=[];
  function scan(n){
    if(ts.isCallExpression(n)&&n.expression.getText()==='this.flipper')anchors.push(n.arguments.slice(0,2).map(a=>Number(a.getText())));
    if(ts.isPropertyAssignment(n)&&n.name.getText()==='gravity')gravity.push(Number(n.initializer.elements[1].getText()));
    ts.forEachChild(n,scan);
  }
  scan(owner);
  const g=one(gravity,'gravity');
  check(anchors.length===2&&anchors.flat().every(Number.isFinite)&&g<0&&g>=-2000,'table geometry');
  const [[left,y],[right,y2]]=anchors;
  check(left<0&&right>0&&y===y2&&y<0,'pivot alignment');
  const center=(left+right)/2;
  // Search pure prediction programs with a numerical 120 Hz reference, independent of TS emission.
  const programs=[];
  for(const acceleration of [0,g])for(const lead of [false,true]){
    let error=0;
    for(let i=1;i<=64;i++){
      const vx=i*43%710-355,vy=-(i*37%600),t=(i%25+4)/120;
      let x=0,z=0,v=vy;
      for(let k=0;k<Math.round(t*120);k++){x+=vx/120;v+=g/120;z+=v/120}
      error+=Math.hypot(x-(lead?vx*t:0),z-vy*t-acceleration*t*t/2);
    }
    programs.push({acceleration,lead,error:Math.round(error)});
  }
  if(Object.keys(proposal).length){
    check(Object.keys(proposal).length===7&&Object.keys(evidence).every(k=>proposal[k]===evidence[k].name),'incomplete binding');
    const x=formula(ts,proposal.predictX),y=formula(ts,proposal.predictY);
    check(JSON.stringify(x)===JSON.stringify([['t vx',1],['x',1]]) &&
      JSON.stringify(y)===JSON.stringify([['g t t',.5],['t vy',1],['y',1]]),'trajectory disagrees with numerical model');
  }
  const winner=programs.slice().sort((a,b)=>a.error-b.error)[0];
  check(winner.error<100&&winner.lead&&winner.acceleration===g,'unverified dynamics');
  const graph={world:1,family:'pinball',controller:owner.name.text,anchors,gravity:g,programs,winner,
    skills:['predict','intercept','pulse'],evidence};
  const globals='interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installWorld(x:unknown):void;';
  const repairs=[];
  for(let round=1;round<=3;round++){
    const m=mapping;
    const source=[
      'interface Table{'+board+':{phase:string;score:number;balls:number};'+sphere+':{transform:{x:number;y:number}};'+controls+':{'+press+'(c:string,id:number):void;'+release+'(id:number,b:boolean):void}}',
      'function read(c:Table){return {actor:c.'+m.sphere+'.transform,board:c.'+m.board+'}}',
      'function apply(c:Table,k:string,id:number,on:boolean){if(on)c.'+m.controls+'.'+m.push+'(k,id);else c.'+m.controls+'.'+m.lift+'(id,false)}',
      'function intercept(x:number,y:number,vx:number,vy:number,t:number){',
      'const px=x'+(winner.lead?'+vx*t':'')+',py=y+vy*t+('+winner.acceleration+')*t*t/2;',
      'if(vy>=0||py>'+ (y+32)+'||y<'+(y-45)+'||px<'+(left-25)+'||px>'+ (right+25)+')return "";',
      'return px<'+center+'?"left":"right"}',
      'installWorld({read,apply,intercept});'
    ].join('\n');
    const sources={'adapter.ts':source,'env.d.ts':globals};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(sources,f)?ts.createSourceFile(f,sources[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(name,text)=>{if(name==='adapter.js')js=text},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:p=>Object.hasOwn(sources,p),readFile:p=>sources[p]};
    const program=ts.createProgram(Object.keys(sources),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const issues=ts.getPreEmitDiagnostics(program);
    if(!issues.length){
      check(!program.emit().emitSkipped&&js,'绑定未生成');
      return {source,js,compiler:ts.version,diagnostics:0,repairs,graph};
    }
    const missing=new Set();
    for(const i of issues){
      const role=i.file?.text.slice(i.start,i.start+i.length);
      check([2339,2551].includes(i.code)&&Object.hasOwn(evidence,role),'TS'+i.code+' '+role);
      missing.add(role);
    }
    for(const role of missing){
      const name=evidence[role].name;
      repairs.push({role,name,round,reason:'missing-member'});
      mapping[role]=name;
    }
  }
  throw Error('compile budget exceeded');
}
root.InkCompiler={compile};root.SkillCompiler=root.InkCompiler;
})(globalThis);
