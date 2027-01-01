// Discover a segment-controlled game from the actual call graph and structural types.
(function(root){
  function one(xs,name){
    if(xs.length!==1)throw Error('ambiguous '+name+' '+xs.length);
    return xs[0];
  }
  function discover(ts,input){
    const files=Object.entries(input.files).map(([k,v])=>ts.createSourceFile(k,v,ts.ScriptTarget.Latest,true));
    const all=files.flatMap(f=>[...f.statements]);
    const interfaces=all.filter(ts.isInterfaceDeclaration);
    const has=(node,...keys)=>keys.every(k=>node.members.some(m=>m.name?.text===k));
    const state=one(interfaces.filter(n=>has(n,'items','bombs','score','phase','elapsed','seed')),'round');
    const entity=one(interfaces.filter(n=>has(n,'vx','vy','radius','kind','id')),'projectile');
    const rules=state.getSourceFile();
    const funcs=rules.statements.filter(n=>ts.isFunctionDeclaration(n)&&n.modifiers?.some(m=>m.kind===ts.SyntaxKind.ExportKeyword));
    const uses=f=>f.parameters[0]?.type?.getText()===state.name.text;
    const init=one(funcs.filter(f=>f.type?.getText()===state.name.text),'initial state');
    const hit=one(funcs.filter(f=>uses(f)&&f.parameters.length===3&&f.type?.getText()===entity.name.text+'[]'),'sweep');
    const step=one(funcs.filter(f=>uses(f)&&f.parameters.length===2&&f.parameters[1].type?.kind===ts.SyntaxKind.NumberKeyword),'advance');
    const release=one(funcs.filter(f=>uses(f)&&f.parameters.length===1&&f.body?.getText().includes('combo')),'release');
    const candidates=[];
    function visit(n){
      if(ts.isCallExpression(n)&&n.expression.getText()===hit.name.text){
        let method=n,owner=n;
        while(method&&!ts.isMethodDeclaration(method))method=method.parent;
        while(owner&&!ts.isClassDeclaration(owner))owner=owner.parent;
        const x=n.arguments[0];
        if(method&&owner&&x&&ts.isPropertyAccessExpression(x)&&x.expression.kind===ts.SyntaxKind.ThisKeyword&&method.parameters.length===2){
          candidates.push({file:n.getSourceFile().fileName,controller:owner.name.text,state:x.name.text,cut:method.name.getText()});
        }
      }
      ts.forEachChild(n,visit);
    }
    files.forEach(visit);
    const b=one(candidates,'input binding');
    const owner=one(all.filter(x=>ts.isClassDeclaration(x)&&x.name?.text===b.controller),'controller');
    const action=one(owner.members.filter(m=>ts.isMethodDeclaration(m)&&m.parameters.length===1&&m.body?.getText().includes(init.name.text+'(')),'start action');
    const view=one(owner.members.filter(m=>ts.isPropertyDeclaration(m)&&m.type?.getText().endsWith('Hud')),'viewport');
    const boot=one(files.filter(f=>f.text.includes('new '+b.controller+'(')&&f.text.includes('game.init()')),'bootstrap');
    const names={state:b.state,cut:b.cut,controller:b.controller,action:action.name.getText(),hud:view.name.getText(),step:step.name.text,init:init.name.text,hit:hit.name.text,release:release.name.text};
    if(Object.values(names).some(k=>!/^[A-Za-z_]\w*$/.test(k)))throw Error('identifier');
    return {...b,...names,boot:boot.fileName,rules:rules.fileName};
  }
  function compile(ts,input){
    const g=discover(ts,input);
    const graph={...g,world:1,family:'blade',programs:['solo','sweep','sweep+forecast'],skills:['intercept','forecast','chain']};
    const source=[
      'type P={x:number;y:number};',
      'interface Client{'+g.state+':unknown;'+g.hud+':{view:P&{scale:number}};'+g.action+'(s:string):void;'+g.cut+'(a:P,b:P):void}',
      'function state(c:Client){return c.'+g.state+'}',
      'function action(c:Client,k:string){c.'+g.action+'(k)}',
      'function cut(c:Client,a:P,b:P){const v=c.'+g.hud+'.view;const screen=(p:P)=>({x:v.x+p.x*v.scale,y:v.y+p.y*v.scale});c.'+g.cut+'(screen(a),screen(b))}',
      'function predict(p:P&{vx:number;vy:number},h:number,t:number){return {x:p.x+p.vx*t,y:p.y+p.vy*t+h*1.4*t*t}}',
      'installBlade({state,action,cut,predict});'
    ].join('\n');
    const files={'pilot.ts':source,'env.d.ts':'interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installBlade(x:unknown):void;'};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(files,f)?ts.createSourceFile(f,files[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(n,t)=>{if(n==='pilot.js')js=t},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:f=>Object.hasOwn(files,f),readFile:f=>files[f]};
    const program=ts.createProgram(Object.keys(files),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const diag=ts.getPreEmitDiagnostics(program);
    if(diag.length||program.emit().emitSkipped||!js)throw Error('pilot compilation '+diag.map(d=>d.code));
    return {graph,js,source,compiler:ts.version,diagnostics:0,repairs:[]};
  }
  root.SkillCompiler=root.BladeCompiler={discover,compile};
})(globalThis);
