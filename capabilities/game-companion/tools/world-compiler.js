// Layer a typed world adapter on the reviewed H8 graph. No project code runs here.
(function(root){
'use strict';
const previous=root.SkillCompiler;
const assert=(x,m)=>{if(!x)throw Error(m)};
const unique=(a,m)=>{assert(a.length===1,m+' 需要唯一来源');return a[0]};
function compile(ts,input,proposal={}){
  const g=previous.describe(ts,input);
  if(!['grid','shooter'].includes(g.family))return previous.compile(ts,input);
  const maze=g.family==='grid';
  const units=Object.entries(input.files).map(([f,s])=>ts.createSourceFile(f,s,ts.ScriptTarget.Latest,true));
  const classes=units.flatMap(u=>u.statements.filter(ts.isClassDeclaration));
  const owner=unique(classes.filter(n=>maze?n.members.some(m=>ts.isGetAccessor(m)&&m.type?.getText()===g.controller):n.name?.text===g.controller),'游戏控制器');
  const tilt=maze?unique(classes.filter(n=>n.members.some(m=>m.name?.getText()===g.moves.ArrowUp.axis)),'倾斜输入'):null;
  const lookup=(c,k)=>unique(c.members.filter(m=>m.name?.getText()===k),'缺失或冲突 '+k);
  const slots=maze?{
    pitch:[tilt,g.moves.ArrowDown.axis,'number'],roll:[tilt,g.moves.ArrowRight.axis,'number'],
    map:[owner,unique(owner.members.filter(m=>ts.isGetAccessor(m)&&m.type?.getText()===g.controller),'地图').name.getText(),'unknown']
  }:{
    pilot:[owner,g.actor,'Pilot'],foes:[owner,g.enemy,'Body[]'],shots:[owner,g.bullets,'Shot[]'],
    stock:[owner,g.stock,'number'],blast:[owner,g.skill,'()=>void'],
    controls:[owner,unique(owner.members.filter(m=>m.initializer?.getText().startsWith('new Set<string>')&&owner.getText().includes('this.'+m.name.getText()+'.has(')),'按键集合').name.getText(),'Keys']
  };
  const mapping={},decl=[],evidence={};
  for(const [role,[cls,name,type]] of Object.entries(slots)){
    assert(/^[A-Za-z_$][\w$]*$/.test(name)&&!['prototype','constructor','__proto__'].includes(name),'非法成员');
    const m=lookup(cls,name),u=m.getSourceFile();
    if(role==='blast')assert(ts.isMethodDeclaration(m)&&!m.parameters.length,'技能签名');
    if(role==='pitch'||role==='roll')assert(m.initializer?.getText()==='0','无效输入轴');
    evidence[role]={name,file:u.fileName,line:u.getLineAndCharacterOfPosition(m.getStart()).line+1};
    mapping[role]=proposal[role]??role;
    assert(mapping[role]===role||mapping[role]===name,'非证据成员');
    if(role!=='map')decl.push(name+':'+type);
  }
  const header='interface Input{'+decl.join(';')+'}\n';
  const globals='interface Array<T>{length:number;[i:number]:T} interface Boolean{} interface Function{} interface CallableFunction{} interface NewableFunction{} interface IArguments{} interface Number{} interface Object{} interface RegExp{} interface String{} declare function installWorld(x:unknown):void;';
  const repairs=[];
  for(let round=0;round<3;round++){
    const m=mapping;
    const source=header+(maze?
      'function read(c:{'+slots.map[1]+':unknown}){return c.'+m.map+'}\n'+
      'function apply(c:Input,x:number,y:number){c.'+m.pitch+'=y*'+g.moves.ArrowDown.sign+';c.'+m.roll+'=x*'+g.moves.ArrowRight.sign+'}\n':
      'interface Body{x:number;y:number;radius:number} interface Pilot extends Body{'+g.fire+':number} interface Shot extends Body{vx:number;vy:number} interface Keys{add(k:string):unknown;delete(k:string):boolean}\n'+
      'function read(c:Input){return {actor:c.'+m.pilot+',targets:c.'+m.foes+',hazards:c.'+m.shots+',stock:c.'+m.stock+',cooldown:c.'+m.pilot+'.'+g.fire+'}}\n'+
      'function apply(c:Input,k:string,held:boolean){if(held)c.'+m.controls+'.add(k);else c.'+m.controls+'.delete(k)}\n'+
      'function blast(c:Input){c.'+m.blast+'()}\n')+'installWorld({read,apply'+(maze?'':',blast')+'});';
    const sources={'adapter.ts':source,'env.d.ts':globals};
    let js='';
    const host={getSourceFile:(f,v)=>Object.hasOwn(sources,f)?ts.createSourceFile(f,sources[f],v):undefined,getDefaultLibFileName:()=>'',writeFile:(name,text)=>{if(name==='adapter.js')js=text},getCurrentDirectory:()=>'',getDirectories:()=>[],getCanonicalFileName:s=>s,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:p=>Object.hasOwn(sources,p),readFile:p=>sources[p]};
    const program=ts.createProgram(Object.keys(sources),{strict:true,noLib:true,noEmitOnError:true,types:[],module:ts.ModuleKind.None,target:ts.ScriptTarget.ES2020},host);
    const issues=ts.getPreEmitDiagnostics(program);
    if(!issues.length){
      assert(!program.emit().emitSkipped&&js,'绑定未生成');
      return {source,js,compiler:ts.version,diagnostics:0,repairs,graph:{...g,controller:owner.name.text,world:1,evidence}};
    }
    const missing=new Set();
    for(const i of issues){
      const role=i.file?.text.slice(i.start,i.start+i.length);
      assert([2339,2551].includes(i.code)&&Object.hasOwn(slots,role),'未解决的诊断 TS'+i.code+' '+ts.flattenDiagnosticMessageText(i.messageText,' '));
      missing.add(role);
    }
    for(const role of missing){
      const name=evidence[role].name;
      assert(mapping[role]!==name,'修复没有进展');
      repairs.push({role,name,round:round+1,reason:'missing-member'});
      mapping[role]=name;
    }
  }
  throw Error('超过修复预算');
}
root.WorldCompiler={compile};
root.SkillCompiler={...previous,compile};
})(globalThis);
