// Exact-lattice iterative deepening with independently learned reverse pattern costs.
// Each projected state tracks four distinct corners, one marked sticker per corner.
(function(root){
  function create(p){
    const ops=p.ops.map(s=>Uint8Array.from(s,c=>c.charCodeAt(0)));
    if(ops.length!==12||ops[0].length!==24)throw Error('corner lattice required');
    const size=24**4,pack=(a,b,c,d)=>((a*24+b)*24+c)*24+d;
    const transitions=ops.map(op=>{
      const t=new Uint32Array(size);
      for(let k=0;k<size;k++)t[k]=pack(op[k/13824|0],op[(k/576|0)%24],op[(k/24|0)%24],op[k%24]);
      return t;
    });
    function pattern(a,b,c,d){
      const dist=new Uint8Array(size).fill(255),queue=new Uint32Array(size);
      const goal=pack(a,b,c,d);dist[goal]=0;queue[0]=goal;
      let tail=1;
      for(let head=0;head<tail;head++){
        const i=queue[head];
        for(let k=0;k<12;k++){
          const j=transitions[k][i];
          if(dist[j]===255){dist[j]=dist[i]+1;queue[tail++]=j}
        }
      }
      if(tail!==136080)throw Error('incomplete projected dynamics');
      return dist;
    }
    const d0=pattern(0,3,6,9),d1=pattern(12,15,18,21),d2=pattern(0,9,15,18),d3=pattern(3,6,12,21);
    return function compile(w){
      const [limit,effort,offset]=w;
      if(![6,9,10,11,12].includes(limit)||![1,2,3].includes(effort)||!Number.isInteger(offset)||offset<0||offset>11)throw Error('bound');
      const cap=effort===3?2500000:100000;
      function solve(m){
        const s=p.read(m);
        const ix=i=>s.charCodeAt(i);
        const a=pack(ix(0),ix(3),ix(6),ix(9)),b=pack(ix(12),ix(15),ix(18),ix(21));
        const c=pack(ix(0),ix(9),ix(15),ix(18)),d=pack(ix(3),ix(6),ix(12),ix(21));
        const path=[];
        let cost=0;
        function visit(x,y,z,t,left,last,prev){
          const min=Math.max(d0[x],d1[y],d2[z],d3[t]);
          if(min>left)return false;
          if(!min)return true;
          if(++cost>cap)return false;
          for(let i=0;i<12;i++){
            const k=(offset+i)%12;
            // Inverses cancel, opposite layers commute, two positive turns equal two negative.
            if((k^1)===last||k===last&&(k%2||last===prev)||(k>>2)===(last>>2)&&k<last)continue;
            const op=transitions[k];path.push(k);
            if(visit(op[x],op[y],op[z],op[t],left-1,k,last))return true;
            path.pop();
            if(cost>cap)return false;
          }
          return false;
        }
        for(let depth=Math.max(d0[a],d1[b],d2[c],d3[d]);depth<=limit+(effort===3?2:0)&&cost<=cap;depth++){
          if(visit(a,b,c,d,depth,-2,-2)){
            if(path.reduce(p.next,s)!==p.goal)throw Error('projection mismatch');
            return {path,cost};
          }
        }
        return {path:null,cost};
      }
      return {solve};
    };
  }
  function batch(epoch,hold){
    return Array.from({length:hold?12:8},(_,i)=>[epoch*4000+(hold?2321:171)+47*i,epoch?18+i%6:[4,6,8,9][i%4]]);
  }
  function learn(api,r,old,signal){
    const p=CubeLab.probe(api,r),compile=create(p),epoch=Math.floor(signal[0]/2);
    const first=!old[0],depth=first?6:old[0]<9?10:12;
    const a=batch(epoch,false),b=batch(epoch,true),guard=[[19,2],[21,3],[23,2],[25,3]];
    for(let i=0;i<epoch;i++)guard.push(...batch(i,false),...batch(i,true));
    const cache=new Map(),models=new Map();
    function run(w,[id,len]){
      const key=[...w,id,len].join();
      if(!models.has(w))models.set(w,w[0]<4?p.compile(w):compile(w));
      if(!cache.has(key))cache.set(key,CubeLab.trial(api,p,models.get(w),id,len));
      return cache.get(key);
    }
    const order=first?[0,4,8]:[signal[1],0,4,8];
    const candidates=Array.from(new Set(order)).map(i=>[depth,depth===12?3:1,i]);
    const choices=Horizon.compare(candidates,run,a),w=choices[0].weights;
    const compare=group=>group.map(i=>({before:run(old,i),after:run(w,i)}));
    const train=compare(a),hold=compare(b),memory=compare(guard);
    const sum=(rs,k)=>rs.reduce((s,row)=>s+row[k].reward,0);
    const wins=hold.filter(x=>x.after.reward>x.before.reward).length;
    const regressions=[...train,...hold,...memory].filter(x=>x.after.reward<x.before.reward).length;
    const score={program:{weights:w},tried:choices.length,train:a.length,hold:b.length,before:sum(train,'before'),after:sum(train,'after'),
      held_before:sum(hold,'before'),held_after:sum(hold,'after'),regressions};
    score.passed=!regressions&&wins>=3&&score.after>score.before&&score.held_after>score.held_before;
    const rows=rs=>rs.map(({before:x,after:y})=>({key:'depth-'+x.seed,actions:[[x.seed%1000,x.length,0],[x.seed%1000,y.length,1],[0,0,0]],reward:[x.reward,y.reward,0]}));
    const operators=p.ops.map(s=>Array.from(s,x=>x.charCodeAt(0)));
    return {data:{features:['front','back','order'],train:rows(train),hold:rows(hold)},calibration:{stage:'expedition',old,epoch,train,hold,guard:memory,operators,inverse:p.inverse,choices,score,wins,patterns:4*136080}};
  }
  root.Expedition={create,learn,batch};
})(globalThis);
