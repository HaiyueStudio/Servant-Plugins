// Trusted family policy for planar grouping games. Only the generated binding knows
// the controller's methods. The bridge never edits completion/score or the save.
function globalThisAdapter(api) {
  'use strict';
  const send=v=>window.ipc.postMessage(JSON.stringify(v));
  const cfg=window.petConfig;
  let game,r,current,seen=0,mode='playing',paused=false,chain=cfg.stage==='replay',
    due=0,feedback=null,auto=0,human=0,last=null,indicator;
  function align(p,g) {
    if(!api.align(p,g,r.rotateGroup))throw Error('rotation not allowed');
  }
  function choices(p,key) {
    const fixed=p.groups.filter(r.isGroupPlaced);
    const groups=p.groups.filter(g=>!r.isGroupPlaced(g)).slice(0,64);
    const actions=[],reward=[];
    for(const g of groups){
      const adjacent=fixed.filter(a=>g.pieces.some(i=>a.pieces.some(j=>r.areNeighbors(p,i,j))));
      const coverage=adjacent.reduce((n,a)=>n+a.pieces.length,g.pieces.length);
      actions.push([Math.min(g.angle,4-g.angle),Math.min(1000,coverage*10),Math.max(0,50-Math.round(Math.hypot(g.x,g.y)/24))]);
      // Ground truth from a counterfactual drop using the original rules on a private board.
      const q={...p,groups:p.groups.map(a=>({...a,pieces:[...a.pieces]}))};
      const m=q.groups.find(a=>a.id===g.id);
      align(q,m);
      r.snapGroup(q,m,1e-6);
      reward.push(Math.min(1000,m.pieces.length*10));
    }
    return {groups,row:{key,actions,reward}};
  }
  function sample(){
    const data={features:['turn_work','coverage','short_travel'],train:[],hold:[]};
    for(let i=1;i<=48;i++){
      const seed=(i*982451653)>>>0;
      const p=r.createPuzzle(4,5,1.5,true,seed);
      for(let j=0;j<3+i%8;j++){
        const remaining=p.groups.filter(g=>!r.isGroupPlaced(g));
        const g=remaining[(seed+j*7)%remaining.length];
        align(p,g);r.snapGroup(p,g,1e-6);
      }
      data[i<=32?'train':'hold'].push(choices(p,'seed-'+seed).row);
    }
    send({data});
  }
  function reset(p){
    current=p;seen=p.moves;last=null;feedback=null;auto=human=due=0;
    if(cfg.stage==='live')chain=false;
  }
  function target(p){
    const v=game.view,point=p.pieces[last?.piece]?.center;
    if(!point||!v)return [.5,.5];
    const axis=(x,size)=>Math.max(.04,Math.min(.96,(v[x]+v[size]/2+(point[x]-v.center[x])*v.scale)/Math.max(1,v[size]+2*v[x])));
    return [axis('x','width'),axis('y','height')];
  }
  function report(){
    const p=current;
    indicator.textContent=paused?'已暂停 · 空格继续':p.sphere?'球面模式 · 仅手动':mode==='manual'?'手动 · F2 交还':
      r.isPuzzleComplete(p)?'拼图完成！':mode==='locked'?'初始策略 · F3 解锁':chain?'连续协作 · N 停止':'拖动一组，我接下一组 · H 帮放 · N 连续';
    indicator.style.pointerEvents=paused?'auto':'none';
    indicator.style.boxShadow=paused?'0 0 0 200vmax #11233c99':'none';
    send({target:target(p),mode,paused,auto,human,last,feedback,complete:r.isPuzzleComplete(p),moves:p.moves,
      count:p.groups.filter(r.isGroupPlaced).reduce((n,a)=>n+a.pieces.length,0),
      total:p.pieces.length,groups:p.groups.length,rotation:p.allowRotation});
  }
  function place(player){
    const p=current;
    if(paused||p.sphere||r.isPuzzleComplete(p)||api.manual(game)||game.busy||game.hud?.panel||(!player&&mode==='manual'))return;
    const {groups,row}=choices(p,'live-'+p.moves);
    if(!groups.length)return;
    const w=mode==='locked'?cfg.base:cfg.weights;
    const scores=row.actions.map(a=>a.reduce((n,x,i)=>n+x*w[i],0));
    const ix=player?groups.length-1:scores.indexOf(Math.max(...scores));
    const g=groups[ix];
    last={id:g.id,piece:g.pieces[0],turn:row.actions[ix][0],ix};
    align(p,g);api.dropGroup(game,g);
    if(!r.isGroupPlaced(g))throw Error('game rejected drop');
    if(player){human++;feedback=null}else{auto++;feedback=mode==='playing'?row:null}
    seen=p.moves;due=player&&mode!=='manual'?performance.now()+620:0;
    report();
  }
  function control(op){
    if(op==='pause'||op==='resume'){
      if(op==='pause'&&api.manual(game))window.dispatchEvent(new Event('blur'));
      paused=op==='pause';
    }
    else if(op==='lock'||op==='takeover'){
      const m=op==='lock'?'locked':'manual';
      mode=mode===m?'playing':m;chain=false;due=0;feedback=null;
    }else if(!paused){
      if(op==='next'&&mode!=='manual'){chain=!chain;due=0}
      if(op==='help'||op==='player')place(op==='player');
    }
    report();
  }
  function tick(){
    if(game.busy||api.manual(game)||game.hud?.panel)return;
    const p=api.observe(game);
    if(p!==current){reset(p);report()}
    if(seen!==p.moves){
      seen=p.moves;human++;feedback=null;
      due=mode!=='manual'?performance.now()+620:0;report();
    }
    if(!paused&&(chain||due)&&performance.now()>=due&&!r.isPuzzleComplete(p)){
      place(false);
      if(chain)due=performance.now()+(cfg.stage==='live'?560:28);
    }
  }
  const wait=setInterval(()=>{
    if(document.body?.dataset.renderStatus==='failed')throw Error(document.querySelector('#load-status')?.textContent);
    if(!window.__desk||document.body?.dataset.renderStatus!=='ready')return;
    clearInterval(wait);
    ({game,rules:r}=window.__desk);
    if(cfg.stage==='sample')return sample();
    indicator=document.createElement('div');
    indicator.style.cssText='position:fixed;bottom:12px;left:50%;transform:translateX(-50%);border-radius:20px;background:#162942e6;color:white;font:14px Microsoft YaHei;padding:7px 20px;white-space:nowrap;z-index:50';
    document.body.append(indicator);
    window.petBoard=control;
    window.addEventListener('keydown',e=>{
      const op={KeyH:'help',KeyN:'next',KeyJ:'player',F2:'takeover',F3:'lock',Space:paused?'resume':'pause'}[e.code];
      if(op||paused){e.preventDefault();e.stopImmediatePropagation();if(op&&!e.repeat)control(op)}
    },true);
    for(const name of ['pointerdown','pointermove','pointerup','wheel'])window.addEventListener(name,e=>{if(paused)e.stopImmediatePropagation()},true);
    tick();setInterval(tick,cfg.stage==='live'?80:32);
  },40);
}
