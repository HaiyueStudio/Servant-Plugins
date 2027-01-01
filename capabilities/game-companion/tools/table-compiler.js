// Infer fixed-step, paired actuator games from relationships, never from a title.
(function(root){
  function one(xs,k){
    if(xs.length!==1)throw Error('ambiguous '+k+' '+xs.length);
    return xs[0];
  }
  function discover(ts,input){
    const files=Object.entries(input.files).map(([f,t])=>ts.createSourceFile(f,t,ts.ScriptTarget.Latest,true));
    if(files.some(f=>f.parseDiagnostics.length))throw Error('invalid TypeScript');
    const classes=files.flatMap(f=>f.statements.filter(ts.isClassDeclaration));
    const visit=(n,fn)=>{fn(n);ts.forEachChild(n,x=>visit(x,fn))};
    const keys=['ArrowLeft','ArrowRight','ArrowDown','ArrowUp','KeyP','KeyR'];
    const layouts=[];
    for(const f of files)visit(f,n=>{
      if(!ts.isObjectLiteralExpression(n))return;
      const pairs=n.properties.filter(p=>ts.isPropertyAssignment(p)&&ts.isStringLiteral(p.initializer));
      const layout=Object.fromEntries(pairs.map(p=>[p.name.text,p.initializer.text]));
      if(keys.every(k=>layout[k]))layouts.push({layout,rules:f.fileName});
    });
    const {layout,rules}=one(layouts,'action map');
    const controls=keys.map(k=>layout[k]);
    if(new Set(controls).size!==6||controls.some(k=>!/^\w+$/.test(k)))throw Error('conflicting controls');
    const methods=c=>c.members.filter(ts.isMethodDeclaration);
    const typed=(m,...args)=>args.length===m.parameters.length&&args.every((a,i)=>m.parameters[i].type?.getText()===a);
    const game=one(classes.filter(c=>methods(c).some(m=>typed(m,'number','number','number','number')&&m.getText().includes('teleportBody'))&&
      methods(c).some(m=>m.getText().includes('setAngularVelocity')&&m.getText().includes('getLinearVelocity'))),'physics controller');
    const method=(c,test)=>one(methods(c).filter(test),'actuator').name.text;
    const fixture=method(game,m=>typed(m,'number','number','number','number')&&m.getText().includes('teleportBody'));
    const step=method(game,m=>typed(m)&&m.getText().includes('getLinearVelocity')&&m.getText().includes('setAngularVelocity'));
    const frame=method(game,m=>typed(m,'number')&&m.getText().includes('this.'+step+'('));
    const snap=method(game,m=>typed(m)&&m.getText().includes('.resourceSnapshot('));
    const reset=method(game,m=>typed(m)&&m.getText().includes('teleportBody')&&m.getText().includes('.reset('));
    const pause=method(game,m=>typed(m,'boolean')&&m.getText().includes('.reset('));
    const drivers=[];
    for(const m of game.members){
      if(!m.initializer||!ts.isNewExpression(m.initializer))continue;
      for(const c of classes)if(c.name?.text===m.initializer.expression.getText()&&c.getText().includes('pointercancel')&&c.getText().includes('keydown'))drivers.push({c,slot:m.name.text});
    }
    const {c,slot}=one(drivers,'input device');
    const press=method(c,m=>m.parameters.length===2&&m.parameters[1].type?.getText()==='number'&&m.getText().includes('.add('));
    const release=method(c,m=>m.parameters[0]?.type?.getText()==='number'&&m.getText().includes('.delete('));
    const poles=[];
    visit(game,n=>{
      if(ts.isCallExpression(n)&&n.arguments.length===3&&[ts.SyntaxKind.FalseKeyword,ts.SyntaxKind.TrueKeyword].includes(n.arguments[2].kind)){
        const [x,y]=n.arguments.slice(0,2).map(a=>Number(a.getText()));
        if(Number.isFinite(x)&&Number.isFinite(y))poles.push([x,y]);
      }
    });
    if(poles.length!==2||poles[0][1]!==poles[1][1]||poles[0][0]>=poles[1][0])throw Error('ambiguous geometry');
    const starts=[];
    for(const f of files)visit(f,n=>{
      if(ts.isVariableDeclaration(n)&&n.initializer&&ts.isNewExpression(n.initializer)&&n.initializer.expression.getText()===game.name.text&&f.text.includes(n.name.getText()+'.init('))
        starts.push({boot:f.fileName,instance:n.name.getText()});
    });
    const binding={controller:game.name.text,...one(starts,'boot'),snap,frame,step,reset,fixture,pause,slot,press,release};
    for(const [k,v] of Object.entries(binding))if(k!=='boot'&&!/^[$A-Za-z_][$\w]*$/.test(v))throw Error('unsafe member');
    return {...binding,controls,poles,rules,file:game.getSourceFile().fileName,sessionFile:c.getSourceFile().fileName};
  }
  function compile(ts,input){
    const g=discover(ts,input);
    const graph={...g,world:1,family:'table',programs:['observe','project','intercept'],skills:['serve','intercept','lead']};
    const source=[
      'type Pad={'+g.press+'(k:string,i:number):void;'+g.release+'(i:number,c:boolean):void};',
      'type Game={'+g.slot+':Pad;'+g.snap+'():unknown;'+g.step+'():void;'+g.reset+'():void;'+g.fixture+'(x:number,y:number,v:number,w:number):void;'+g.pause+'(p:boolean):void};',
      'const buttons='+JSON.stringify(g.controls)+';',
      'function read(g:Game){return g.'+g.snap+'()}',
      'function toggle(g:Game,i:number,v:boolean){if(v)g.'+g.slot+'.'+g.press+'(buttons[i],-100-i);else g.'+g.slot+'.'+g.release+'(-100-i,true)}',
      'function pause(g:Game,v:boolean){g.'+g.pause+'(v)}',
      'function reset(g:Game){g.'+g.reset+'()}',
      'function tick(g:Game){g.'+g.step+'()}',
      'function drop(g:Game,x:number,y:number,u:number,v:number){g.'+g.fixture+'(x,y,u,v)}',
      'installTable({read,toggle,pause,reset,tick,drop,poles:'+JSON.stringify(g.poles)+'});'
    ].join('\n');
    const files={'pilot.ts':source,'env.d.ts':'interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installTable(x:unknown):void;'};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(files,f)?ts.createSourceFile(f,files[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(n,t)=>{if(n==='pilot.js')js=t},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:f=>Object.hasOwn(files,f),readFile:f=>files[f]};
    const program=ts.createProgram(Object.keys(files),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const diag=ts.getPreEmitDiagnostics(program);
    if(diag.length||program.emit().emitSkipped||!js)throw Error('pilot compilation '+diag.map(d=>d.code));
    return {graph,js,source,compiler:ts.version,diagnostics:0,repairs:[]};
  }
  root.TableCompiler=root.SkillCompiler={discover,compile};
})(globalThis);
