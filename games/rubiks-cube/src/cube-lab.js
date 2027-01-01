// Infer executable permutations from single-step observations, then synthesize
// inverse macro programs by expanding the goal frontier. No move log is read.
(function(root){
  function probe(api,r,kind='2'){
    const fresh=()=>api.create(r,kind),model=fresh(),f=api.fields,n=model[f.order];
    if(![2,3,4].includes(n))throw Error('order');
    function slots(m){
      const keys=[];
      for(const p of api.parts(m))for(let a=0;a<3;a++){
        const sign=p[f.home][a]===0?-1:p[f.home][a]===n-1?1:0;
        if(sign)keys.push(p[f.position].join()+':'+p[f.basis][a].map(x=>x*sign).join());
      }
      return keys;
    }
    const index=new Map(slots(model).map((s,i)=>[s,i]));
    if(index.size!==6*n*n)throw Error('bad lattice');
    function read(m){
      const a=slots(m).map(s=>index.get(s));
      if(a.length!==index.size||a.includes(undefined)||new Set(a).size!==a.length)throw Error('non-bijective');
      return String.fromCharCode(...a);
    }
    const goal=read(model),moves=[],ops=[],inverse=[];
    const next=(s,i)=>{
      let out='';const op=ops[i];
      for(let j=0;j<s.length;j++)out+=op[s.charCodeAt(j)];
      return out;
    };
    for(let axis=0;axis<3;axis++)for(let layer=0;layer<n;layer++)for(const direction of [-1,1]){
      const u={[f.axis]:axis,[f.layer]:layer,[f.direction]:direction},m=fresh();
      api.apply(m,u);moves.push(u);ops.push(read(m));
    }
    if(new Set([goal,...ops]).size!==ops.length+1)throw Error('ambiguous effect');
    const ids=moves.map((_,i)=>i);
    for(const op of ops){
      const inv=ids.filter(i=>next(op,i)===goal);
      if(inv.length!==1)throw Error('missing inverse');
      inverse.push(inv[0]);
    }
    // Validate compositions on states other than the original probe.
    for(const i of ids)for(const j of ids){
      const m=fresh();api.apply(m,moves[i]);api.apply(m,moves[j]);
      if(read(m)!==next(ops[i],j))throw Error('nonstationary effect');
    }
    function compile(w){
      const [front,back,offset]=w;
      if(![front,back].every(k=>Number.isInteger(k)&&k>=0&&k<=3)||!Number.isInteger(offset)||offset<0||offset>12)throw Error('program bounds');
      const order=ids.slice(offset).concat(ids.slice(0,offset));
      const world={key:s=>s,actions:()=>order,next};
      const library=new Map();
      for(const [key,node] of WorldGraph.explore(world,goal,back,6000).seen){
        const code=node.path.slice().reverse().map(i=>inverse[i]);
        if(code.reduce(next,key)!==goal)throw Error('bad operator');
        library.set(key,code);
      }
      function solve(m){
        if(api.solved(m))return {path:[],cost:0};
        const {found,expanded}=WorldGraph.explore(world,read(m),front,6000,s=>library.has(s));
        return {path:found?found.path.concat(library.get(found.state)):null,cost:expanded};
      }
      return {library,solve};
    }
    return {fresh,goal,moves,ops,read,next,compile,inverse};
  }
  function challenge(n,seed,length){
    const out=[];let last=-1;
    for(let i=0;i<length;i++){
      seed=(Math.imul(seed,1664525)+1013904223)>>>0;
      const axis=last<0?seed%3:(last+1+((seed>>>14)%2))%3;
      out.push(axis*2*n+((seed>>>18)%(2*n)));last=axis;
    }
    return out;
  }
  function trial(api,p,c,seed,length){
    const m=p.fresh();
    for(const i of challenge(m[api.fields.order],seed,length))api.apply(m,p.moves[i]);
    const {path,cost}=c.solve(m);
    for(const i of path??[])api.apply(m,p.moves[i]);
    if(path&&!api.solved(m))throw Error('prediction failed');
    return {seed,length,path,cost,reward:path?100-path.length:0};
  }
  function batch(epoch){
    const group=(base,n)=>Array.from({length:n},(_,i)=>[base+epoch*4000+i*43,epoch?6:i%4+2]);
    return [group(71,8),group(2121,12)];
  }
  function learn(api,r,old,signal){
    const p=probe(api,r),first=!old[0],epoch=Math.floor(signal[0]/2),persona=signal[2]||1;
    const [train,hold]=batch(epoch),guard=[[19,2],[21,3],[23,2],[25,3]];
    for(let j=0;j<epoch;j++)guard.push(...batch(j).flat());
    const depth=first?3:epoch?6:5;
    const choices=[];
    for(let back=1;back<=3;back++)if(depth-back>=1&&depth-back<=3){
      for(const offset of [0,4,8]){
        const weights=[depth-back,back,offset],model=p.compile(weights);
        const rows=train.map(a=>trial(api,p,model,...a));
        const cost=rows.reduce((sum,row)=>sum+row.cost,0)+model.library.size*(persona===2?2:persona===3?.1:.5);
        choices.push({weights,cost,objective:rows.reduce((n,x)=>n+x.reward,0)});
      }
    }
    choices.sort((a,b)=>b.objective-a.objective||a.cost-b.cost);
    const w=choices[0].weights,base=p.compile(old),selected=p.compile(w);
    const compare=group=>group.map(a=>({before:trial(api,p,base,...a),after:trial(api,p,selected,...a)}));
    const a=compare(train),b=compare(hold),g=compare(guard);
    const total=(xs,k)=>xs.reduce((n,row)=>n+row[k].reward,0);
    const wins=b.filter(x=>x.after.reward>x.before.reward).length;
    const regressions=[...a,...b,...g].filter(x=>x.after.reward<x.before.reward).length;
    const score={program:{weights:w},tried:choices.length,train:a.length,hold:b.length,before:total(a,'before'),after:total(a,'after'),
      held_before:total(b,'before'),held_after:total(b,'after'),regressions};
    score.passed=!regressions&&wins>=4&&score.after>score.before&&score.held_after>score.held_before;
    const rows=set=>set.map(({before:x,after:y})=>({key:'orbit-'+x.seed,actions:[[x.seed%1000,x.length,0],[x.seed%1000,y.length,1],[0,0,0]],reward:[x.reward,y.reward,0]}));
    const operators=p.ops.map(s=>Array.from(s,x=>x.charCodeAt(0)));
    return {data:{features:['front','back','order'],train:rows(a),hold:rows(b)},calibration:{stage:'cube',old,epoch,persona,choices,
      operators,inverse:p.inverse,macros:selected.library.size-1,score,wins,train:a,hold:b,guard:g}};
  }
  root.CubeLab={probe,challenge,trial,learn};
})(globalThis);
