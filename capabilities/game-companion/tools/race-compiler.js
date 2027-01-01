// Discover a fixed-step driving interface by type shape and actual call sites.
// Only names of verified identifiers and bounded numeric coefficients reach the emitter.
(function(root){
  function one(items,role){
    if(items.length!==1)throw Error('ambiguous '+role+' ('+items.length+')');
    return items[0];
  }
  function discover(ts,input){
    const files=Object.entries(input.files).map(([k,v])=>ts.createSourceFile(k,v,ts.ScriptTarget.Latest,true));
    const all=files.flatMap(f=>[...f.statements]);
    const shape=(...fields)=>one(all.filter(n=>ts.isInterfaceDeclaration(n)&&fields.every(f=>
      n.members.some(m=>m.name?.text===f&&m.type?.kind===ts.SyntaxKind.NumberKeyword))),fields.join('/'));
    const pose=shape('headingOffset','lateral','speed','distance','health');
    const pad=shape('steer','brake','throttle');
    const declares=n=>n.modifiers?.some(m=>m.kind===ts.SyntaxKind.ExportKeyword);
    const rules=pose.getSourceFile(), funcs=rules.statements.filter(n=>ts.isFunctionDeclaration(n)&&declares(n));
    const advance=one(funcs.filter(n=>n.parameters[1]?.type?.getText()===pose.name.text&&n.parameters[2]?.type?.getText()===pad.name.text),'integrator');
    const init=one(funcs.filter(n=>n.type?.getText()===pose.name.text&&!n.parameters.length),'reset');
    const bindings=[];
    function walk(n){
      if(ts.isCallExpression(n)&&n.expression.getText()===advance.name.text&&n.arguments[2]?.getText()==='controls'){
        let owner=n;while(owner&&!ts.isClassDeclaration(owner))owner=owner.parent;
        if(owner&&ts.isPropertyAccessExpression(n.arguments[0])&&ts.isPropertyAccessExpression(n.arguments[1])){
          const [road,state]=n.arguments;
          if([road,state].every(x=>x.expression.kind===ts.SyntaxKind.ThisKeyword&&ts.isIdentifier(x.name)))
            bindings.push({file:n.getSourceFile().fileName,controller:owner.name.text,track:road.name.text,vehicle:state.name.text});
        }
      }
      ts.forEachChild(n,walk);
    }
    files.forEach(walk);
    const binding=one(bindings,'player control loop');
    const start=one(files.filter(f=>f.text.includes('new '+binding.controller+'(')&&f.text.includes('await game.init(canvas)')),'boot');
    const speed=one(rules.statements.filter(ts.isVariableStatement).flatMap(n=>[...n.declarationList.declarations])
      .filter(n=>n.name.getText()==='CRUISE_MAX_SPEED'&&n.initializer&&ts.isNumericLiteral(n.initializer)),'cruise').initializer.text;
    if(+speed<50||+speed>5000)throw Error('unsafe scale');
    const names=[binding.track,binding.vehicle,advance.name.text,init.name.text];
    if(names.some(n=>!/^\w+$/.test(n)))throw Error('unsafe binding');
    return {...binding,boot:start.fileName,rules:rules.fileName,step:names[2],init:names[3],speed:+speed};
  }
  function compile(ts,input){
    const g=discover(ts,input);
    const families=[];
    // Generate expressions from a small grammar. Each family is evaluated on the original engine.
    for(const projection of [false,true])for(const damping of [false,true]){
      const terms=['-s.lateral*0.008'];
      if(damping)terms.push('-s.headingOffset*4','-s.lateralSpeed*0.001');
      if(projection)terms.push('+turn*4');
      families.push(terms.join(''));
    }
    const graph={...g,world:1,family:'race',programs:families,skills:['center','preview','pace']};
    const source=[
      'type Pose={lateral:number;headingOffset:number;lateralSpeed:number;speed:number};',
      'function read(c:{'+g.track+':unknown;'+g.vehicle+':Pose}){return {track:c.'+g.track+',state:c.'+g.vehicle+'}}',
      'function drive(s:Pose,turn:number,w:number[]){',
      'const steer=['+families.join(',')+'][w[0]-1]||0;',
      'const pace='+g.speed+'*(0.72+0.04*w[1]);',
      'return {steer:steer>1?1:steer< -1?-1:steer,throttle:s.speed<pace?1:0,brake:0}}',
      'installRace({read,drive});'
    ].join('\n');
    const files={'pilot.ts':source,'env.d.ts':'interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installRace(x:unknown):void;'};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(files,f)?ts.createSourceFile(f,files[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(n,t)=>{if(n==='pilot.js')js=t},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:f=>Object.hasOwn(files,f),readFile:f=>files[f]};
    const program=ts.createProgram(Object.keys(files),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const diag=ts.getPreEmitDiagnostics(program);
    if(diag.length||program.emit().emitSkipped||!js)throw Error('pilot compilation '+diag.map(d=>d.code));
    return {graph,js,source,compiler:ts.version,diagnostics:0,repairs:[]};
  }
  root.SkillCompiler=root.RaceCompiler={discover,compile};
})(globalThis);
