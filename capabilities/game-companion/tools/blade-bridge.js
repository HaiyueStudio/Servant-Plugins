function installBlade(api){
  const cfg=window.petConfig;
  const send=v=>window.ipc.postMessage(JSON.stringify(v));
  window.petStart=(game,r)=>{
    if(cfg.stage==='sample'){send(BladeLab.learn(api,r,cfg.graph,cfg.weights,cfg.base));return}
    const canvas=document.querySelector('canvas');
    const hud=document.createElement('div');
    hud.style.cssText='pointer-events:none;position:fixed;bottom:14px;left:50%;transform:translateX(-50%);font:14px Microsoft YaHei;color:white;background:#10312cee;padding:8px 18px;border-radius:20px;white-space:nowrap';
    document.body.append(hud);
    let mode='playing',hand=0,human=0,frames=0,auto=0,chains=0,opportunity=0,last=0,next=0,cuts=0,active=false;
    let previous,aim=[.5,.65],collisions=0;
    const held=new Set();
    const feedback={key:'stroke',actions:[[1,0,0],[1,1,0],[1,0,1]],reward:[0,1,1]};
    function report(){
      const s=api.state(game);
      const paused=s.phase==='paused';
      const mine=active&&!held.size&&performance.now()>=hand&&mode==='playing';
      hud.textContent=(paused?'已暂停':mode==='manual'?'手动接管':mode==='locked'?'初始策略':held.size||performance.now()<hand?'你来挥刀':'协助挥刀 · F2 接管')+'　挥刀 '+cuts+'　连切 '+chains+'　误碰 '+s.bombs;
      send({mode,paused,frames,human,auto,chains,cuts,schema:'pet.world/v1',count:s.score,total:3-s.bombs,
        bombs:s.bombs,complete:s.phase==='over',elapsed:+s.elapsed.toFixed(2),target:aim,
        feedback:mine?feedback:null,experience:{wins:opportunity,losses:0,chains,hits:{other:collisions}}});
    }
    const giveBack=()=>{hand=performance.now()+450;active=false};
    canvas.addEventListener('pointerdown',e=>{held.add(e.pointerId);giveBack()},true);
    for(const k of ['pointerup','pointercancel','lostpointercapture','pointerleave'])
      window.addEventListener(k,e=>{if((k!=='pointerleave'||e.target===canvas)&&held.delete(e.pointerId))giveBack()},true);
    window.addEventListener('blur',()=>{held.clear();giveBack()});
    window.petBoard=op=>{
      if(op==='takeover'||op==='lock'){
        const selected=op==='lock'?'locked':'manual';mode=mode===selected?'playing':selected;active=false;
      }
      const phase=api.state(game).phase;
      if((op==='pause'&&phase==='playing')||(op==='resume'&&phase==='paused'))api.action(game,'pause');
      if(op==='player'){
        const pointer=(type,x,buttons)=>canvas.dispatchEvent(new PointerEvent(type,{pointerId:78,button:0,buttons,clientX:x,clientY:100,bubbles:true}));
        pointer('pointerdown',115,1);pointer('pointermove',135,1);
        setTimeout(()=>pointer('pointerup',135,0),180);
      }
      report();
    };
    window.addEventListener('keydown',e=>{
      if(e.code==='F2'||e.code==='F3'){
        e.stopImmediatePropagation();e.preventDefault();
        if(!e.repeat)window.petBoard(e.code==='F2'?'takeover':'lock');
      }
    },true);
    window.petSweep=()=>{
      const s=api.state(game),now=performance.now();
      if(previous!==s){
        previous=s;auto=cuts=chains=collisions=opportunity=next=0;
      }
      frames++;
      if(held.size)human++;
      const engaged=!held.size&&now>=hand&&mode!=='manual'&&s.phase==='playing';
      active=engaged&&mode==='playing';
      if(active)auto++;
      if(engaged&&s.elapsed>=next){
        const w=active?cfg.weights:cfg.base;
        const p=BladeLab.plan(api,r,s,w);
        next=s.elapsed+(p?BladeLab.cooldown(w):.05);
        if(p){
          const bombs=s.bombs;
          if(active&&s.items.filter(x=>x.kind==='fruit').length>1)opportunity++;
          r[cfg.graph.release](s);
          api.cut(game,p.a,p.b);
          if(active){
            cuts++;if(s.combo.count>=2)chains++;
            collisions+=s.bombs-bombs;
          }
          r[cfg.graph.release](s);
          aim=[p.b.x/1000,p.b.y/s.height];
        }
      }
      if(now-last>=125){last=now;report()}
    };
    api.action(game,'start');report();
    setInterval(()=>{
      if(api.state(game).phase==='paused'){
        if(cfg.stage!=='live')api.action(game,'pause');
        report();
      }
    },200);
  };
}
