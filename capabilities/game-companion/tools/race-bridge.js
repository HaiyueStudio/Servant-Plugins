function installRace(api){
  const cfg=window.petConfig, live=cfg.stage==='live';
  const reactor=cfg.weights[0]>4;
  if(reactor)history.replaceState(null,'','?track=reactor-run');
  const send=v=>window.ipc.postMessage(JSON.stringify(v));
  window.petStart=(game,rules)=>{
    if(cfg.stage==='sample'){
      send(CourseLab.learn(api,rules,cfg.graph,cfg.weights,cfg.base));return;
    }
    let mode='playing',hand=0,frames=0,human=0,auto=0,last=0,wide=0,limited=0,hits=0,boosts=0,boost=false;
    let brakes=0,lastTime=0,lastHits=0,active=false,steer=0;
    const held=new Set();
    const hud=document.createElement('div');
    hud.style.cssText='pointer-events:none;position:fixed;bottom:14px;left:50%;transform:translateX(-50%);font:14px Microsoft YaHei;color:#effaff;background:#101936eb;padding:8px 18px;border:1px solid #589cb0;border-radius:20px;white-space:nowrap';
    document.body.append(hud);
    const feedback={key:'pace',actions:[[1,0,0],[1,1,0],[1,0,1]],reward:[1,1,1]};
    function report(){
      const {track,state:s}=api.read(game);
      const count=Math.round((s.finished?rules.TOTAL_LAPS:s.lap-1)*track.length+s.distance);
      const paused=game.phase==='paused';
      hud.textContent=(paused?'已暂停':mode==='manual'?'手动接管':mode==='locked'?'初始策略':held.size||performance.now()<hand?'你来驾驶':'自动驾驶 · F2 接管')+(reactor?'　反应堆回廊 · 制动 '+brakes:'')+'　赛程 '+count+'　耐久 '+Math.round(s.health)+'　加速带 '+boosts;
      send({schema:'pet.world/v1',mode,paused,human,frames,auto,count,total:Math.floor(s.health),
        hits:s.wallHits,boosts,brakes,reactor,complete:s.destroyed||s.finished,elapsed:+s.elapsed.toFixed(2),
        feedback:active?feedback:null,experience:{wins:limited+wide+hits,losses:0,wide,limited,brakes,boosts,hits:{other:hits}},
        target:[.5-.32*steer,.72]});
    }
    window.petBoard=op=>{
      if(op==='takeover'||op==='lock'){
        const selected=op==='lock'?'locked':'manual';
        mode=mode===selected?'playing':selected;active=false;
      }
      if((op==='pause'&&game.phase!=='paused')||(op==='resume'&&game.phase==='paused'))game.togglePause();
      if(op==='player'){
        window.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyA',key:'a'}));
        setTimeout(()=>window.dispatchEvent(new KeyboardEvent('keyup',{code:'KeyA',key:'a'})),140);
      }
      report();
    };
    window.addEventListener('keydown',e=>{
      if(['F2','F3','Space'].includes(e.code)){
        e.stopImmediatePropagation();e.preventDefault();
        if(!e.repeat)window.petBoard(e.code==='F2'?'takeover':e.code==='F3'?'lock':game.phase==='paused'?'resume':'pause');
      }else if(/^(Arrow|Key[WASD])/.test(e.code))held.add(e.code);
    },true);
    const release=key=>{if(held.delete(key))hand=performance.now()+450};
    window.addEventListener('keyup',e=>release(e.code),true);
    window.addEventListener('pointerdown',e=>held.add(e.pointerId),true);
    for(const k of ['pointercancel','pointerup'])window.addEventListener(k,e=>release(e.pointerId),true);
    window.addEventListener('blur',()=>held.clear());
    window.petDrive=()=>{
      const {track,state:s}=api.read(game);
      if(s.elapsed<lastTime){
        brakes=lastHits=auto=limited=wide=hits=boosts=0;boost=false;
      }
      lastTime=s.elapsed;
      const engaged=!held.size&&performance.now()>=hand&&mode!=='manual';
      if(active&&engaged&&mode==='playing')hits+=Math.max(0,s.wallHits-lastHits);
      lastHits=s.wallHits;active=engaged&&mode==='playing';
      if(!boost&&s.boostRemaining>0)boosts++;
      boost=s.boostRemaining>0;
      if(!engaged){steer=0;return undefined}
      const control=CourseLab.driver(api,rules,track,s,active?cfg.weights:cfg.base);
      steer=control.steer;
      if(active){
        auto++;brakes+=control.brake;
        if(Math.abs(s.lateral)>38)wide++;
        else if(!boost&&s.speed>600&&control.throttle===0)limited++;
      }
      return control;
    };
    game.restart();
    const frame=()=>{
      const now=performance.now();
      frames++;
      if(held.size)human++;
      if(now-last>=140){last=now;report()}
      requestAnimationFrame(frame);
    };
    frame();report();
    setInterval(()=>{
      if(!live&&game.phase==='paused')game.togglePause();
      if(game.phase==='paused')report();
    },200);
  };
}
