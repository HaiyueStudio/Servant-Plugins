// Shared state histories for motion prediction and bounded receding-horizon policies.
(function(root){
  function track(axis,limit=.15){
    let previous;
    return (p,t,now)=>{
      const dt=previous?t-previous.t:0;
      const speed=dt>0&&dt<limit?[(p.x-previous.x)/dt,(p[axis]-previous.y)/dt]:[0,0];
      previous={x:p.x,y:p[axis],t};
      return {x:p.x+speed[0]*now,[axis]:p[axis]+speed[1]*now,vx:speed[0],vy:speed[1]};
    };
  }
  function compare(candidates,run,seeds){
    if(candidates.length>64||!seeds.length||seeds.length>64)throw Error('research budget');
    return candidates.map(weights=>{
      const rows=seeds.map(i=>run(weights,i));
      return {weights,objective:rows.reduce((s,r)=>s+r.reward,0),cost:rows.reduce((s,r)=>s+(r.cost??0),0)};
    }).sort((a,b)=>b.objective-a.objective||a.cost-b.cost);
  }
  root.Horizon={track,compare};
})(globalThis);
