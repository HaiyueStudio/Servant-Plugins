function installTable(api){
  const cfg=window.petConfig,send=x=>window.ipc.postMessage(JSON.stringify(x));
  window.addEventListener('unhandledrejection',e=>send({error:String(e.reason)}));
  window.petStart=g=>{
    if(cfg.stage==='sample'){
      try{send(TableLab.learn(api,g,cfg.weights,cfg.base))}catch(e){send({error:String(e)})}
      return;
    }
    let mode='playing',human=0,auto=0,frames=0,last=0,hand=0,serve=false,launches=0;
    const main=TableLab.controller(api,g,cfg.weights),base=TableLab.controller(api,g,cfg.base);
    const held=new Set();
    const label=document.createElement('div');
    label.style.cssText='position:fixed;left:12px;top:10px;color:white;background:#18314be0;border-radius:14px;padding:6px 12px;font:14px Microsoft YaHei;pointer-events:none';
    document.body.append(label);
    function release(){main.clear();base.clear();api.toggle(g,3,false);serve=false}
    function report(){
      const s=api.read(g),flips=main.count()+base.count();
      label.textContent=(s.paused?'已暂停':mode==='manual'||held.size?'你来接球':mode==='locked'?'初始策略':'桌宠接球 · F2 接管')+'　挥板 '+flips+'　得分 '+s.score;
      send({schema:'pet.world/v1',mode,human,auto,frames,paused:s.paused,elapsed:+s.time.toFixed(2),launches,flips,
        count:s.score,total:s.balls,complete:s.phase==='over',target:[.5+s.ball.x/600,.5-s.ball.y/900],
        feedback:mode==='playing'&&main.count()?{key:'flight',actions:[[1,0,0],[0,1,0],[0,0,1]],reward:[1,0,0]}:null,
        experience:{participation:{human,shared:0,commands:0,actions:flips},wins:main.count(),losses:0,hits:{other:3-s.balls}}});
    }
    window.petBoard=op=>{
      if(op==='pause'||op==='resume'){release();api.pause(g,op==='pause')}
      if(op==='takeover'||op==='lock'){
        release();const m=op==='lock'?'locked':'manual';mode=mode===m?'playing':m;
      }
      if(op==='player'){
        const key=(type)=>window.dispatchEvent(new KeyboardEvent(type,{code:'ArrowLeft'}));
        key('keydown');setTimeout(()=>key('keyup'),180);
      }
      report();
    };
    const down=k=>{held.add(k);release()};
    const up=k=>{held.delete(k);hand=performance.now()+300};
    window.addEventListener('keydown',e=>{
      if(['F2','F3'].includes(e.code)){if(!e.repeat)window.petBoard(e.code==='F2'?'takeover':'lock');return}
      if(/^(Arrow|Key[ASDWR]|Space)/.test(e.code))down(e.code);
    },true);
    window.addEventListener('keyup',e=>{if(held.has(e.code))up(e.code)},true);
    window.addEventListener('pointerdown',e=>down(e.pointerId),true);
    for(const event of ['pointerup','pointercancel'])window.addEventListener(event,e=>up(e.pointerId),true);
    window.addEventListener('blur',()=>{held.clear();release()},true);
    window.petFrame=()=>{
      const s=api.read(g),now=performance.now();frames++;
      if(now-last>130){last=now;report()}
      // A hidden verification window can lose focus. Never override pause in live play.
      if(cfg.stage==='replay'&&s.paused){api.pause(g,false);return}
      if(s.paused||s.phase==='over')return;
      if(held.size||now<hand||mode==='manual'){human++;return}
      if(mode==='playing')auto++;
      if(serve){api.toggle(g,3,false);serve=false}
      if(s.phase==='ready'){api.toggle(g,3,true);serve=true;launches++}
      (mode==='locked'?base:main).step(s);
    };
    report();
  };
}
