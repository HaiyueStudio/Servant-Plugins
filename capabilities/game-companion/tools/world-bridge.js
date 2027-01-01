function installWorld(api){
  const cfg=window.petConfig,ink=cfg.graph.family==='pinball',grid=cfg.graph.family==='grid',live=cfg.stage==='live';
  const send=v=>window.ipc.postMessage(JSON.stringify(v));
  let mode='playing',paused=false,last=0,hand=0,human=0,frames=0,s,indicator,h,control,now=0;
  const held=new Set();
  function report(){
    if(!s)return;
    const {world,feedback,...rest}=s;
    const text=paused?'已暂停':mode==='manual'?'手动接管 · F2 交还':mode==='locked'?'初始策略 · F3 解锁':now<hand?'你来操作':ink?'协助挥板 · F2 接管':grid?'协助控球 · F2 接管':'协助瞄准 · F2 接管';
    indicator.textContent=text+'　'+(ink?'得分 '+s.count+'　剩球 '+s.total+'　挥板 '+s.flips:grid?'路径 '+s.count+'/'+s.total+'　制动 '+s.brakes:'得分 '+s.count+'　生命 '+s.total+'　规避 '+s.evades);
    send({...rest,mode,paused,human,frames,feedback:mode==='playing'&&now>=hand?feedback:null,
      schema:world.schema,objects:world.targets.length+world.hazards.length,elapsed:s.elapsed??Math.round(world.time*10)/10});
  }
  function pause(value){
    if(value===paused)return;
    if(ink){window.petRelease?.();h.game.setPaused(value)}
    else if(grid){if(value)h.engine.stop();else h.engine.run()}
    else if(h.game.phase===(value?'playing':'paused'))h.game.togglePause();
    paused=value;
  }
  function command(op){
    if(op==='takeover'||op==='lock'){
      window.petRelease?.();
      const m=op==='lock'?'locked':'manual';mode=mode===m?'playing':m;
    }else if(op==='pause'||op==='resume')pause(op==='pause');
    else if(op==='player'){
      const key=grid?'ArrowRight':'a',code=grid?key:'KeyA';
      window.dispatchEvent(new KeyboardEvent('keydown',{code,key}));
      setTimeout(()=>window.dispatchEvent(new KeyboardEvent('keyup',{code,key})),140);
    }
    report();
  }
  const wait=setInterval(()=>{
    if(document.querySelector('#result')?.dataset.status==='failed'||document.body?.dataset.renderStatus==='failed'){
      clearInterval(wait);send({error:document.body.dataset.renderError||document.querySelector('#result')?.textContent||'engine failed'});return;
    }
    if(!window.__world||document.body?.dataset.renderStatus!=='passed')return;
    clearInterval(wait);h=window.__world;
    if(cfg.stage==='sample'){
      send({data:ink?InkSkills.curriculum():WorldSkills.curriculum(grid),calibration:{world:1,skill:ink?'intercept':grid?'braking':'lead',engine:document.body.dataset.physicsBackend||'WebGPU'}});return;
    }
    indicator=document.createElement('div');
    indicator.style.cssText='position:fixed;pointer-events:none;left:50%;transform:translateX(-50%);bottom:12px;border-radius:20px;background:#142345db;color:#e5fbff;font:14px Microsoft YaHei;white-space:nowrap;padding:7px 15px';
    document.body.append(indicator);
    control=ink?InkSkills.pilot(api,h):grid?WorldSkills.maze(api,h):WorldSkills.strike(api,h);
    window.petBoard=command;
    window.addEventListener('keydown',e=>{
      if(['F2','F3','Space'].includes(e.code)){
        e.stopImmediatePropagation();e.preventDefault();
        if(!e.repeat)command(e.code==='F2'?'takeover':e.code==='F3'?'lock':paused?'resume':'pause');
      }else if(/^(Arrow|Key[WASDJBK])/.test(e.code)){held.add(e.code);hand=performance.now()+450}
    },true);
    window.addEventListener('keyup',e=>held.delete(e.code),true);
    window.addEventListener('pointerdown',()=>{held.add('pointer');hand=performance.now()+450},true);
    for(const n of ['pointerup','pointercancel','blur'])window.addEventListener(n,()=>held.clear(),true);
    if(!grid&&!ink)h.game.startSortie();
    window.worldTick=delta=>{
      now=performance.now();
      if(ink)paused=h.game.paused;
      else if(!grid)paused=h.game.phase==='paused';
      if(paused)return;
      if(held.size){human++;hand=now+450}
      const active=mode!=='manual'&&now>=hand&&!held.size;
      const dt=Math.min(.06,Math.max(.005,(delta||16.667)/1000));
      s=control(dt,mode==='locked'?cfg.base:cfg.weights,active);
      frames++;
      if(now-last>=180||frames===1||s.complete&&now-last>40){last=now;report()}
    };
    setInterval(()=>{
      if(ink&&h.game.paused&&!live)h.game.setPaused(false);
      if(!grid&&!ink&&h.game.phase==='paused'&&!live)h.game.togglePause();
      if(paused)report();
    },250);
  },40);
}
