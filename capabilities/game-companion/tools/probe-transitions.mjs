// Only the caller supplies an already reviewed, pure rules module. This file
// never imports or evaluates any source text collected from the workspace.
import {ts} from './analyze-games.mjs';
import {explore} from './explore-world.mjs';
import './world-graph.js';

function combinations(types){
  let values=[[]];
  for(const type of types){
    const options=type==='boolean'?[false,true]:type==='number'?[0,1,-1,.2]:[];
    if(!options.length||values.length*options.length>1024)return [];
    values=values.flatMap(row=>options.map(v=>[...row,v]));
  }
  return values;
}

export function probeRules(text,approved){
  const src=ts.createSourceFile('rules.ts',text,ts.ScriptTarget.Latest,true);
  const {graphs}=explore({files:{'rules.ts':text}});
  const exports=src.statements.filter(n=>ts.isFunctionDeclaration(n)&&n.name&&
    n.modifiers?.some(x=>x.kind===ts.SyntaxKind.ExportKeyword)&&Object.hasOwn(approved,n.name.text));
  const output=[];
  for(const graph of graphs){
    const member=graph.key.split('#').at(-1).split('.');
    if(member.length!==2)continue;
    const [parameter,field]=member;
    const names=new Set(graph.edges.map(e=>e.via));
    const steps=exports.filter(n=>names.has(n.name.text)&&n.parameters[0]?.name.getText()===parameter);
    if(steps.length!==1)continue;
    const fn=steps[0],stateType=fn.parameters[0].type?.getText();
    const factories=exports.filter(n=>stateType&&n.type?.getText()===stateType&&!n.parameters.length);
    if(factories.length!==1)continue;
    const factory=factories[0].name.text,step=fn.name.text;
    const clock=fn.parameters.slice(1).findIndex(p=>/^(time|now|timestamp)$/i.test(p.name.getText())&&p.type?.getText()==='number');
    const inputs=combinations(fn.parameters.slice(1).map(p=>p.type?.getText()));
    if(!inputs.length)continue;
    if(clock>=0){
      const seen=new Set();
      for(let i=inputs.length-1;i>=0;i--){
        const id=JSON.stringify(inputs[i].filter((_,j)=>j!==clock));
        if(seen.has(id))inputs.splice(i,1);else seen.add(id);
      }
    }
    const create=()=>approved[factory](),initial=create();
    if(!initial||!Object.hasOwn(initial,field)||typeof initial[field]!=='string')continue;
    const states=new Set(graph.edges.flatMap(e=>[e.from,e.to]).map(x=>x.slice(1,-1)));
    if(states.size>32||!states.has(initial[field]))continue;
    const observed=new Map(),timestamps=new WeakMap([[initial,-1]]);
    let calls=0;
    const world={
      key:x=>x[field],
      actions:s=>inputs.map(row=>{
        const args=row.slice();
        if(clock>=0)args[clock]=timestamps.get(s)+1;
        return {args};
      }),
      next:(s,op)=>{
        if(++calls>32768)throw Error('probe budget');
        const a=structuredClone(s),b=structuredClone(s);
        const one=approved[step](a,...op.args),two=approved[step](b,...op.args);
        if(JSON.stringify([one,a])!==JSON.stringify([two,b]))throw Error('non-repeatable module');
        if(!states.has(a[field]))throw Error('unmodeled transition');
        if(s[field]!==a[field]){
          const signature=JSON.stringify([s[field],a[field]]);
          if(!observed.has(signature))observed.set(signature,{from:s[field],to:a[field],args:op.args});
        }
        timestamps.set(a,timestamps.get(s)+1);
        return a;
      }
    };
    const reach=WorldGraph.explore(world,initial,8,64),plans=[];
    for(const [goal,node] of reach.seen){
      if(!node.path.length)continue;
      const args=node.path.map(op=>op.args),check=create();
      for(const values of args)approved[step](check,...values);
      if(check[field]!==goal)throw Error('program replay failed');
      plans.push({goal,args});
    }
    output.push({factory,step,field,states:[...reach.seen.keys()],calls,observed:[...observed.values()],plans});
  }
  return output;
}
