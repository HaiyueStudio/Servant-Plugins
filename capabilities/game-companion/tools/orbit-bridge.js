// Exercises the actual game engine. No writes to round state, hit counters or clock.
function installSkill(binding){
  const cfg=window.petConfig;
  const send=v=>window.ipc.postMessage(JSON.stringify(v));
  let validation=null;
  let mode='playing',pilot,game,indicator,current,gate,passed=0,auto=0,human=0,last=0,
    yieldUntil=0,feedback=null,target=[.5,.5],sampled,frames=0;
  function report(){
    const p=game.state,paused=p.phase==='paused',over=p.phase==='over';
    const complete=cfg.stage==='replay'?passed>=3:over;
    const text=paused?'已暂停 · 空格继续':over?'本轮结束':mode==='manual'?'手动驾驶 · F2 交还':
      performance.now()<yieldUntil?'你来驾驶':mode==='locked'?'初始策略 · F3 解锁':'协助避障 · 按方向键可随时接管';
    indicator.textContent=text+'　过门 '+passed+'　碰撞 '+p.hits;
    send({mode,paused,complete,over,passed,auto,human,hits:p.hits,feedback,target,frames,elapsed:Math.round(p.time*10)/10,
      validation,calibration:pilot.calibration});
  }
  function control(op){
    const p=game.state;
    if(op==='pause'&&p.phase==='playing'||op==='resume'&&p.phase==='paused')game.action();
    if(op==='lock'||op==='takeover'){
      const value=op==='lock'?'locked':'manual';
      mode=mode===value?'playing':value;feedback=null;sampled=null;
    }
    if(op==='player'&&p.phase==='playing'){
      // Short nudge through the game's own keyboard listeners (J).
      window.dispatchEvent(new KeyboardEvent('keydown',{code:'ArrowLeft'}));
      setTimeout(()=>window.dispatchEvent(new KeyboardEvent('keyup',{code:'ArrowLeft'})),180);
    }
    report();
  }
  const wait=setInterval(()=>{
    if(document.body?.dataset.renderStatus==='failed')throw Error(document.querySelector('#status')?.textContent);
    if(!window.__pilot||document.body?.dataset.renderStatus!=='ready')return;
    clearInterval(wait);
    game=window.__pilot;
    pilot=GameSkills.orbit(binding,cfg.graph,game.rules);
    if(cfg.stage==='sample'){
      const data=pilot.training();
      send({data,calibration:pilot.calibration});
      return;
    }
    if(cfg.stage==='replay'){
      const [safety,clearance,cost]=cfg.weights;
      if(20*safety<=9*Math.abs(clearance)+314*Math.abs(cost))throw Error('偏好权重会覆盖安全优先级');
      const results=Array.from({length:8},(_,i)=>pilot.evaluate(cfg.weights,21000+i));
      validation={seeds:results.length,hits:results.reduce((s,v)=>s+v.hits,0),passed:results.reduce((s,v)=>s+v.passed,0)};
      if(validation.hits||results.some(v=>!v.alive))throw Error('独立试驾未通过');
    }
    indicator=document.createElement('div');
    indicator.style.cssText='pointer-events:none;position:fixed;bottom:16px;left:50%;transform:translateX(-50%);font:14px Microsoft YaHei;white-space:nowrap;color:#c9fcff;background:#09192de6;border:1px solid #55e6ea66;padding:7px 18px;border-radius:20px';
    document.body.append(indicator);
    window.petBoard=control;
    window.addEventListener('keydown',e=>{
      const op={F2:'takeover',F3:'lock',KeyJ:'player'}[e.code];
      if(op){e.preventDefault();e.stopImmediatePropagation();if(!e.repeat)control(op)}
    },true);
    window.petAxis=(p,dt,axis,keys,pointers)=>{
      const now=performance.now();
      if(p!==current){
        current=p;auto=human=passed=frames=yieldUntil=0;gate=sampled=feedback=null;
      }
      if(gate?.passed){passed++;gate=null}
      if(p.phase!=='playing')return axis;
      frames++;
      gate=p.gates.find(g=>!g.passed);
      const held=axis||keys||pointers;
      if(held){human++;yieldUntil=now+480;feedback=null;sampled=null}
      let result=axis;
      if(!held&&mode!=='manual'&&now>=yieldUntil&&gate){
        const move=pilot.drive(p,mode==='locked'?cfg.base:cfg.weights,dt);
        result=move.key;
        if(result)auto++;
        const angle=p.angle+(move.a||0);
        target=[.5+.26*Math.cos(angle),.5-.32*Math.sin(angle)];
        if(mode==='playing'&&move.c&&sampled!==gate&&move.c.eta>.4){
          sampled=gate;
          feedback=pilot.label(p,move.c);
        }
      }
      if(now-last>=110){report();last=now}
      return result;
    };
    game.action();
    report();
    // Paused / hidden games can stop receiving engine callbacks.
    setInterval(()=>{
      // The original game pauses on blur. A rehearsal has no operator and is
      // hidden by design. Never override an interactive player's pause.
      if(cfg.stage==='replay'&&game.state.phase==='paused')game.action();
      if(game.state.phase!=='playing')report();
    },200);
  },40);
}
