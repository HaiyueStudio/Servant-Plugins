(function(root){
'use strict';
const clamp=(v,limit)=>Math.max(-limit,Math.min(limit,v));
const dist=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
const rank=(rows,w)=>GameSkills.rank(rows,w);
// Stable game-independent kinematics. Positions use board-local / logical units.
// Never trust rendering sprites as the physics origin.
function observer(){
  let seq=0,time=0,history=new Map();
  const ids=new WeakMap();let id=1;
  function entity(raw,team,kind,dt,next){
    if(!ids.has(raw))ids.set(raw,id++);
    const key=ids.get(raw),old=history.get(key);
    const speed=axis=>old?old['v'+axis]*.5+.5*(raw[axis]-old[axis])/dt:0;
    const v={id:key,team,kind,x:raw.x,y:raw.y,vx:raw.vx??speed('x'),vy:raw.vy??speed('y'),radius:raw.radius||0};
    if(![v.x,v.y,v.vx,v.vy,v.radius].every(Number.isFinite))throw Error('invalid world body');
    next.set(key,v);return v;
  }
  return (dt,actor,terrain,targets,hazards,abilities,objective,terminal)=>{
    dt=Math.max(.001,Math.min(.1,dt));time+=dt;
    const next=new Map(),frame={schema:'pet.world/v1',seq:++seq,time,dt,terrain,abilities,objective,terminal,
      actor:entity(actor,'self','player',dt,next),
      targets:targets.map(t=>entity(t,'hostile','unit',dt,next)),
      hazards:hazards.map(t=>entity(t,'hostile','hazard',dt,next))};
    history=next;return frame;
  };
}
function predict(e,t){return {x:e.x+t*e.vx,y:e.y+t*e.vy,radius:e.radius}}
function approach(a,b,t){
  const dx=a.x-b.x,dy=a.y-b.y,x=a.vx-b.vx,y=a.vy-b.vy;
  const tau=Math.max(0,Math.min(t,-(x*dx+y*dy)/(x*x+y*y||1)));
  return dist(predict(a,tau),predict(b,tau))-a.radius-b.radius;
}
const gains=[{k:.19,d:.04},{k:.17,d:.225},{k:.15,d:.245}];
function motion(err,v,i,max=.085){
  const {k,d}=gains[i];return clamp(k*err-d*v,max);
}
function rollout(x,v,i,force){
  let tilt=0,overshoot=0,travel=0,peak=0;const start=x;
  for(let t=0;t<140;t++){
    tilt+=clamp(motion(x,v,i)-tilt,.006);
    v+=(force*Math.sin(tilt)-.1*v)*.02;
    x-=v*.02;overshoot=Math.max(overshoot,-x);
    if(t===29)travel=Math.round((start-x)*100);
    peak=Math.max(peak,Math.abs(v));
  }
  return {safe:overshoot<.32&&Math.abs(x)<.19&&Math.abs(v)<.45,travel,peak};
}
function braking(x,v,key){
  const runs=gains.map((_,i)=>rollout(x,v,i,17));
  const actions=runs.map((s,i)=>[s.safe?32:0,i===2?8:i===1?3:0,s.travel]);
  return {key,actions,reward:runs.map((_,i)=>rollout(x,v,i,16.8).safe?32:0)};
}
function aimCase(x,v,t,radius,key){
  const aim=[0,.7,1];
  const actions=aim.map(f=>[Math.abs(v*t*(1-f))<=radius?32:0,Math.round(8*f),Math.round(clamp(x+v*t*f,900))]);
  return {key,actions,reward:aim.map(f=>Math.abs((x+v*t*f)-(x+v*t))<=radius?32:0)};
}
function curriculum(grid){
  const data={features:['safe_pass',grid?'early_brake':'lead','travel'],train:[],hold:[]};
  const seen=new Set();
  for(let i=1;i<=1000&&data.hold.length<20;i++){
    const key='trial-'+i;
    const c=grid?braking(.72+(i*53%145)*.01,(i*29%148)*.01,key):aimCase(20+i*43%430,(i*193%500)-250,.08+(i*31%64)*.01,14+i%18,key);
    const sig=JSON.stringify(c.actions);
    if(seen.has(sig)||!c.reward.includes(32)||c.reward.every(x=>x===32))continue;
    seen.add(sig);data[data.train.length<52?'train':'hold'].push(c);
  }
  if(data.hold.length<20)throw Error('insufficient independent samples');
  return data;
}
function maze(api,h){
  const read=observer(),ball={radius:h.config.BALL_RADIUS},cell=h.config.CELL_SIZE;
  let best=Infinity,stalled=0,ux=0,uy=0,map,route,index=0,profile=1,feedback=null,prev=null,frames=0,brakes=0;
  let late=0,slow=0,brakeSeen=false;
  const key=c=>c.row*map.columns+c.column;
  const position=c=>({x:(c.column-(map.columns-1)/2)*cell,y:(c.row-(map.rows-1)/2)*cell});
  const nearest=()=>({column:Math.round(ball.x/cell+(map.columns-1)/2),row:Math.round(ball.y/cell+(map.rows-1)/2)});
  function frame(dt,weights,active){
    const m=h.ballTransform.localMatrix;
    const [x,,y]=h.tilt.worldToBoard([m[12],m[13],m[14]]);
    const reset=map!==api.read(h.game)||!prev||dist(prev,{x,y})>1;
    map=api.read(h.game);
    const vel=axis=>reset?0:ball['v'+axis]*.75+.25*((axis==='x'?x:y)-prev[axis])/dt;
    Object.assign(ball,{vx:vel('x'),vy:vel('y'),x,y});prev={x,y};
    if(reset||!route||!active){
      route=GameSkills.path(nearest(),map.goal,key,c=>h.rules.openNeighbors(map,c),c=>h.rules.isHole(map,c));
      index=1;feedback=null;best=Infinity;stalled=0;brakeSeen=false;
    }
    const w=read(dt,ball,{kind:'maze',walls:map.walls,holes:map.holes,cell},[],[],{tilt:h.config.MAX_TILT},position(map.goal),h.game._won);
    const a=w.actor;
    if(!route.length)throw Error('no route to goal');
    let dest=position(route[Math.min(index,route.length-1)]);
    if(index<route.length-1&&dist(a,dest)<.43){
      index++;feedback=null;best=Infinity;stalled=0;
      dest=position(route[index]);
    }
    if(!feedback||profile!==rank(feedback.actions,weights)){
      feedback=braking(Math.max(.7,dist(a,dest)),Math.min(1.5,Math.hypot(a.vx,a.vy)),'live-'+w.seq);
      profile=rank(feedback.actions,weights);
      if(!profile)profile=1; // Unstable proportional control must never drive the real ball.
    }
    if(reset){ux=uy=0}
    const err=dist(dest,a);
    if(err<best-.10||reset){best=err;stalled=0}else stalled+=dt;
    const boost=stalled>.86?Math.min(.18,(stalled-.86)*.25):0;
    const axis=(d,v)=>clamp(motion(d,v,profile,.12)+boost*d/Math.max(err,.1),.255);
    const tx=ux+=clamp(axis(dest.x-x,a.vx)-ux,.42*dt);
    const ty=uy+=clamp(axis(dest.y-y,a.vy)-uy,.42*dt);
    if(!active){ux=uy=0}
    if(active){
      if(!brakeSeen&&err<.63&&Math.hypot(a.vx,a.vy)>1.25){late++;brakeSeen=true}
      if(stalled>.9&&!brakeSeen){slow++;brakeSeen=true}
      if(err>1.1&&stalled===0)brakeSeen=false;
      api.apply(h.tilt,w.terminal?0:tx,w.terminal?0:ty);
      if(tx*a.vx+ty*a.vy<-.01)brakes++;
      frames++;
    }
    return {world:w,feedback,profile,experience:{wins:late,losses:slow,sample:feedback},auto:frames,brakes,count:w.terminal?route.length-1:index-1,total:route.length-1,complete:w.terminal,falls:h.game._restartCount,
      pos:[x,y,a.vx,a.vy,ux,uy,h.game._restartCount].map(v=>+v.toFixed(2)),target:[.5+dest.x/(map.columns*cell),.5+dest.y/(map.rows*cell)]};
  }
  return frame;
}
function dangerLines(game,r){
  const lines=[];
  const boss=game.bossLaser;
  if(boss&&game.boss&&!boss.hitPlayer){
    const src=r.dreadnoughtLaserMuzzle(game.boss);
    lines.push({...src,endX:boss.targetX,endY:r.LOGICAL_HEIGHT+20,width:15,phase:boss.phase});
  }
  for(const l of game.hostileLasers||[])if(!l.hitPlayer)
    lines.push({...game.hostileLaserPath(l),width:10,phase:l.phase});
  const m=game.mirrorLaser;
  if(m)lines.push({...m,width:12,phase:m.warningMs>0?'warning':'active'});
  return lines;
}
function beamGap(p,b){
  const dx=b.endX-b.x,dy=b.endY-b.y;
  const u=Math.max(0,Math.min(1,((p.x-b.x)*dx+(p.y-b.y)*dy)/(dx*dx+dy*dy||1)));
  return Math.hypot(p.x-b.x-u*dx,p.y-b.y-u*dy)-b.width-p.radius;
}
// Score both predictors against the same later observation. No inferred hit credit.
function tracking(){
  let pending=null,next=0,wins=0,losses=0,caseRow=null;
  return (w,target,t,active)=>{
    if(!active)pending=null;
    if(pending&&w.time>=pending.due){
      const p=pending,actual=w.targets.find(x=>x.id===p.id);
      pending=null;
      if(actual){
        const gain=Math.abs(actual.x-p.x)-Math.abs(actual.x-p.lead);
        if(Math.abs(gain)>2){
          if(gain>0)wins++;else losses++;
          caseRow=aimCase(p.x,p.v,p.t,p.radius,'flight-'+w.seq);
          caseRow.reward=[0,.7,1].map(f=>Math.abs(actual.x-p.x-f*(p.lead-p.x))<=p.radius?32:0);
        }
      }
    }
    if(active&&!pending&&target&&w.time>=next&&Math.abs(target.vx)>8){
      const v=clamp(target.vx,350);
      pending={id:target.id,x:target.x,lead:target.x+clamp(v*t,120),due:w.time+t,v,t,radius:Math.max(12,target.radius)};
      next=w.time+.18;
    }
    return {wins,losses,sample:caseRow};
  };
}
function strike(api,h){
  const read=observer(),game=h.game,r=h.rules,virtual=[];
  let auto=0,evades=0,feedback=null,profile=0,lead=0,beams=0,laserHits=0,bombs=0;
  let previous,retreat=0;
  const track=tracking(),seen=new WeakSet(),kills=game.bossesDefeated||0;
  const hits={laser:0,near:0,other:0};
  window.worldRelease=()=>{for(const key of virtual)api.apply(game,key,false);virtual.length=0};
  function press(key){if(!game.keys.has(key)){api.apply(game,key,true);virtual.push(key)}}
  return (dt,weights,active)=>{
    const state=api.read(game);
    const w=read(dt,state.actor,{kind:'arena',width:r.LOGICAL_WIDTH,height:r.LOGICAL_HEIGHT},
      state.targets.filter(e=>e.hitPoints>0&&e.y>-e.radius),state.hazards,{bombs:state.stock,cooldown:state.cooldown},
      {score:game.score,lives:state.actor.lives,health:state.actor.health},game.phase==='game-over');
    const a=w.actor,targets=w.targets.filter(t=>t.y<a.y).sort((u,v)=>
      (a.y-u.y)+Math.abs(a.x-u.x)*1.4-((a.y-v.y)+Math.abs(a.x-v.x)*1.4));
    const target=targets[0];
    const boss=game.boss?.hitPoints>0?game.boss:null;
    const lines=dangerLines(game,r);
    const supplies=[...(game.powerups||[]),...(game.bombPowerups||[])].filter(i=>i.y>230&&dist(a,i)<330).sort((p,q)=>dist(a,p)-dist(a,q));
    w.terrain.lines=lines;
    w.objective.boss=boss?.hitPoints??0;
    if(previous&&active&&(previous.hp>state.actor.health+1||previous.lives>state.actor.lives)){
      hits[previous.cause]++;
      retreat=w.time+.55;
    }
    if(active&&game.bossLaser&&!seen.has(game.bossLaser)){beams++;seen.add(game.bossLaser)}
    if(game.bossLaser?.hitPlayer&&previous?.beamHit!==true)laserHits++;
    previous=active?{hp:state.actor.health,lives:state.actor.lives,beamHit:game.bossLaser?.hitPlayer,
      cause:lines.some(l=>l.phase==='active'&&beamGap(a,l)<8)?'laser':w.hazards.some(b=>dist(a,b)<a.radius+b.radius+24)?'near':'other'}:null;
    const t=target?Math.max(.04,(a.y-target.y-24)/(690+clamp(target.vy,280))):0;
    const experience=track(w,target,t,active&&!boss);
    let goalX=a.x,goalY=boss?535:720;
    if(target){

      feedback=aimCase(target.x,clamp(target.vx,350),t,Math.max(12,target.radius),'live-'+w.seq);
      profile=rank(feedback.actions,weights);
      const shift=clamp(target.vx*t*(boss ? .76 : [0,.7,1][profile]),120);
      goalX=target.x+shift;
      if(active)lead+=Math.abs(shift);
    }
    if(supplies.length&&!lines.length&&w.time>retreat){
      goalX=supplies[0].x;goalY=supplies[0].y;
    }
    if(w.time<retreat)goalY=810;
    const choices=[];
    for(const dx of [0,-1,1])for(const dy of [0,-1,1]){
      const speed=dx&&dy?233:330;
      const trial={...a,vx:dx*speed,vy:dy*speed};
      const next=predict(trial,.095);
      if(next.x<10||next.x>470||next.y<120||next.y>890)continue;
      const gap=Math.min(180,...w.hazards.concat(w.targets).map(b=>approach(trial,b,.38)));
      const laser=Math.min(120,...lines.map(l=>beamGap(next,l)));
      const cost=Math.abs(next.x-goalX)+(supplies.length?1:.42)*Math.abs(next.y-goalY)+Math.max(0,28-gap)*24+Math.max(0,30-laser)*56;
      choices.push({dx,dy,gap,cost});
    }
    const move=choices.sort((x,y)=>x.cost-y.cost)[0]||{dx:0,dy:0,gap:0};
    if(active&&!w.terminal&&game.phase==='playing'){
      if(move.dx)press(move.dx<0?'a':'d');
      if(move.dy)press(move.dy<0?'w':'s');
      if(target)press('j');
      if(move.gap<25)evades++;
      const danger=move.gap<0&&w.hazards.length||lines.some(l=>l.phase==='active'&&beamGap(a,l)<8);
      const finisher=boss?.entered&&boss.hitPoints<=126&&r.isInsideBombArea(r.createBombArea(a.x,a.y),boss);
      if((danger||finisher)&&w.abilities.bombs>0&&!game.bombBlast&&!(state.actor.invulnerableMs>0)){api.blast(game);bombs++}
      auto++;
    }
    const cleared=(game.bossesDefeated||0)-kills;
    return {world:w,auto,evades,beams,laserHits,bombs,cleared,boss:w.objective.boss,
      experience:{...experience,hits,cleared,beams,laserHits,bombs},lead:Math.round(lead),profile,feedback,complete:w.terminal,count:game.score,total:w.objective.lives,
      health:Math.round(w.objective.health),shots:game.playerBullets.length,elapsed:Math.round(game.elapsedMs/100)/10,
      target:[Math.min(.98,Math.max(.02,goalX/480)),Math.max(.02,(target?.y??a.y)/960)]};
  };
}
root.WorldSkills={observer,predict,beamGap,approach,braking,aimCase,maze,strike,curriculum};
})(globalThis);
