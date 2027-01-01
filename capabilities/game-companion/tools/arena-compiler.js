// A binding is a relationship between a real input call, a controller and a rules object.
(function(root){
  function one(xs,label){
    if(xs.length!==1)throw Error('ambiguous '+label+' '+xs.length);
    return xs[0];
  }
  function discover(ts,input){
    const files=Object.entries(input.files).map(([name,text])=>ts.createSourceFile(name,text,ts.ScriptTarget.Latest,true));
    const classes=files.flatMap(f=>[...f.statements].filter(ts.isClassDeclaration));
    const has=(cls,...keys)=>keys.every(k=>cls.members.some(m=>m.name?.text===k));
    const engine=one(classes.filter(c=>has(c,'enemies','player','alive','shots','canSee','health','move','reload','hits')),'arena model');
    const bindings=[];
    for(const c of classes){
      for(const m of c.members){
        if(!ts.isPropertyDeclaration(m)||!m.initializer||!ts.isNewExpression(m.initializer)||
          m.initializer.expression.getText()!==engine.name.text)continue;
        const actions=[],ticks=[],inputs=[];
        const walk=n=>{
          if(ts.isCallExpression(n)){
            const fn=n.expression;
            if(ts.isIdentifier(fn)&&!n.arguments.length&&ts.isConditionalExpression(n.parent)&&
              ts.isVariableDeclaration(n.parent.parent)){
              const key=n.parent.parent.name.getText();
              const uses=c.getText();
              if(['values.rx','values.ry','pressed.has','held.has'].every(p=>uses.includes(key+'.'+p)))inputs.push(fn.text);
            }
            if(ts.isPropertyAccessExpression(fn)&&fn.expression.getText()==='this.'+m.name.getText()){
              if(n.arguments.length===4)ticks.push(fn.name.text);
              if(n.arguments.length===1&&ts.isIdentifier(n.arguments[0]))actions.push(fn.name.text);
            }
          }
          ts.forEachChild(n,walk);
        };
        walk(c);
        if(inputs.length)bindings.push({controller:c.name.text,state:m.name.getText(),file:c.getSourceFile().fileName,
          pad:one(inputs,'dual input'),step:one(ticks,'update'),trigger:one(actions,'button')});
      }
    }
    const binding=one(bindings,'controller');
    const boot=[];
    for(const f of files){
      const walk=n=>{
        if(ts.isVariableDeclaration(n)&&n.initializer&&ts.isNewExpression(n.initializer)&&
          n.initializer.expression.getText()===binding.controller&&f.text.includes('await '+n.name.getText()+'.init('))
          boot.push({boot:f.fileName,instance:n.name.getText()});
        ts.forEachChild(n,walk);
      };
      walk(f);
    }
    const g={...binding,...one(boot,'startup'),rules:engine.getSourceFile().fileName,model:engine.name.text};
    for(const [k,v] of Object.entries(g))if(!['file','boot','rules'].includes(k)&&!/^[$A-Za-z_][$\w]*$/.test(v))throw Error('invalid member');
    if(!has(engine,g.step,g.trigger))throw Error('unresolved actions');
    return g;
  }
  function compile(ts,input){
    const g=discover(ts,input);
    const graph={...g,world:1,family:'arena',programs:['scan','track','forecast','gate'],skills:['sight','rhythm','anticipate']};
    const source=[
      'type Game={'+g.state+':unknown};',
      'function read(c:Game){return c.'+g.state+'}',
      'function create(r:{'+g.model+':new(seed:number)=>unknown},seed:number){return new r.'+g.model+'(seed)}',
      'function trigger(s:{'+g.trigger+'(fire:boolean):void},v:boolean){s.'+g.trigger+'(v)}',
      'function tick(s:{'+g.step+'(t:number,p:unknown,a:number,b:unknown):void},t:number,p:unknown,a:number,b:unknown){s.'+g.step+'(t,p,a,b)}',
      'installArena({read,create,trigger,tick});'
    ].join('\n');
    const files={'pilot.ts':source,'env.d.ts':'interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installArena(x:unknown):void;'};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(files,f)?ts.createSourceFile(f,files[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(n,t)=>{if(n==='pilot.js')js=t},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:f=>Object.hasOwn(files,f),readFile:f=>files[f]};
    const program=ts.createProgram(Object.keys(files),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const diag=ts.getPreEmitDiagnostics(program);
    if(diag.length||program.emit().emitSkipped||!js)throw Error('pilot compilation '+diag.map(d=>d.code));
    return {graph,js,source,compiler:ts.version,diagnostics:0,repairs:[]};
  }
  root.ArenaCompiler=root.SkillCompiler={discover,compile};
})(globalThis);
