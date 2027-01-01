// Detect a reversible lattice, its serial animator and the enclosing update loop.
(function(root){
  function one(xs,label){
    if(xs.length!==1)throw Error('ambiguous '+label+' '+xs.length);
    return xs[0];
  }
  function discover(ts,input){
    const files=Object.entries(input.files).map(([name,text])=>ts.createSourceFile(name,text,ts.ScriptTarget.Latest,true));
    const defs=files.flatMap(f=>[...f.statements]),classes=defs.filter(ts.isClassDeclaration);
    const type=m=>m?.type?.getText();
    const member=(n,test)=>one(n.members.filter(test),'member').name.getText();
    const aliases=defs.filter(ts.isTypeAliasDeclaration);
    const clean=t=>t?.replace(/\s/g,'');
    const signatures=defs.filter(ts.isInterfaceDeclaration);
    const command=one(signatures.filter(n=>n.members.length===3&&n.members.some(m=>clean(type(m))==='1|-1')&&n.members.some(m=>type(m)==='number')),'layer command');
    const move=command.name.text;
    const axis=member(command,m=>aliases.some(a=>type(m)===a.name.text&&clean(type(a))==='0|1|2'));
    const layer=member(command,m=>type(m)==='number');
    const direction=member(command,m=>clean(type(m))==='1|-1');
    const isMatrix=m=>aliases.some(a=>clean(type(a))==='[number,number,number]'&&clean(type(m))==='['+Array(3).fill(a.name.text).join()+']');
    const definition=one(signatures.filter(n=>n.members.some(isMatrix)),'basis');
    const basis=member(definition,isMatrix);
    const piece=definition.name.text;
    const model=one(classes.filter(n=>n.members.some(m=>type(m)===piece+'[]')),'lattice');
    const order=member(model,m=>ts.isPropertyDeclaration(m)&&type(m)==='number');
    const parts=member(model,m=>type(m)===piece+'[]');
    const takes=(m,t)=>ts.isMethodDeclaration(m)&&type(m.parameters[0])===t;
    const apply=member(model,m=>takes(m,move)&&m.parameters.length===2&&!!m.parameters[1].initializer);
    const solved=member(model,m=>ts.isGetAccessor(m)&&type(m)==='boolean');
    const fields=(method,test)=>{
      const names=new Set();
      function collect(n){if(test(n))names.add(n.name.text);ts.forEachChild(n,collect)}
      collect(model.members.find(m=>m.name?.text===method));return names;
    };
    const writes=fields(apply,n=>ts.isPropertyAccessExpression(n)&&ts.isBinaryExpression(n.parent)&&n.parent.left===n&&n.parent.operatorToken.kind===ts.SyntaxKind.EqualsToken);
    const tests=fields(solved,n=>ts.isPropertyAccessExpression(n)&&ts.isElementAccessExpression(n.parent)&&ts.isBinaryExpression(n.parent.parent)&&n.parent.parent.left===n.parent);
    const position=member(definition,m=>writes.has(m.name.text)&&m.name.text!==basis);
    const home=member(definition,m=>tests.has(m.name.text));
    const session=one(classes.filter(n=>n.members.some(m=>type(m)===model.name.text)),'animator');
    const state=member(session,m=>type(m)===model.name.text);
    const busy=member(session,m=>ts.isGetAccessor(m)&&type(m)==='boolean');
    const turn=member(session,m=>takes(m,move)&&type(m)==='boolean'&&m.getText().includes('this.'+busy));
    const update=member(session,m=>takes(m,'number')&&type(m)==='boolean'&&m.getText().includes('this.'+state+'.'+apply+'('));
    const owns=m=>m.initializer&&ts.isNewExpression(m.initializer)&&m.initializer.expression.getText()===session.name.text;
    const controller=one(classes.filter(n=>n.members.some(owns)),'controller');
    const slot=member(controller,owns);
    const open=member(controller,m=>ts.isMethodDeclaration(m)&&m.parameters.length===1&&m.getText().includes('new '+session.name.text+'('+m.parameters[0].name.getText()+')'));
    const boots=[];
    function walk(n){
      if(ts.isVariableDeclaration(n)&&n.initializer&&ts.isNewExpression(n.initializer)&&n.initializer.expression.getText()===controller.name.text&&n.getSourceFile().text.includes('await '+n.name.getText()+'.init('))
        boots.push({boot:n.getSourceFile().fileName,instance:n.name.getText()});
      ts.forEachChild(n,walk);
    }
    files.forEach(walk);
    const g={...one(boots,'startup'),model:model.name.text,controller:controller.name.text,axis,layer,direction,order,home,position,basis,slot,state,parts,apply,solved,busy,turn,update,open,
      rules:model.getSourceFile().fileName,sessionFile:session.getSourceFile().fileName,file:controller.getSourceFile().fileName};
    for(const [k,v] of Object.entries(g))if(!['file','boot','rules','sessionFile'].includes(k)&&!/^[$A-Za-z_][$\w]*$/.test(v))throw Error('invalid member');
    return g;
  }
  function compile(ts,input){
    const g=discover(ts,input);
    const graph={...g,world:1,family:'cube',programs:['probe','compose','meet'],skills:['permutation','inverse','frontier']};
    const fields=Object.fromEntries(['axis','layer','direction','order','home','position','basis'].map(k=>[k,g[k]]));
    const source=[
      'type Game={'+g.slot+':unknown;'+g.open+'(k:string):void};',
      'type Session={'+g.state+':unknown;'+g.busy+':boolean;'+g.turn+'(m:unknown):boolean};',
      'type Board={'+g.parts+':unknown[];'+g.solved+':boolean;'+g.apply+'(m:unknown,record:boolean):void};',
      'function create(r:{'+g.model+':new(k:string)=>unknown},k:string){return new r.'+g.model+'(k)}',
      'function open(g:Game,k:string){g.'+g.open+'(k)}',
      'function read(g:Game){return g.'+g.slot+'}',
      'function board(s:Session){return s.'+g.state+'}',
      'function busy(s:Session){return s.'+g.busy+'}',
      'function turn(s:Session,m:unknown){return s.'+g.turn+'(m)}',
      'function parts(b:Board){return b.'+g.parts+'}',
      'function solved(b:Board){return b.'+g.solved+'}',
      'function apply(b:Board,m:unknown){b.'+g.apply+'(m,false)}',
      'installCube({create,open,read,board,busy,turn,parts,solved,apply,fields:'+JSON.stringify(fields)+'});'
    ].join('\n');
    const files={'pilot.ts':source,'env.d.ts':'interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installCube(x:unknown):void;'};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(files,f)?ts.createSourceFile(f,files[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(n,t)=>{if(n==='pilot.js')js=t},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:f=>Object.hasOwn(files,f),readFile:f=>files[f]};
    const program=ts.createProgram(Object.keys(files),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const diag=ts.getPreEmitDiagnostics(program);
    if(diag.length||program.emit().emitSkipped||!js)throw Error('pilot compilation '+diag.map(d=>d.code));
    return {graph,js,source,compiler:ts.version,diagnostics:0,repairs:[]};
  }
  root.CubeCompiler=root.SkillCompiler={discover,compile};
})(globalThis);
