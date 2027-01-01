// Pure skills shared by the compiler smoke tests, sandbox rehearsals and live control.
(function(root){
'use strict';
function path(start,goal,key,neighbors,unsafe){
  const from=new Map([[key(start),null]]),queue=[start];
  for(let i=0;i<queue.length&&i<4096;i++){
    const here=queue[i];
    if(key(here)===key(goal)){
      const route=[];
      for(let n=here;n;n=from.get(key(n)))route.push(n);
      return route.reverse();
    }
    for(const next of neighbors(here)){
      if(unsafe(next)||from.has(key(next)))continue;
      from.set(key(next),here);queue.push(next);
    }
  }
  return [];
}
function rank(actions,weights){
  let best=-Infinity,index=0;
  actions.forEach((row,i)=>{
    const value=row.reduce((n,x,j)=>n+x*weights[j],0);
    if(value>best){index=i;best=value}
  });
  return index;
}
function orbit(api,g,r){
  const controls={[g.keys]:new Set()};
  const fresh=seed=>{const p=r[g.create](seed);p.phase='playing';return p};
  const step=(p,dt,button)=>r[g.update](p,dt,button*g.sign);
  function button(p,intent){
    controls[g.controller]=p;
    api.steer(controls,intent);
    return api.direction(controls);
  }
  function measure(polarity){
    const p=fresh(41),a=p.angle;
    step(p,.1,button(p,polarity));
    return r.deltaAngle(p.angle,a)*10;
  }
  const first=measure(1);
  const polarity=first<0?-1:1;
  const rate=measure(polarity);
  if(!Number.isFinite(rate)||rate<.1||measure(-polarity)>-.1)throw Error('左右试驾没有相反响应');
  const calibration={first,polarity,rate,repaired:first<0};
  const gap=(a,gate)=>Math.min(...r.gateBands(gate).map(b=>Math.abs(r.deltaAngle(a,gate.angle+b.offset))-b.width));
  function choices(p,key){
    const gate=p.gates.find(x=>!x.passed);
    if(!gate)return null;
    const distance=Math.max(0,gate.z-g.plane),speed=r.speed(p);
    const accel=r.speed({...p,time:p.time+1})-speed;
    const eta=2*distance/(speed+Math.sqrt(speed*speed+2*accel*distance));
    const future={...gate,angle:gate.angle+gate.spin*eta};
    const limit=Math.min(Math.PI,rate*eta),turns=[0];
    for(let i=1;i<=24;i++){
      const a=Math.min(i*Math.PI/24,limit);
      if(a<.01)break;
      turns.push(a,-a);
      if(a>=limit)break;
    }
    const actions=turns.map(a=>{
      const angle=p.angle+a;
      const safe=[0,-.12,.12].every(t=>!r.collidesWithGate(angle+t,future));
      return [safe?20:0,Math.min(9,Math.max(0,Math.floor(gap(angle,future)*9))),Math.round(100*Math.abs(a))];
    });
    return {key,turns,eta,actions,gate};
  }
  // Score independent counterfactuals by running the game's swept collision step.
  // No score / hit / gate flags are written to the live game.
  function label(p,c){
    const q=structuredClone(p);
    let left=Math.max(0,c.eta-.035);
    while(left>1e-6){const t=Math.min(.2,left);step(q,t,0);left-=t}
    const reward=c.turns.map(a=>[0,-.12,.12].every(t=>{
      const sim={...q,gates:q.gates.map(x=>({...x})),angle:q.angle+a+t,impacts:[]};
      step(sim,.07,0);
      return sim.hits===q.hits;
    })?20:0);
    return {key:c.key,actions:c.actions,reward};
  }
  function training(){
    const data={features:['safe_pass','clearance','turn_work'],train:[],hold:[]};
    const unique=new Set();
    for(let i=1;i<=400&&data.hold.length<20;i++){
      const seed=(i*982451653)>>>0;
      const p=fresh(seed);
      // Vary the initial difficulty and initial angle only on a private practice board.
      p.time=(i*11)%51;
      for(let j=0;j<3;j++)step(p,.2,(i%3)-1);
      const index=i%4;
      const chosen=p.gates[index];
      p.gates=p.gates.slice(index);
      chosen.z=g.plane+(.55+(i%19)*.07)*r.speed(p);
      const c=choices(p,'rollout-'+seed);
      const signature=JSON.stringify(c.actions);
      if(unique.has(signature))continue;
      const row=label(p,c);
      if(!row.reward.includes(20)||!row.reward.includes(0))continue;
      unique.add(signature);
      data[data.train.length<48?'train':'hold'].push(row);
    }
    if(data.hold.length!==20)throw Error('独立局面不足');
    return data;
  }
  function drive(p,weights,dt){
    controls[g.controller]=p;
    const c=choices(api.observe(controls),'gate-'+Math.round(p.distance));
    if(!c)return {key:0};
    const ix=rank(c.actions,weights),a=c.turns[ix];
    const intent=Math.abs(a)<Math.max(.025,dt*rate*.55)?0:Math.sign(a);
    return {key:button(p,intent*polarity),c,ix,a};
  }
  function evaluate(weights,seed,seconds=24){
    const p=fresh(seed);
    let turns=0,passed=0;
    for(let frame=0;frame<seconds*30&&p.phase==='playing';frame++){
      const {key,c}=drive(p,weights,1/30);
      if(key)turns++;
      step(p,1/30,key);
      if(c?.gate.passed)passed++;
    }
    return {seed,turns,hits:p.hits,passed,alive:p.phase==='playing'};
  }
  return {calibration,training,drive,label,evaluate};
}
function shooter(api,r,state,frameMs,weapon){
  const {player:p,cooldown,stock,targets,incoming}=api.observe(state);
  const target=r.selectLaserTarget(p.x,p.y,weapon.attractionRadius,targets);
  const fire=r.stepFireCooldown(cooldown,frameMs,!!target,weapon.fireIntervalMs);
  // Check the closest relative approach during a quarter-second lateral dodge.
  const offsets=[0,-60,60];
  const rows=offsets.map(dx=>{
    const x=r.clampToPlayfield(p.x+dx,p.radius,r.LOGICAL_WIDTH);
    const vx=(x-p.x)*4;
    const hit=incoming.some(b=>{
      const rx=b.x-p.x,ry=b.y-p.y,ux=b.vx-vx;
      const t=Math.min(.25,Math.max(0,-(rx*ux+ry*b.vy)/(ux*ux+b.vy*b.vy||1)));
      return r.circlesOverlap({...p,x:p.x+vx*t},{...b,x:b.x+b.vx*t,y:b.y+b.vy*t});
    });
    return [hit?0:1,Math.abs(x-p.x)];
  });
  const pick=rank(rows,[100,-1]);
  const area=r.createBombArea(p.x,p.y);
  const inRange=targets.filter(t=>r.isInsideBombArea(area,t)).length;
  return {target,dx:offsets[pick],...api.command(!rows[pick][0],stock,inRange,fire.shouldFire,!!target)};
}
root.GameSkills={path,rank,orbit,shooter};
})(globalThis);
