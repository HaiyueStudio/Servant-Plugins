// Search stroke programs on the actual game's seeded wave generator and hit rules.
// Never write to game state from a live pilot. A proposal contains only two screen points.
(function(root){
  function plan(api,r,s,w){
    const fruit=s.items.filter(p=>p.kind==='fruit'&&p.y>p.radius&&p.y<s.height-p.radius);
    if(!fruit.length||!w[0])return null;
    const bad=s.items.filter(p=>p.kind!=='fruit');
    let best=null;
    for(const u of fruit){
      const endpoints=w[0]>1?fruit:[u];
      for(const v of endpoints){
        if(v.id<u.id)continue;
        const length=Math.hypot(v.x-u.x,v.y-u.y);
        if(length>200*w[0])continue;
        const a={x:u.x-6,y:u.y},b={x:v.x+6,y:v.y};
        if(a.x<0||b.x>1000||Math.hypot(b.x-a.x,b.y-a.y)<1)continue;
        if(bad.some(p=>r.intersects(a,b,{...p,radius:p.radius+3})))continue;
        const count=fruit.filter(p=>r.intersects(a,b,p)).length;
        // Forecast danger along the whole stroke. A short cut may replace a risky chain.
        const risk=w[2]<=4&&bad.filter(p=>p.kind==='bomb').some(p=>w[2]&&
          r.intersects(a,b,{...api.predict(p,s.height,r.FLIGHT_SPEED*.035*w[2]),radius:p.radius+9}));
        if(risk&&w[2]>=3)continue;
        const value=count*1000-length*.15+(u.vy>0?90:0)-(risk?1300:0);
        if(!best||value>best.value)best={a,b,value,count,risk};
      }
    }
    if(best&&w[2]>4&&best.count<3&&fruit.some(p=>p.vy<0)){
      const t=(w[2]-4)*.05*r.FLIGHT_SPEED;
      const future={...s,items:s.items.map(p=>({...p,...api.predict(p,s.height,t)}))};
      const target=plan(api,r,future,[w[0],w[1],0]);
      if(target&&target.count>best.count)return null;
    }
    return best;
  }
  function cooldown(w){return w[0]===1?.62:.44-.045*w[1]}
  function episode(api,r,g,w,seed){
    const s=r[g.init](seed,540+(seed%4)*42,1);
    s.phase='playing';
    let strokes=0,chains=0,next=0,risks=0;
    while(s.phase==='playing'&&s.elapsed<18){
      r[g.step](s,1/60);
      if(s.elapsed<next)continue;
      const p=plan(api,r,s,w);
      next=s.elapsed+(p?cooldown(w):.05);
      if(!p)continue;
      const n=r[g.hit](s,p.a,p.b).length;
      r[g.release](s);
      strokes++;if(n>=2)chains++;if(p.risk)risks++;
    }
    return {seed,score:s.score,bombs:s.bombs,strokes,chains,risks};
  }
  function learn(api,r,g,old,signal){
    const initial=!old[0],persona=signal[2]||1,brake=signal[1];
    const train=Array.from({length:12},(_,i)=>101+17*i);
    const hold=Array.from({length:10},(_,i)=>1009+31*i);
    const cache=new Map();
    const run=(w,seed)=>{
      const key=w.join('/')+'@'+seed;
      if(!cache.has(key))cache.set(key,episode(api,r,g,w,seed));
      return cache.get(key);
    };
    const sum=(rows,k)=>rows.reduce((n,v)=>n+v[k],0);
    // Translate the race braking reserve into anticipation intervals, never copy a game action.
    const horizon=brake?Math.max(1,Math.ceil((9-brake)/2)):0;
    const candidates=initial?[[1,0,0]]:[2,3,4].flatMap(length=>[2,4,6].map(speed=>[length,speed,0]));
    function search(warm){
      return candidates.map(([len,pace])=>{
        const weights=[len,pace,warm];
        const rows=train.map(i=>run(weights,i));
        const score=sum(rows,'score'),strokes=sum(rows,'strokes'),chains=sum(rows,'chains');
        const cost=persona===2?strokes*4:persona===3?-chains*8:strokes;
        return {weights,score,chains,strokes,objective:score-cost-10000*sum(rows,'bombs')};
      }).sort((a,b)=>b.objective-a.objective);
    }
    const cold=search(0),warm=initial||!horizon?[]:[...search(horizon),...search(horizon+4)].sort((a,b)=>b.objective-a.objective);
    const accepted=!!warm.length&&warm[0].objective>cold[0].objective&&warm[0].score>=cold[0].score;
    const chosen=(accepted?warm:cold)[0];
    const pairs=ids=>ids.map(seed=>({before:run(old,seed),after:run(chosen.weights,seed)}));
    const a=pairs(train),b=pairs(hold);
    const comparison=warm.length?hold.map(seed=>({cold:run(cold[0].weights,seed),warm:run(warm[0].weights,seed)})):[];
    const regression=p=>p.after.bombs||p.after.score<p.before.score;
    const wins=b.filter(p=>p.after.score>p.before.score).length;
    const regressions=[...a,...b].filter(regression).length;
    const total=(set,k)=>sum(set.map(x=>x[k]),'score');
    const score={program:{weights:chosen.weights},tried:cold.length+warm.length,train:a.length,hold:b.length,
      before:total(a,'before'),after:total(a,'after'),held_before:total(b,'before'),held_after:total(b,'after'),regressions};
    score.passed=regressions===0&&wins>=8&&score.after>score.before&&score.held_after>score.held_before;
    const rows=set=>set.map(({before:x,after:y})=>({key:'wave-'+x.seed,
      actions:[[x.seed%1000,x.chains,x.strokes],[y.seed%1000,y.chains,y.strokes],[0,0,0]],reward:[x.score,y.score,0]}));
    return {data:{features:['sweep','tempo','anticipate'],train:rows(a),hold:rows(b)},
      calibration:{stage:'waves',persona,old,train:a,hold:b,score,wins,cold,warm,comparison,accepted,horizon,
        cause:initial?'校准单切':signal[0]?'误碰风险':'多目标同屏',causeDetail:score.passed?'配对改善':'没有进一步收益'}};
  }
  root.BladeLab={learn,plan,cooldown,episode};
})(globalThis);
