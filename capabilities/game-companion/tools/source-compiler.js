// Pure TypeScript AST inspection. No imports, execution or project compiler plugins.
// This same file runs in the SDK and in the native builder's offline compiler page.
(function(root){
'use strict';
const check=(ok,msg)=>{if(!ok)throw Error(msg)};
const identifier=name=>{
  check(/^[a-zA-Z_$][a-zA-Z_$0-9]*$/.test(name)&&!['__proto__','constructor','prototype'].includes(name),'不安全的属性名');
  return name;
};
function analyze(ts,files,entry){
  const units=new Map();
  for(const [path,raw] of Object.entries(files)){
    const sf=ts.createSourceFile(path,raw,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
    check(!sf.parseDiagnostics.length,'源码语法错误 '+path);
    units.set(path,sf);
  }
  function all(node,test){
    const found=[];function walk(n){if(test(n))found.push(n);ts.forEachChild(n,walk)} walk(node);return found;
  }
  const one=(items,role)=>{check(items.length===1,role+' 需唯一匹配，实际 '+items.length);return items[0]};
  const resolve=(from,spec)=>{
    if(!spec.startsWith('.'))return;
    const seg=from.split('/');seg.pop();
    for(const p of spec.split('/')){if(p==='..')seg.pop();else if(p!=='.')seg.push(p)}
    return units.get(seg.join('/').replace(/\.js$/,'')+'.ts');
  };
  const seen=new Set();
  function visit(sf){
    if(!sf||seen.has(sf))return;
    seen.add(sf);
    for(const n of sf.statements)if((ts.isImportDeclaration(n)||ts.isExportDeclaration(n))&&n.moduleSpecifier)visit(resolve(sf.fileName,n.moduleSpecifier.text));
  }
  visit(units.get(entry));
  const calls=(n)=>all(n,ts.isCallExpression);
  const name=n=>n.name?.getText();
  const text=n=>n.getText().replace(/[?!]/g,'');
  const bindings=[];
  for(const sf of seen)for(const stmt of sf.statements.filter(ts.isVariableStatement)){
    for(const decl of stmt.declarationList.declarations){
      if(!decl.initializer||!ts.isNewExpression(decl.initializer))continue;
      const id=decl.initializer.expression.getText();
      for(const imp of sf.statements.filter(ts.isImportDeclaration)){
        const origin=resolve(sf.fileName,imp.moduleSpecifier.text);
        if(!origin)continue;
        const ref=imp.importClause?.namedBindings?.elements?.find(i=>i.name.text===id);
        if(!ref)continue;
        const klass=origin.statements.find(n=>ts.isClassDeclaration(n)&&name(n)===(ref.propertyName?.text||id));
        if(klass&&calls(sf).some(n=>text(n.expression)===name(decl)+'.init'))bindings.push({sf,origin,klass,receiver:name(decl)});
      }
    }
  }
  const {sf,origin,klass,receiver}=one(bindings,'可初始化游戏实例');
  const methods=klass.members.filter(ts.isMethodDeclaration);
  const releases=calls(klass).filter(n=>n.arguments[0]?.text==='pointerup');
  const release=one(releases,'指针释放路径');
  const invokes=calls(release).map(n=>text(n.expression));
  // Match the *actual* release path, never comments or unrelated identifiers.
  const executed=methods.filter(m=>invokes.includes('this.'+name(m)));
  const snap=one(executed.filter(m=>calls(m).some(n=>n.expression.getText()==='snapGroup')),'吸附动作');
  const join=one(calls(snap).filter(n=>n.expression.getText()==='snapGroup'),'吸附接口');
  const local=one(all(snap,ts.isVariableDeclaration).filter(n=>name(n)===text(join.arguments[0])),'棋盘变量');
  const board=text(local.initializer).split('.');
  check(board.shift()==='this'&&board.length>=1&&board.length<=4,'棋盘引用不支持');
  const selected=text(join.arguments[1]).split('.');
  check(selected.length===2&&selected[0]==='this','未识别选中组');
  const imp=one(origin.statements.filter(n=>ts.isImportDeclaration(n)&&n.importClause?.namedBindings?.elements?.some(i=>i.name.text==='snapGroup')),'纯规则依赖');
  const rules=resolve(origin.fileName,imp.moduleSpecifier.text);
  check(rules,'规则源码不完整');
  const api=['createPuzzle','isGroupPlaced','isPuzzleComplete','areNeighbors','pieceCenter','rotateGroup','snapGroup'];
  const functions=rules.statements.filter(n=>ts.isFunctionDeclaration(n)&&n.modifiers?.some(m=>m.kind===ts.SyntaxKind.ExportKeyword));
  for(const k of api)check(functions.some(f=>name(f)===k),'缺少规则 '+k);
  const shape=rules.statements.find(n=>ts.isInterfaceDeclaration(n)&&name(n)==='Group');
  check(shape&&['id','angle','pieces'].every(k=>shape.members.some(p=>name(p)===k)),'拼块类型不匹配');
  const field=(type,key)=>type?.members.find(p=>name(p)===key)?.type?.getText();
  const model=rules.statements.find(n=>ts.isInterfaceDeclaration(n)&&name(n)==='Puzzle');
  check(field(model,'groups')==='Group[]'&&field(model,'moves')==='number'&&field(shape,'angle')==='number'&&field(shape,'pieces')==='number[]','棋盘字段类型不兼容');
  const rotation=functions.find(f=>name(f)==='rotateGroup');
  check(rotation.parameters.map(p=>p.type?.getText()).join(',')==='Puzzle,Group,number'&&rotation.type?.getText()==='boolean','旋转参数不兼容');
  check(calls(snap).some(n=>text(n.expression)==='isPuzzleComplete'),'完成条件不匹配');
  const save=one(executed.filter(m=>calls(m).some(c=>text(c.expression).endsWith('.save'))),'保存动作');
  const refresh=one(executed.filter(m=>calls(m).some(c=>text(c.expression)==='placedPieces'||text(c.expression)==='puzzleProgress')),'刷新动作');
  const drag=one(all(release,ts.isBinaryExpression).filter(n=>n.operatorToken.kind===ts.SyntaxKind.EqualsToken&&n.right.kind===ts.SyntaxKind.NullKeyword&&/^this\.\w+$/.test(text(n.left))).map(n=>text(n.left).slice(5)).filter((x,i,a)=>a.indexOf(x)===i&&all(release,ts.isPropertyAccessExpression).some(p=>text(p)===`this.${x}.group`)),'拖动锁');
  const actions={snap:name(snap),refresh:name(refresh),save:name(save)};
  [receiver,...board,selected[1],drag,...Object.values(actions)].forEach(identifier);
  return {entry,reachable:seen.size,bootstrap:sf.fileName,receiver,controller:name(klass),controllerFile:origin.fileName,rules:rules.fileName,board,selected:selected[1],drag,actions,api,releaseLine:origin.getLineAndCharacterOfPosition(release.getStart()).line+1};
}
function compile(ts,input){
  const a=analyze(ts,input.files,input.entry);
  const nested=[...a.board].reverse().reduce((t,k)=>'{'+k+':'+t+'}','Board');
  const binding='interface Group {id:number;angle:number;x:number;y:number;pieces:number[]}\n'+
    'interface Board {groups:Group[];moves:number;sphere?:unknown;pieces:unknown[];cutStyle:string}\n'+
    'interface Controller extends Root {'+a.selected+':Group|null;'+a.drag+':unknown;'+Object.values(a.actions).map(k=>k+'():void;').join('')+'}\n'+
    'type Root='+nested+';\n'+
    'function observe(c:Controller):Board{return c.'+a.board.join('.')+'}\n'+
    'function manual(c:Controller):boolean{return !!c.'+a.drag+'}\n'+
    'function align(p:Board,g:Group,rotate:(p:Board,g:Group,n:number)=>boolean):boolean{if(g.angle&&!rotate(p,g,-g.angle))return false;g.x=0;g.y=0;return true}\n'+
    'function dropGroup(c:Controller,g:Group):void{c.'+a.selected+'=g;c.'+a.actions.snap+'();observe(c).moves++;c.'+a.actions.refresh+'();c.'+a.actions.save+'()}\n'+
    'globalThisAdapter({observe,manual,dropGroup,align});';
  const prelude='interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function globalThisAdapter(api:{align:typeof align;observe:(c:Controller)=>Board; manual:(c:Controller)=>boolean; dropGroup:(c:Controller,g:Group)=>void}):void;';
  const sources={'adapter.ts':binding,'builtin.d.ts':prelude};
  const options={noLib:true,noEmitOnError:true,strict:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020};
  let js='';
  const host={getSourceFile:(p,v)=>Object.hasOwn(sources,p)?ts.createSourceFile(p,sources[p],v):undefined,
    getDefaultLibFileName:()=>'',writeFile:(path,data)=>{if(path==='adapter.js')js=data},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:p=>p,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',
    fileExists:p=>Object.hasOwn(sources,p),readFile:p=>sources[p]};
  const program=ts.createProgram(Object.keys(sources),options,host);
  const issues=ts.getPreEmitDiagnostics(program);
  check(!issues.length,issues.map(i=>ts.flattenDiagnosticMessageText(i.messageText,' ')).join('\n').slice(0,640));
  check(!program.emit().emitSkipped&&js.length>50,'适配器编译失败');
  return {graph:a,source:binding,js,compiler:ts.version,diagnostics:0};
}
root.AdapterCompiler={analyze,compile};
})(globalThis);
