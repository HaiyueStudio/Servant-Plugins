function installArena(api){
  const cfg=window.petConfig,send=x=>window.ipc.postMessage(JSON.stringify(x));
  window.addEventListener('error',e=>send({error:String(e.message)}));
  window.addEventListener('unhandledrejection',e=>send({error:String(e.reason)}));
  window.petStart=(game,r)=>{
    if(cfg.stage==='sample'){
      try{
        const result=ArenaLab.learn(api,r,cfg.weights,cfg.base);
        if(typeof Squad!=='undefined'){result.calibration.team=Squad.evaluate(api,r,result.calibration);result.calibration.teamVersion=2;}
        send(result);
      }
      catch(e){send({error:String(e)})}
      return;
    }
    const status=document.createElement('div');
    status.style.cssText='position:fixed;left:50%;bottom:10px;transform:translateX(-50%);padding:7px 14px;background:#092130e8;color:#befde8;border-radius:18px;pointer-events:none;white-space:nowrap;font:14px Microsoft YaHei';
    document.body.append(status);
    let mode='playing',paused=false,human=0,auto=0,frames=0,hand=0,last=0,prior=0,lastHp=100,damage=0,opportunities=0,active=false;
    let s=api.read(game),pilot=ArenaLab.policy(cfg.weights),base=ArenaLab.policy(cfg.base);
    if(typeof Squad!=='undefined')Squad.attach(s,cfg.weights);
    const held=new Set(),keys=new Set();
    let path=[],goal=null,requested=null,shared=0,travel=0,arrived=0,previous=null,repath=0;
    const resetSquad=s.petReset;
    s.petReset=()=>{
      resetSquad?.();
      pilot=ArenaLab.policy(cfg.weights);base=ArenaLab.policy(cfg.base);
      held.clear();keys.clear();path=[];goal=requested=previous=null;
      shared=travel=arrived=repath=hand=prior=damage=opportunities=auto=human=frames=last=0;
      lastHp=100;active=false;
    };
    function rally(to){
      requested=to;goal=to;path=WorldGraph.route(s,s.player,goal);repath=s.time+1;
    }
    function direction(p,pad){
      const x=(pad?.values.x||0)+Number(keys.has('KeyD'))-Number(keys.has('KeyA'));
      const y=(pad?.values.y||0)+Number(keys.has('KeyS'))-Number(keys.has('KeyW'));
      if(Math.hypot(x,y)>.12){
        if(!goal)requested={x:p.x,z:p.z};
        goal=null;path=[];shared++;human++;
        return {x,y};
      }
      if(requested&&!goal)rally(requested);
      if(!goal)return {x:0,y:0};
      if(WorldGraph.dist(p,goal)<.18){goal=requested=null;path=[];arrived++;return {x:0,y:0}}
      if(s.time>=repath)rally(goal);
      return WorldGraph.steering(p,path);
    }
    const feedback={key:'arena',actions:[[0,0,1],[1,0,0],[0,1,0]],reward:[0,1,1]};
    function report(){
      const m=s.petMate;
      status.textContent=(paused?'已暂停':mode==='manual'||hand>performance.now()||held.size?'你在操作':mode==='locked'?'初始策略':keys.size?'你走位 · 我掩护':goal?'前往集合点':'WASD 走位 · G 集合 · F2 接管')+'　命中 '+s.hits+' / '+s.shots+'　生命 '+s.health+(m?'　队友 '+m.health+' HP · '+m.hits+' 命中 · T '+(m.orders%2?'跟随':'驻守'):'');
      send({mode,paused,human,auto,frames,schema:'pet.world/v1',count:ArenaLab.points(s)+(m?ArenaLab.points(m):0),total:s.health,
        allyHits:m?.hits,allyKills:m?.kills,allyHealth:m?.health,allyTravel:m&&+m.travel.toFixed(2),rendered:m?.rendered,orders:m?.orders,
        shared,travel:+travel.toFixed(2),arrived,hits:s.hits,kills:s.kills,shots:s.shots,elapsed:+s.time.toFixed(2),complete:!s.alive,
        target:[.5-.2*Math.sin(s.player.heading),.52-.2*Math.cos(s.player.heading)],
        feedback:active?feedback:null,experience:{participation:{human,shared,commands:m?.orders||0,actions:s.shots},wins:opportunities+(m?.hits||0),losses:0,hits:{other:damage}}});
    }
    const release=()=>{hand=performance.now()+550;active=false};
    window.addEventListener('pointerdown',e=>{held.add(e.pointerId);release()},true);
    for(const event of ['pointerup','pointercancel','lostpointercapture'])window.addEventListener(event,e=>{if(held.delete(e.pointerId))release()},true);
    window.addEventListener('blur',()=>{held.clear();keys.clear();release()});
    window.petBoard=op=>{
      if(op==='takeover'||op==='lock'){
        const m=op==='lock'?'locked':'manual';mode=mode===m?'playing':m;keys.clear();goal=requested=null;path=[];s.petPolicy?.(mode==='locked'?cfg.base:cfg.weights);release();
      }
      if(op==='next'&&!paused)s.petOrder?.();
      if(op==='pause'||op==='resume')paused=op==='pause';
      if(op==='help'&&mode==='playing'&&!paused)rally(s.player.x<-6?{x:0,z:3}:{x:-9,z:-3});
      if(op==='player'){
        const cv=document.querySelector('canvas'),rect=cv.getBoundingClientRect();
        const event=(type,x,b)=>cv.dispatchEvent(new PointerEvent(type,{pointerType:'touch',pointerId:79,button:0,buttons:b,bubbles:true,clientX:rect.left+rect.width*x,clientY:rect.top+.8*rect.height}));
        event('pointerdown',.16,1);event('pointermove',.19,1);setTimeout(()=>event('pointerup',.19,0),180);
        setTimeout(()=>window.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyD'})),820);
        setTimeout(()=>window.dispatchEvent(new KeyboardEvent('keyup',{code:'KeyD'})),1350);
      }
      report();
    };
    window.addEventListener('keydown',e=>{
      if(['KeyA','KeyS','KeyW','KeyD'].includes(e.code))keys.add(e.code);
      if(!e.repeat&&e.code==='KeyG')window.petBoard('help');
      const op={KeyT:'next',Space:paused?'resume':'pause',F2:'takeover',F3:'lock'}[e.code];
      if(op){e.preventDefault();e.stopImmediatePropagation();if(!e.repeat)window.petBoard(op)}
    },true);
    window.addEventListener('keyup',e=>keys.delete(e.code),true);
    window.petPaused=()=>paused;
    window.petPad=(g,pad)=>{
      const now=performance.now();
      s=api.read(g);
      frames++;
      if(previous)travel+=WorldGraph.dist(previous,s.player);
      previous={...s.player};
      if(active&&lastHp>s.health)damage++;
      lastHp=s.health;
      const dt=Math.min(.1,Math.max(.001,s.time-prior));prior=s.time;
      const manual=held.size||pad&&(pad.held.size||Object.entries(pad.values).some(([k,x])=>!["x","y"].includes(k)&&Math.abs(x)>.12));
      if(manual){human++;goal=requested=null;path=[];release()}
      const play=!manual&&now>=hand&&mode!=='manual'&&s.alive;
      active=play&&mode==='playing';
      if(active)auto++;
      if(now-last>130){last=now;report()}
      if(!play)return pad;
      const p=s.player,m=g.muzzle();
      const side=(m.x-p.x)*Math.cos(p.heading)-(m.z-p.z)*Math.sin(p.heading);
      const action=(active?pilot:base)(s,dt,side);
      if(action.visible&&active)opportunities++;
      return {values:{...direction(p,pad),rx:-Math.sin(action.angle),ry:-Math.cos(action.angle)},held:new Set(action.fire?['b7']:[]),pressed:new Set()};
    };
    report();
    setInterval(()=>{if(!s.alive||paused)report()},250);
  };
}
