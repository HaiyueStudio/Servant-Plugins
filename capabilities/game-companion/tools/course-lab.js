// A program is encoded as [steering + brake mode, pace, preview].
// Mode 4 remains the original H11 controller. 5..12 select compiled brake envelopes.
(function(root){
  const programs=[.48,.60,.7,.8].flatMap(rate=>[550,850].map(decel=>({rate,decel})));
  const cache=new WeakMap();
  function plan(r,t,mode){
    if(!cache.has(t))cache.set(t,new Map());
    const table=cache.get(t);
    if(table.has(mode))return table.get(mode);
    const {rate,decel}=programs[mode-5];
    const n=Math.ceil(t.length/40),step=t.length/n;
    const limits=Array.from({length:n},(_,i)=>{
      const turn=r.frameTurn(r.sampleTrack(t,i*step),r.sampleTrack(t,(i+1)*step));
      return Math.min(1500,rate/Math.max(.00001,Math.abs(turn)/step));
    });
    // Bound entry speed before each bend, including the end/start seam.
    for(let i=2*n-1;i>=0;i--){
      limits[i%n]=Math.min(limits[i%n],Math.sqrt(limits[(i+1)%n]**2+2*decel*step));
    }
    const limit=d=>limits[Math.floor(d/step)%n];
    table.set(mode,limit);
    return limit;
  }
  function driver(api,r,t,s,w){
    if(w[0]<=4)return RaceLab.driver(api,r,t,s,w);
    const control=RaceLab.driver(api,r,t,s,[4,w[1],w[2]]);
    if(s.speed>plan(r,t,w[0])(s.distance)){
      control.throttle=0;control.brake=1;
    }
    return control;
  }
  function run(api,r,g,t,w,pose){
    let state={...r[g.init](),lateral:pose},brakes=0,first=null,peak=0;
    while(!state.finished&&!state.destroyed&&state.elapsed<240){
      const u=driver(api,r,t,state,w);
      brakes+=u.brake;
      peak=Math.max(peak,Math.abs(state.lateral));
      const out=r[g.step](t,state,u,1/120);
      if(out.events.includes('wall')&&!first)first={at:Math.round(state.distance),speed:Math.round(state.speed)};
      state=out.state;
    }
    const time=Math.round(state.elapsed*100),hits=state.wallHits,hp=Math.floor(state.health);
    return {pose,time,hits,hp,brakes,first,peak:Math.round(peak),finished:state.finished,
      reward:(state.finished?100000:0)+100*hp-1200*hits-time};
  }
  function learn(api,r,g,old,signal){
    if(old[0]<=4&&old[1]<7)return RaceLab.lab(api,r,g,old,signal);
    const t=r.circuitTrack(r.circuitById('reactor-run'));
    const persona=signal[2]||1;
    const before=run(api,r,g,t,old,0);
    const proposals=programs.map(({rate,decel},i)=>{
      const weights=[5+i,old[1],old[2]];
      const trial=run(api,r,g,t,weights,0);
      // Reserve steering authority for cautious pilots. Fast pilots optimize lap time.
      const cost=trial.time+(persona===2?6500:persona===3?0:2900)*rate+
        (persona===2?3:persona===3?0:1)*(decel-550);
      return {weights,trial,rate,decel,cost};
    });
    const safe=x=>x.finished&&!x.hits&&x.hp===100&&x.brakes>0;
    const best=proposals.filter(x=>safe(x.trial)).sort((a,b)=>a.cost-b.cost)[0];
    if(!best)throw Error('No safe repair');
    const weights=best.weights;
    const pairs=poses=>poses.map(i=>({before:run(api,r,g,t,old,i),after:run(api,r,g,t,weights,i)}));
    const train=pairs([0,-8,8,16]),hold=pairs([-25,25,-10,10,-18,18,-30,30]);
    const sum=(pairs,k)=>pairs.reduce((s,p)=>s+p[k].reward,0);
    const regressions=[...train,...hold].filter(p=>!safe(p.after)||p.after.reward<=p.before.reward).length;
    const wins=hold.filter(p=>safe(p.after)&&p.after.reward>p.before.reward).length;
    const score={tried:proposals.length,program:{weights},train:train.length,hold:hold.length,
      before:sum(train,'before'),after:sum(train,'after'),held_before:sum(hold,'before'),held_after:sum(hold,'after'),
      passed:!regressions&&wins===hold.length,regressions};
    const rows=set=>set.map(({before:b,after:a})=>({key:'bend-'+b.pose,
      actions:[[b.pose,b.hits,b.hp],[b.pose,a.hits,a.hp],[b.pose,0,0]],reward:[b.hp,a.hp,0]}));
    const cause=before.first?'连续弯首撞于 '+before.first.at:'已掌握弯道，复测';
    return {data:{features:['center','pace','preview'],train:rows(train),hold:rows(hold)},
      calibration:{stage:'reactor',cause,causeDetail:score.passed?'提前制动通过':'无安全收益，保留原版',
        old,score,train,hold,wins,proposals,persona,rate:best.rate,decel:best.decel}};
  }
  root.CourseLab={learn,driver,run};
})(globalThis);
