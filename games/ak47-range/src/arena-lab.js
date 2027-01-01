// Typed expression synthesis. Only finite time-valued trees can reach the gamepad.
(function(root){
  'use strict';
  const features=['zero','flight','frame','interval','reserve'];
  const ops=['plus','minus','mean','min','max'];
  function tree(code){
    if(!Number.isInteger(code)||code<0||code>=625)throw Error('expression budget');
    if(code<5)return features[code];
    const k=code-5;
    return [ops[k%5],tree(Math.floor(k/25)),features[Math.floor(k/5)%5]];
  }
  function emit(ast){
    if(features.includes(ast))return x=>x[ast];
    if(!Array.isArray(ast)||ast.length!==3||!ops.includes(ast[0]))throw Error('invalid time expression');
    const [op,a,b]=ast,l=emit(a),r=emit(b);
    return x=>{
      const u=l(x),v=r(x);
      return op==='plus'?u+v:op==='minus'?u-v:op==='mean'?(u+v)/2:op==='min'?Math.min(u,v):Math.max(u,v);
    };
  }
  const pack=(pace,n)=>[pace,Math.floor(n/25)-12,n%25-12];
  function decode(w){
    if(w.length!==3||!w.every(n=>Number.isInteger(n)&&Math.abs(n)<=12)||w[0]<0)throw Error('invalid genome');
    if(w[0]<2)return {ast:'zero',time:()=>0,interval:.5,scan:1.12};
    const ast=tree((w[1]+12)*25+w[2]+12);
    return {ast,time:emit(ast),interval:.1+(12-w[0])*.025,scan:2.5};
  }
  function policy(w){
    const program=decode(w);
    let last=-1,track=null,pending=[];
    return (s,dt,side=0)=>{
      if(s.time<last||track&&s.time<track.t){last=-1;track=null;pending=[]}
      const p=s.player;
      let target=null,d=Infinity;
      for(const e of s.enemies){
        if(e.health<=0||!s.canSee(p,e))continue;
        const gap=Math.hypot(e.x-p.x,e.z-p.z);
        if(gap<d){target=e;d=gap}
      }
      let angle=p.heading+dt*program.scan,fire=false;
      if(target){
        const delta=track&&track.id===target.id?s.time-track.t:0;
        const lead=program.time({zero:0,flight:d/32,frame:dt,interval:program.interval,reserve:.05});
        const t=delta>0&&delta<.15?Math.max(0,Math.min(.8,lead))/delta:0;
        const dx=target.x-p.x+(t?(target.x-track.x)*t:0);
        const dz=target.z-p.z+(t?(target.z-track.z)*t:0);
        // Correct the animated input origin's small lateral offset.
        angle=Math.atan2(-dx,-dz)+Math.asin(Math.max(-.4,Math.min(.4,side/Math.max(.5,d))));
        track={x:target.x,z:target.z,id:target.id,t:s.time};
        pending=pending.filter(x=>x.arrival>s.time);
        const inflight=pending.filter(x=>x.id===target.id).length;
        fire=(w[0]===1||inflight<target.health)&&s.time-last>=(w[0]===1&&s.health<=40?.20:program.interval)-1e-6&&s.cooldown<.001&&s.reloadRemaining===0;
        if(fire){
          last=s.time;
          pending.push({id:target.id,arrival:s.time+d/32});
        }
      }else track=null;
      return {angle,fire,visible:!!target};
    };
  }
  const points=s=>s.hits*10+s.kills*40;
  function episode(api,r,w,seed,seconds=18){
    const s=api.create(r,seed),decide=policy(w),dt=1/24;
    for(let i=0;i<seconds*24&&s.alive;i++){
      const {angle,fire}=w[0]?decide(s,dt):{angle:0,fire:false};
      api.trigger(s,fire);
      const body={x:s.player.x,z:s.player.z};
      api.tick(s,dt,{x:body.x-.8*Math.sin(angle),z:body.z-.8*Math.cos(angle),y:1},angle,body);
    }
    const {hits,kills,shots,health}=s;
    return {seed,hits,kills,shots,health,reward:points(s)*4+health-shots};
  }
  const seeds=(n,start,step)=>Array.from({length:n},(_,i)=>start+i*step);
  const sum=rows=>rows.reduce((x,y)=>x+y.reward,0);
  function learn(api,r,old,signal){
    const first=old[0]===0,persona=signal[2]||1,prior=signal[1];
    const epoch=Math.floor(signal[0]/2);
    if(epoch<0||epoch>2)throw Error('lesson limit');
    const batch=k=>[seeds(6,91+k*4000,29),seeds(8,2003+k*4000,101)];
    const [train,hold]=batch(epoch),memory=[0x42a47,805,899,956];
    for(let k=0;k<epoch;k++)memory.push(...batch(k).flat());
    const cache=new Map(),attempts=[];
    function run(w,id){
      const key=w.join(',')+'#'+id;
      if(!cache.has(key))cache.set(key,episode(api,r,w,id,memory.slice(0,4).includes(id)?14:18));
      return cache.get(key);
    }
    const test=(w,ids)=>ids.map(i=>run(w,i));
    const score=(w,ids)=>test(w,ids).reduce((n,x)=>n+x.reward-(persona===2?3:persona===1?1:0)*x.shots+(persona===2?3:0)*x.health,0);
    const rank=(opts,ids)=>{
      const ranked=opts.map(weights=>({weights,objective:score(weights,ids)}));
      attempts.push(...ranked);
      return ranked.sort((x,y)=>y.objective-x.objective);
    };
    // Beam expansion of new operator trees. Candidate generation never reads held seeds.
    function search(start){
      const seen=new Set();
      const generate=(bases,level)=>{
        const pool=[];
        for(const k of bases)for(const pace of (level?[12-epoch]:[7+epoch,12,persona===2?6:persona===3?11:10])){
          const id=k+':'+pace;
          if(!seen.has(id)&&k<625){seen.add(id);pool.push(pack(pace,k))}
        }
        return pool;
      };
      const stage=rank(generate(start,false),train.slice(0,2)).slice(0,2);
      const expand=stage.flatMap(({weights:w})=>{
        const k=(w[1]+12)*25+w[2]+12;
        if(k===0)return [];
        return [2,0,1,3,4].flatMap(op=>[2,3,4].filter(j=>j!==k).map(j=>5+k*25+j*5+op));
      });
      const grown=rank(generate(expand,true),train.slice(0,2)).slice(0,2);
      return rank([...grown,...stage].map(x=>x.weights),train)[0];
    }
    const cold=first?rank([[1,0,0]],train)[0]:search(epoch?[0,2,3+epoch%2]:[0,2]);
    const warm=!first&&prior?search([1,5+25+20+(prior%3)]):null;
    const compare=(w,v,ids)=>ids.map(seed=>({before:run(w,seed),after:run(v,seed)}));
    const safe=rows=>rows.every(({before:x,after:y})=>y.health>0&&y.health>=x.health&&y.reward>=x.reward);
    const duel=warm?compare(cold.weights,warm.weights,[...train,...hold,...memory]):[];
    const losses=duel.filter(x=>!safe([x])).length;
    const accepted=!!warm&&warm.objective>cold.objective&&!losses&&sum(test(warm.weights,hold))>sum(test(cold.weights,hold));
    const reason=!warm?'local':accepted?'adopt':losses?'regression':'no_gain';
    const w=(accepted?warm:cold).weights;
    const group=ids=>compare(old,w,ids);
    const a=group(train),b=group(hold),guard=group(memory);
    const wins=b.filter(x=>x.after.reward>x.before.reward).length;
    const regressions=[...a,...b,...guard].filter(x=>!safe([x])).length;
    const report={program:{weights:w},tried:new Set(attempts.map(x=>x.weights.join())).size,train:a.length,hold:b.length,
      before:sum(test(old,train)),after:sum(test(w,train)),held_before:sum(test(old,hold)),held_after:sum(test(w,hold)),regressions};
    report.passed=regressions===0&&wins>=4&&report.after>report.before&&report.held_after>report.held_before;
    const rows=set=>set.map(({before:x,after:y})=>({key:'sector-'+x.seed,actions:[[x.seed%1000,x.hits,x.shots],[x.seed%1000,y.hits,y.shots],[0,0,0]],reward:[x.reward,y.reward,0]}));
    return {data:{features:['tempo','expression','operand'],train:rows(a),hold:rows(b)},
      calibration:{stage:'arena',epoch,reason,losses,persona,prior,old,score:report,train:a,hold:b,guard,wins,ast:decode(w).ast,cold,warm,accepted,duel}};
  }
  root.ArenaLab={policy,points,learn,decode,episode,tree};
})(globalThis);
