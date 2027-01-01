// Independent actor. Never writes the player's pad, enemy health, or the shot outcome.
(function(root){
  const {dist,steering,route}=WorldGraph;
  function attach(s,w){
    let program,follow=true,m,path,target,predict,repath,nextShot,anchor;
    function reset(){
      program=ArenaLab.decode(w);
      follow=true;target=null;path=[];repath=0;nextShot=0;
      m=s.petMate={id:-1,x:0,z:3,heading:Math.PI,health:100,ammo:12,shots:0,hits:0,kills:0,
        flash:0,moving:false,animationTime:0,deathAge:null,travel:0,rendered:0,orders:0};
    }
    reset();
    s.petReset=reset;
    s.petOrder=()=>{
      if(!m.health)return;
      anchor={x:m.x,z:m.z};follow=!follow;repath=0;m.orders++;
    };
    s.petPolicy=weights=>{w=weights;program=ArenaLab.decode(w)};
    s.petBrain=(world,dt)=>{
      if(!m.health){m.deathAge+=dt;return}
      const p=world.player,t=world.time;
      if(t>=repath){
        // Patrol alternating flanks. If a rally point is obstructed, project the offset.
        const trained=w[0]>1;
        const flank=(Math.floor(t/6)%2?1:-1)*(trained?2.3:2.6);
        const goal=follow?world.move(p,{x:p.x+flank,z:p.z-(trained?1:1.6)}):anchor;
        path=route(world,{x:m.x,z:m.z},{x:goal.x,z:goal.z});
        repath=t+.6;
      }
      const u=steering(m,path),step=dt*(dist(p,m)>5?5:3);
      const q=world.move({x:m.x,z:m.z},{x:m.x+u.x*step,z:m.z+u.y*step});
      const moved=dist(m,q);
      m.x=q.x;m.z=q.z;m.travel+=moved;m.moving=moved>1e-6;
      m.animationTime+=dt*(m.moving?.7:1);m.flash=Math.max(0,m.flash-dt);
      let threat=null,best=Infinity;
      for(const e of world.enemies){
        if(e.health<=0||!world.canSee(m,e))continue;
        const rank=dist(p,e)+.5*dist(m,e)+(world.canSee(p,e)?4:0);
        if(rank<best){threat=e;best=rank}
      }
      if(!threat){target=null;m.heading+=dt*(w[0]>1?4.2:2.4);return}
      if(target!==threat){target=threat;predict=Horizon.track('z')}
      const lead=program.time({zero:0,flight:dist(m,target)/32,frame:dt,interval:program.interval,reserve:.05});
      const aim=predict(target,t,Math.max(0,Math.min(.7,lead)));
      m.heading=Math.atan2(m.x-aim.x,m.z-aim.z);
      if(t<nextShot)return;
      const muzzle={x:m.x-.45*Math.sin(m.heading),z:m.z-.45*Math.cos(m.heading),y:1.1};
      if(world.coverFraction(m,muzzle)<=1)return;
      world.emit(muzzle,m.heading,'player');
      world.bullets.at(-1).pet=true;
      m.flash=.07;m.shots++;m.ammo--;
      nextShot=t+program.interval;
      if(m.ammo===0){m.ammo=12;nextShot=t+2.2}
    };
  }
  // The human holds position with the trigger released. Only the teammate earns these hits.
  function trial(api,r,w,seed){
    const s=api.create(r,seed);
    if(w[0])attach(s,w);
    for(let i=0;i<18*24&&s.alive;i++)api.tick(s,1/24,{...s.player,y:1},0,s.player);
    const {hits,kills,shots,health:ally}=s.petMate||{hits:0,kills:0,shots:0,health:100};
    const health=s.health;
    return {seed,hits,kills,shots,health,ally,reward:40*hits+160*kills+health*2+ally-shots};
  }
  function evaluate(api,r,c){
    const seeds=[...c.hold,...c.guard].map(x=>x.before.seed);
    for(const id of [2205,87400,922921,2033852])if(!seeds.includes(id))seeds.push(id);
    return seeds.map(seed=>({before:trial(api,r,c.old,seed),after:trial(api,r,c.score.program.weights,seed)}));
  }
  root.Squad={attach,trial,evaluate};
})(globalThis);
