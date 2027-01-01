// Finite transition model. Domain actions remain data. No generated JS is executed here.
(function(root){
  function explore(world,start,depth,limit,goal=()=>false){
    if(!Number.isInteger(depth)||depth<0||depth>96||!(limit>0&&limit<=10000))throw Error('graph budget');
    const queue=[{state:start,path:[]}],seen=new Map([[world.key(start),queue[0]]]);
    for(let head=0;head<queue.length;head++){
      const node=queue[head];
      if(goal(node.state))return {seen,found:node,expanded:head};
      if(node.path.length===depth||queue.length>=limit)continue;
      for(const op of world.actions(node.state)){
        const state=world.next(node.state,op);
        if(state==null)continue;
        const k=world.key(state);
        if(seen.has(k))continue;
        const child={state,path:node.path.concat(op)};
        seen.set(k,child);queue.push(child);
        if(queue.length>=limit)break;
      }
    }
    return {seen,expanded:queue.length};
  }
  const dist=(a,b)=>Math.hypot(a.x-b.x,a.z-b.z);
  function route(s,origin,target){
    const open=(p,q)=>dist(s.move(p,q),q)<1e-5;
    if(open(origin,target))return [target];
    const grid={key:p=>p.x+','+p.z,actions:()=>[[-1,0],[1,0],[0,-1],[0,1]].map(([dx,dz])=>({dx,dz})),
      next:(p,{dx,dz})=>{
        const q={x:p.x+dx,z:p.z+dz};
        return open(p,q)?q:null;
      }};
    const r=explore(grid,origin,80,1600,p=>dist(p,target)<=1.5&&open(p,target));
    if(!r.found)return [];
    const path=[origin];
    for(const op of r.found.path)path.push(grid.next(path.at(-1),op));
    path.push(target);
    const result=[];
    for(let i=0;i<path.length-1;){
      let j=path.length-1;
      while(j>i+1&&!open(path[i],path[j]))j--;
      result.push(path[j]);i=j;
    }
    return result;
  }
  function steering(p,waypoints){
    while(waypoints.length&&dist(p,waypoints[0])<.13)waypoints.shift();
    if(!waypoints.length)return {x:0,y:0};
    const q=waypoints[0],d=Math.max(.4,dist(p,q));
    return {x:(q.x-p.x)/d,y:(q.z-p.z)/d};
  }
  root.WorldGraph={explore,route,steering,dist};
})(globalThis);
