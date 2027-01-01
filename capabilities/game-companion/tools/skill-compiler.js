// Source-only family discovery. The scanner never evaluates project code.
(function(root){
'use strict';
function requireFact(ok,why){if(!ok)throw Error(why)}
function single(xs,why){requireFact(xs.length===1,why+' 需唯一匹配，实际 '+xs.length);return xs[0]}
function safe(s){requireFact(/^[A-Za-z_$][A-Za-z0-9_$]*$/.test(s)&&!['__proto__','prototype','constructor'].includes(s),'非法绑定');return s}
function tree(ts,{entry,files}){
  const units=new Map();
  function load(key){
    if(units.has(key)||!Object.hasOwn(files,key))return;
    const u=ts.createSourceFile(key,files[key],ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
    requireFact(!u.parseDiagnostics.length,'语法错误 '+key);
    units.set(key,u);
    for(const n of u.statements)if(ts.isImportDeclaration(n)||ts.isExportDeclaration(n)){
      const spec=n.moduleSpecifier?.text;
      if(!spec?.startsWith('.'))continue;
      const path=key.split('/').slice(0,-1);
      for(const part of spec.split('/'))if(part==='..')path.pop();else if(part!=='.')path.push(part);
      load(path.join('/').replace(/\.js$/,'')+'.ts');
    }
  }
  load(entry);
  const all=(node,pred)=>{
    const out=[];
    function visit(n){if(pred(n))out.push(n);ts.forEachChild(n,visit)}
    visit(node);return out;
  };
  const list=[...units.values()],main=units.get(entry);
  requireFact(main,'入口文件不可读');
  const funcs=list.flatMap(u=>u.statements.filter(n=>ts.isFunctionDeclaration(n)&&n.modifiers?.some(m=>m.kind===ts.SyntaxKind.ExportKeyword)));
  const byName=k=>funcs.filter(f=>f.name?.text===k);
  const calls=(u,name)=>all(u,n=>ts.isCallExpression(n)&&n.expression.getText()===name);
  const interfaces=list.flatMap(u=>u.statements.filter(ts.isInterfaceDeclaration));
  const fields=n=>Object.fromEntries(n.members.map(m=>[m.name?.getText(),m.type?.getText()]));
  return {entry,list,main,all,funcs,byName,calls,interfaces,fields};
}
function describe(ts,input){
  const {entry,main,list,interfaces,fields,byName,all,calls}=tree(ts,input);
  const line=n=>n.getSourceFile().getLineAndCharacterOfPosition(n.getStart()).line+1;
  const decls=all(main,ts.isVariableDeclaration);
  const exports=main.statements.filter(ts.isVariableStatement).flatMap(n=>[...n.declarationList.declarations]);
  const gateModel=interfaces.filter(n=>fields(n).gates&&fields(n).hits);
  if(gateModel.length){
    const model=single(gateModel,'轨道状态'),type=fields(model);
    requireFact(type.angle==='number'&&type.time==='number'&&type.hits==='number','状态字段不兼容');
    const gate=single(interfaces.filter(n=>n.name.text+'[]'===type.gates),'障碍类型');
    requireFact(['z','angle','spin','width'].every(k=>fields(gate)[k]==='number')&&fields(gate).passed==='boolean','缺少障碍位置');
    const rules=model.getSourceFile();
    const advance=single(rules.statements.filter(n=>ts.isFunctionDeclaration(n)&&n.parameters.length===3&&n.parameters[0]?.type?.getText()===model.name.text&&n.type?.getText()==='void'),'状态推进');
    const update=single(calls(main,advance.name.text),'帧输入');
    requireFact(update.arguments.length===3,'缺少方向');
    const [state,dt,control]=update.arguments;
    const sign=ts.isPrefixUnaryExpression(control)&&control.operator===ts.SyntaxKind.MinusToken?-1:1;
    const expr=sign===1?control:control.operand;
    requireFact(ts.isCallExpression(expr)&&expr.expression.getText()==='Math.sign'&&expr.arguments.length===1,'方向表达式不支持');
    const axis=safe(expr.arguments[0].getText());
    const local=single(decls.filter(d=>d.name.getText()===axis),'方向变量');
    const keyboard=all(local,n=>ts.isCallExpression(n)&&n.expression.getText().endsWith('.has')&&ts.isStringLiteral(n.arguments[0]));
    const left=single(keyboard.filter(n=>n.arguments[0].text==='ArrowLeft'),'左键');
    const right=single(keyboard.filter(n=>n.arguments[0].text==='ArrowRight'),'右键');
    const keys=safe(left.expression.expression.getText());
    requireFact(keys===right.expression.expression.getText()&&exports.some(d=>d.name.getText()===keys&&ts.isNewExpression(d.initializer)&&d.initializer.expression.getText()==='Set'),'输入集合不明确');
    const diff=local.initializer;
    requireFact(ts.isBinaryExpression(diff)&&diff.operatorToken.kind===ts.SyntaxKind.MinusToken&&right.end<=diff.left.end&&left.pos>=diff.right.pos,'按键方向存在歧义');
    const round=safe(state.getText());
    const init=single(exports.filter(d=>d.name.getText()===round),'游戏实例');
    const create=single(all(init,n=>ts.isCallExpression(n)&&byName(n.expression.getText()).some(f=>f.type?.getText()===model.name.text)),'开局函数');
    for(const k of ['gateBands','deltaAngle','speed','collidesWithGate'])single(byName(k),'规则 '+k);
    requireFact(calls(advance,'collidesWithGate').length===1,'碰撞路径丢失');
    const lost=single(all(advance,n=>ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.GreaterThanToken&&n.left.getText().endsWith('.hits')&&ts.isNumericLiteral(n.right)),'失败门槛');
    const crossing=single(all(advance,n=>ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.LessThanToken&&n.left.getText().endsWith('.z')&&ts.isNumericLiteral(n.right)&&ts.isBinaryExpression(n.parent)&&n.parent.operatorToken.kind===ts.SyntaxKind.AmpersandAmpersandToken&&all(n.parent.left,k=>ts.isBinaryExpression(k)&&k.operatorToken.kind===ts.SyntaxKind.GreaterThanEqualsToken&&k.right.getText()===n.right.text).length===1),'碰撞面');
    const action=single(main.statements.filter(n=>ts.isFunctionDeclaration(n)&&calls(n,create.expression.getText()).length===1),'开始与暂停');
    return {family:'orbit',entry,controller:round,update:safe(advance.name.text),create:safe(create.expression.getText()),action:safe(action.name.text),
      dt:safe(dt.getText()),axis,keys,sign,rules:rules.fileName,frameLine:line(update),collisionLine:line(crossing),plane:Number(crossing.right.text),loss:Number(lost.right.text)+1,
      skills:['trajectory','avoid','yield'],controls:[left.arguments[0].text,right.arguments[0].text],axisVisible:exports.includes(local)};
  }
  const grids=interfaces.filter(n=>['walls','goal','holes','rows','columns'].every(k=>fields(n)[k]));
  if(grids.length){
    const layout=single(grids,'迷宫地图');
    const moves={};
    for(const u of list)for(const n of all(u,ts.isIfStatement)){
      const keys=all(n.expression,k=>ts.isStringLiteral(k)&&/^Arrow(Up|Right|Down|Left)$/.test(k.text));
      const writes=all(n.thenStatement,k=>ts.isBinaryExpression(k)&&[ts.SyntaxKind.PlusEqualsToken,ts.SyntaxKind.MinusEqualsToken].includes(k.operatorToken.kind));
      if(keys.length===1&&writes.length===1){
        const code=keys[0].text;requireFact(!moves[code],'方向键歧义');
        moves[code]={axis:safe(writes[0].left.getText().split('.').at(-1)),sign:writes[0].operatorToken.kind===ts.SyntaxKind.PlusEqualsToken?1:-1};
      }
    }
    requireFact(Object.keys(moves).length===4,'缺失倾斜动作');
    for(const name of ['generateMaze','openNeighbors','isHole'])single(byName(name),name);
    return {family:'grid',entry,controller:layout.name.text,rules:layout.getSourceFile().fileName,moves,skills:['path','avoid'],goal:'goal',hazard:'holes'};
  }
  if(byName('selectLaserTarget').length&&byName('stepFireCooldown').length){
    const rules=single(byName('selectLaserTarget'),'瞄准规则').getSourceFile();
    for(const k of ['stepFireCooldown','createBombArea','isInsideBombArea','circlesOverlap','clampToPlayfield'])
      requireFact(single(byName(k),k).getSourceFile()===rules,'规则模块分散');
    const owner=single(list.flatMap(u=>u.statements.filter(n=>ts.isClassDeclaration(n)&&calls(n,'selectLaserTarget').length&&calls(n,'stepFireCooldown').length)),'战机控制器');
    const aim=single(calls(owner,'selectLaserTarget'),'锁定目标');
    const shoot=single(calls(owner,'stepFireCooldown'),'开火');
    const blast=single(calls(owner,'createBombArea'),'范围技能');
    const xy=aim.arguments.slice(0,2).map(n=>n.getText());
    requireFact(xy.join(',')===blast.arguments.map(n=>n.getText()).join(',')&&/^this\.\w+\.x$/.test(xy[0])&&xy[1]===xy[0].slice(0,-1)+'y','玩家坐标来源冲突');
    const actor=safe(xy[0].split('.')[1]);
    const fire=shoot.arguments[0].getText().split('.');
    requireFact(fire.length===3&&fire[1]===actor,'开火冷却来源不明确');
    const entries=owner.members.filter(ts.isPropertyDeclaration);
    const hostile=single(entries.filter(n=>n.type?.getText()==='Bullet[]'&&/enemy/i.test(n.name.getText())),'敌方弹幕');
    const enemy=single(entries.filter(n=>n.type?.getText()==='EnemyState[]'),'敌人列表');
    const skill=single(owner.members.filter(n=>ts.isMethodDeclaration(n)&&calls(n,'createBombArea').length),'范围技能入口');
    const count=single(all(skill,n=>ts.isPostfixUnaryExpression(n)&&n.operator===ts.SyntaxKind.MinusMinusToken&&ts.isPropertyAccessExpression(n.operand)&&n.operand.expression.kind===ts.SyntaxKind.ThisKeyword),'技能消耗');
    requireFact(/^this\.\w+$/.test(count.operand.getText()),'技能消耗来源不明确');
    return {family:'shooter',entry,rules:rules.fileName,controller:safe(owner.name.text),actor,fire:safe(fire[2]),
      enemy:safe(enemy.name.getText()),bullets:safe(hostile.name.getText()),stock:safe(count.operand.name.text),skill:safe(skill.name.getText()),
      aimLine:line(aim),fireLine:line(shoot),blastLine:line(blast),skills:['avoid','aim','cooldown','resource']};
  }
  throw Error('暂不支持的控制模型');
}
// Diagnostic-based repair is restricted to typed alternatives discovered in the input graph.
function emit(ts,g){
  const builtin='interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installSkill(x:unknown):void;';
  const repairs=[];
  for(let attempt=0;attempt<2;attempt++){
    let source;
    if(g.family==='shooter'){
      source='interface Body{x:number;y:number;radius:number}\ninterface Shot extends Body{vx:number;vy:number}\n'+
        'interface View{'+g.actor+':Body&{'+g.fire+':number};'+g.stock+':number;'+g.enemy+':Body[];'+g.bullets+':Shot[]}\n'+
        'function observe(c:View){return {player:c.'+g.actor+',cooldown:c.'+g.actor+'.'+g.fire+',stock:c.'+g.stock+',targets:c.'+g.enemy+',incoming:c.'+g.bullets+'}}\n'+
        'function command(danger:boolean,stock:number,inRange:number,ready:boolean,hasTarget:boolean){return {bomb:danger&&stock>0&&inRange>0,fire:ready&&hasTarget}}\ninstallSkill({observe,command});';
    }else if(g.family==='grid'){
      source='interface Cell{row:number;column:number}\nfunction command(a:Cell,b:Cell):string{const x=b.column-a.column,y=b.row-a.row;return x===1?"ArrowRight":x===-1?"ArrowLeft":y===1?"ArrowDown":y===-1?"ArrowUp":""}\ninstallSkill({command});';
    }else{
      const set='c.'+g.keys;
      const input=attempt?set+'.clear();if(d!==0)'+set+'.add(d<0?"'+g.controls[0]+'":"'+g.controls[1]+'")':'c.'+g.axis+'=d';
      source='interface State{angle:number;time:number;hits:number;phase:string;gates:unknown[]}\n'+
        'interface Controls{'+g.controller+':State;'+g.keys+':{clear():void;add(k:string):void;has(k:string):boolean};'+(g.axisVisible?g.axis+':number;':'')+'}\n'+
        'function observe(c:Controls):State{return c.'+g.controller+'}\n'+
        'function steer(c:Controls,d:number):void{'+input+'}\n'+
        'function direction(c:Controls):number{return '+(attempt?'('+set+'.has("'+g.controls[1]+'")?1:'+set+'.has("'+g.controls[0]+'")?-1:0)':'c.'+g.axis)+'}\n'+
        'installSkill({observe,steer,direction});';
    }
    const files={'binding.ts':source,'global.d.ts':builtin};
    const options={strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020};
    let js='';
    const host={getSourceFile:(p,v)=>Object.hasOwn(files,p)?ts.createSourceFile(p,files[p],v):undefined,
      getDefaultLibFileName:()=>'',writeFile:(p,data)=>{if(p==='binding.js')js=data},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:p=>p,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',
      fileExists:p=>Object.hasOwn(files,p),readFile:p=>files[p]};
    const program=ts.createProgram(Object.keys(files),options,host);
    const issues=ts.getPreEmitDiagnostics(program);
    if(!issues.length){
      requireFact(!program.emit().emitSkipped&&js,'生成绑定失败');
      return {graph:g,source,js,repairs,compiler:ts.version,diagnostics:0};
    }
    if(!attempt&&g.family==='orbit'&&issues.every(d=>d.code===2339&&d.file.text.slice(d.start,d.start+d.length)===g.axis)){
      repairs.push({code:'TS2339',from:g.axis,to:g.keys,reason:'帧局部变量不可写，改用独立按键集合'});
      continue;
    }
    throw Error(ts.flattenDiagnosticMessageText(issues[0].messageText,' '));
  }
  throw Error('超出编译修复次数');
}
root.SkillCompiler={describe,compile:(ts,input)=>emit(ts,describe(ts,input))};
})(globalThis);
