(function(root){
'use strict';
const delays=[.012,.052,.079];
function trial(x,v,speed,key){
  // Arrival relative to a finite paddle span. Delay models the time taken by the joint.
  const rows=delays.map(t=>{
    const px=x+v*t,offset=Math.abs(px+12.5);
    const rise=(t-.045)*speed;
    const safe=offset>=16&&offset<=145&&rise>=-13&&rise<=34;
    return [safe?32:0,Math.round(100*t),Math.round(Math.min(900,offset))];
  });
  const reward=delays.map(t=>{
    const offset=Math.abs(x+12.5+v*t),rise=(t-.045)*speed;
    return offset>=15&&offset<=146&&rise>=-14&&rise<=35?32:0;
  });
  return {key,actions:rows,reward};
}
function curriculum(){
  const data={features:['safe_pass','early_flip','travel'],train:[],hold:[]};
  const seen=new Set();
  for(let i=0;i<4096&&data.hold.length<20;i++){
    const c=trial(i*73%300-162,i*547%1600-800,420+i*113%800,'pin-'+i);
    const key=JSON.stringify(c.actions);
    if(seen.has(key)||c.reward[0]!==0||!c.reward.includes(32)||!c.actions.some(a=>a[0])||
      c.reward.some((n,j)=>n!==c.actions[j][0]))continue;
    seen.add(key);
    (data.train.length<52?data.train:data.hold).push(c);
  }
  if(data.hold.length!==20)throw Error('insufficient pinball trials');
  return data;
}
function pilot(api,h){
  const read=WorldSkills.observer(),actor={radius:11};
  let key='',until=0,last=-1,flips=0,auto=0,launches=0,feedback=null;
  let returns=0,misses=0,pending=null;
  function hold(k){
    if(key===k)return;
    if(key)api.apply(h.game,key,-705,false);
    key=k;
    if(key)api.apply(h.game,key,-705,true);
  }
  window.petRelease=()=>hold('');
  return (dt,w,active)=>{
    const {actor:p,board}=api.read(h.game);
    actor.x=p.x;actor.y=p.y;
    const frame=read(dt,actor,{kind:'pinball',gravity:-650},[],[],{paddle:true},
      {score:board.score,balls:board.balls},board.phase==='over');
    const a=frame.actor,t=frame.time;
    if(!active||frame.terminal||t>until)hold('');
    if(!active)pending=null;
    if(pending){
      if(board.balls<pending.balls){misses++;pending=null}
      else if(a.vy>120&&t-pending.time<.32){returns++;pending=null}
      else if(t-pending.time>.45)pending=null;
    }
    if(active&&!frame.terminal){
      auto++;
      if(board.phase==='ready'&&t-last>.5){hold('launch');last=t;until=t+.035;launches++}
      if(board.phase==='playing'&&a.vy<0&&t-last>.15){
        const row=trial(a.x,a.vx,-a.vy,'pin-live-'+frame.seq);
        const i=GameSkills.rank(row.actions,w);
        const choice=api.intercept(a.x,a.y,a.vx,a.vy,delays[i||1]);
        if(choice){
          hold(choice);last=t;until=t+.094;flips++;feedback=row;
          pending={balls:board.balls,time:t};
        }
      }
    }
    return {world:frame,feedback,auto,flips,launches,returns,misses,complete:frame.terminal,
      count:board.score,total:board.balls,pos:[Math.round(a.x),Math.round(a.y)],
      experience:{wins:misses,losses:0,sample:feedback},target:[Math.max(.02,Math.min(.98,.5+a.x/540)),.82]};
  };
}
root.InkSkills={pilot,curriculum};
})(globalThis);
