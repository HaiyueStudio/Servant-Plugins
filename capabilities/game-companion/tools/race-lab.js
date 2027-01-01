// Identical driver for the deterministic rules and rendered fixed-step gameplay.
(function(root){
  function driver(api,rules,track,state,w){
    if(!w[0])return {steer:0,throttle:state.speed<.72*rules.CRUISE_MAX_SPEED?1:0,brake:0};
    const horizon=.12+.025*w[2];
    const turn=rules.frameTurn(rules.sampleTrack(track,state.distance),
      rules.sampleTrack(track,state.distance+state.speed*horizon));
    return api.drive(state,turn,w);
  }
  function episode(api,r,g,t,w,i,seconds){
    const start=r[g.init]();
    // Disjoint start poses on the original road, no procedural replacement physics.
    const offset=i?((i*0.61803398875)%1)*t.length:0;
    let s={...start,distance:offset,lateral:i?((i*23)%49-24):0,speed:i?450+i%6*50:0};
    let boosts=0,drift=0;
    for(let n=0;n<seconds*120&&!s.destroyed;n++){
      const a=driver(api,r,t,s,w);
      const out=r[g.step](t,s,a,1/120);
      s=out.state;
      if(out.events.includes('boost'))boosts++;
      drift+=Math.abs(s.lateral);
    }
    const meters=Math.round((s.lap-1)*t.length+s.distance-offset);
    const loss=Math.ceil(100-s.health),hits=s.wallHits;
    return {pose:i,meters,hits,loss,boosts,drift:Math.round(drift/(seconds*120)),
      reward:meters-hits*1200-loss*100-(s.destroyed?10000:0)};
  }
  const total=(rows,k='reward')=>rows.reduce((a,x)=>a+x[k],0);
  function safe(a,b){
    return b.hits<=a.hits&&b.loss<=a.loss&&b.reward>=a.reward&&b.meters>=a.meters;
  }
  function assess(train,hold){
    const rows=[...train,...hold];
    const regressions=rows.filter(x=>!safe(x.before,x.after)).length;
    const wins=hold.filter(x=>x.after.meters>x.before.meters).length;
    const sum=(batch,k)=>total(batch.map(x=>x[k]));
    const before=sum(train,'before'),after=sum(train,'after'),held_before=sum(hold,'before'),held_after=sum(hold,'after');
    return {train:train.length,hold:hold.length,before,after,held_before,held_after,regressions,wins,
      passed:!regressions&&after>before&&held_after>held_before&&wins>=Math.ceil(.75*hold.length)};
  }
  function lab(api,r,g,base,signal){
    const track=r.circuitTrack(r.circuitById(null));
    const upgrade=base[0]>0;
    const cause=!upgrade?'未标定转向':signal[0]?'擦碰护栏':signal[1]?'弯道偏离':'直道速度受限';
    const candidates=[];
    if(!upgrade){
      for(let type=1;type<=g.programs.length;type++)candidates.push([type,0,0]);
    }else{
      const speeds=signal[0]?[base[1]-2,base[1],base[1]+1]:[base[1]+1,base[1]+3,7];
      for(const pace of new Set(speeds))for(const ahead of (signal[1]||signal[0]?[0,4,7]:[0,3])){
        if(pace>=0&&pace<=7&&(pace!==base[1]||ahead!==base[2]))candidates.push([base[0],pace,ahead]);
      }
    }
    // A control probe when the incumbent has reached the exploration boundary.
    if(!candidates.length)candidates.push([...base]);
    const cache=new Map();
    function run(w,i){
      const k=w.join('/')+'@'+i;
      if(!cache.has(k))cache.set(k,episode(api,r,g,track,w,i,10));
      return cache.get(k);
    }
    const stats=candidates.map(weights=>({weights,n:0,q:0,hits:0,loss:0,drift:0}));
    const trials=stats.length*5;
    // Episodic UCB1. Only training starts are used for updates and winner selection.
    for(let n=0;n<trials;n++){
      const ucb=x=>x.n?x.q+Math.sqrt(2*Math.log(n+1)/x.n):Infinity;
      const arm=stats.reduce((x,y)=>ucb(y)>ucb(x)?y:x);
      const i=arm.n%12;
      const b=run(arm.weights,i);
      const gain=Math.max(0,Math.min(1,(b.reward/10000-b.drift/120+1)/2.5));
      arm.n++;arm.q+=(gain-arm.q)/arm.n;arm.hits+=b.hits;arm.loss+=b.loss;arm.drift+=b.drift;
    }
    const best=stats.reduce((x,y)=>y.q>x.q?y:x);
    const pairs=ids=>ids.map(i=>({before:run(base,i),after:run(best.weights,i)}));
    const train=pairs(Array.from({length:12},(_,i)=>i));
    const hold=pairs(Array.from({length:10},(_,i)=>i+201));
    const gate=assess(train,hold);
    const arms=stats.map(x=>({...x,q:+x.q.toFixed(5),reason:x.hits?'碰撞':x===best?'进入盲测':'平均回报较低'}));
    const causeDetail=gate.passed?'通过安全与距离对照':gate.regressions?'部分路段退步，保留旧版':'收益不足，保留旧版';
    // Portable, bounded probe matrices for rank RPC compatibility. Admission uses paired episodes.
    const probes=rows=>rows.map(({before:a,after:b})=>({
      key:'pose-'+a.pose,actions:[[a.drift,a.hits,a.pose],[b.drift,b.hits,b.pose],[0,0,b.pose]],
      reward:[a.hits?0:16,b.hits?0:16,0]
    }));
    const {wins,...score}=gate;
    return {data:{features:['center','pace','preview'],train:probes(train),hold:probes(hold)},
      calibration:{cause,causeDetail,arms,wins,old:base,seconds:10,train,hold,
        score:{...score,tried:trials,program:{weights:best.weights}}}};
  }
  root.RaceLab={driver,lab,assess,episode};
})(globalThis);
