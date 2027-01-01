function installCube(api){
  const cfg=window.petConfig,send=x=>window.ipc.postMessage(JSON.stringify(x));
  window.addEventListener('unhandledrejection',e=>send({error:String(e.reason)}));
  window.petStart=(game,r)=>{
    if(cfg.stage==='sample'){
      try{send(Expedition.learn(api,r,cfg.weights,cfg.base))}catch(e){send({error:String(e)})}
      return;
    }
    const label=document.createElement('div');
    label.style.cssText='position:fixed;left:50%;bottom:12px;transform:translateX(-50%);padding:8px 15px;background:#092130e8;color:#befde8;border-radius:18px;pointer-events:none;white-space:nowrap;font:14px Microsoft YaHei';
    document.body.append(label);
    let paused=false,mode='playing',frames=0,human=0,auto=0,last=0,time=0,tick=performance.now();
    let wins=0,losses=0,moves=0,checks=0,round=0,due=0,held=false,step=false,expected=null;
    const long=typeof Expedition!=='undefined';
    let deep;
    let assisted=false,manualPuzzle=false;
    let phase='setup',session,queue=[],p,active,base;
    let seed=Number(new URLSearchParams(location.search).get('seed'))||Date.now()>>>0;
    function bind(){
      session=api.read(game);
      p=CubeLab.probe(api,r,String(api.board(session)[api.fields.order]));
      const plan=w=>{
        if(!long||w[0]<=3)return p.compile(w);
        if(p.ops.length!==12)return p.compile([3,3,w[2]]);
        deep??=Expedition.create(p);
        return deep(w);
      };
      active=plan(cfg.weights);base=plan(cfg.base);expected=null;queue=[];
    }
    function start(){
      api.open(game,'2');bind();assisted=false;manualPuzzle=false;phase='setup';
      queue=CubeLab.challenge(2,seed+round*19,(long?[4,9,24]:[3,5,6])[round]);
    }
    start();
    function report(){
      const hint=paused?'已暂停':mode==='manual'?'你来转动 · F2 交给我':mode==='locked'?'初始策略':
        phase==='done'?'本轮结束 · N 再来':phase==='setup'?'准备挑战':phase==='wait'?'核对盘面':'我来还原 · F2 接管';
      label.textContent=hint+'　还原 '+wins+'　超出深度 '+losses+'　校验 '+checks;
      const feedback={key:'turns',actions:[[1,0,0],[0,1,0],[0,0,1]],reward:[Math.min(32,wins),Math.min(32,losses),0]};
      send({mode,paused,frames,human,auto,schema:'pet.world/v1',count:wins,total:wins,elapsed:+time.toFixed(2),
        complete:false,finished:phase==='done',moves,checks,losses,target:[.5,.5],
        feedback:mode==='playing'&&wins+losses>0?feedback:null,experience:{participation:{human,shared:0,commands:0,actions:moves},wins,losses,checks,hits:{other:0}}});
    }
    function replan(){
      expected=null;step=false;queue=[];phase='plan';
    }
    window.petBoard=op=>{
      if(op==='takeover'||op==='lock'){
        const m=op==='lock'?'locked':'manual';mode=mode===m?'playing':m;
        if(phase==='solve')replan();
        if(mode==='manual'&&phase!=='setup'){manualPuzzle=true;assisted=false;replan()}
      }
      if(op==='pause'||op==='resume')paused=op==='pause';
      if(op==='player'&&!paused&&phase==='setup')step=true;
      if(op==='next'&&!paused&&phase==='done'&&!api.busy(session)){round=0;seed=(seed+127)>>>0;start()}
      report();
    };
    window.addEventListener('keydown',e=>{
      const op={Space:paused?'resume':'pause',F2:'takeover',F3:'lock',KeyJ:'player',KeyN:'next'}[e.code];
      if(op){e.preventDefault();e.stopImmediatePropagation();if(!e.repeat)window.petBoard(op)}
    },true);
    window.addEventListener('pointerdown',()=>{held=true;mode='manual';manualPuzzle=true;assisted=false;replan()},true);
    for(const k of ['pointerup','pointercancel','blur'])window.addEventListener(k,()=>held=false,true);
    window.petPaused=()=>paused;
    window.petStep=g=>{
      const now=performance.now();frames++;time+=Math.min(.1,(now-tick)/1000);tick=now;
      if(now-last>120){last=now;report()}
      if(api.read(g)!==session){bind();mode='manual';manualPuzzle=true;assisted=false;replan()}
      if(held||mode==='manual'){human++;return}
      if(mode==='playing'&&phase!=='done')auto++;
      if(api.busy(session))return;
      const m=api.board(session);
      if(expected!==null){
        if(p.read(m)!==expected){mode='manual';replan();return}
        checks++;expected=null;
      }
      if(phase==='done')return;
      if(phase==='wait'){
        if(time<due)return;
        if(++round===3){phase='done';report();return}
        start();return;
      }
      if(phase==='setup'&&!queue.length&&!step)phase='plan';
      if(phase==='plan'){
        queue=(mode==='locked'?base:active).solve(m).path??[];
        phase='solve';
      }
      if(phase==='solve'&&!queue.length){
        if(assisted||!api.solved(m)){
          if(api.solved(m))wins++;else losses++;
        }
        if(manualPuzzle){phase='done';report();return}
        phase='wait';due=time+.65;return;
      }
      // J is a manual positive outer-layer turn during setup. Neutralize it
      // before continuing the scheduled exercise. Solve never sees this queue.
      const index=step?1:queue[0];
      if(index!==undefined&&api.turn(session,p.moves[index])){
        if(step){step=false;human++;queue.unshift(p.inverse[index])}
        else queue.shift();
        if(phase==='solve'){moves++;assisted=true}
        expected=p.next(p.read(m),index);
      }
    };
    report();
  };
}
