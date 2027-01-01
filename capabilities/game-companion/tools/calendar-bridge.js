// Appended to the original bootstrap only in the companion build.
{
    let paused=false, manual=false, last='', serial=0, ready=false;
    const send=value=>window.ipc.postMessage(JSON.stringify(value));
    const state=()=>({targets:[...game.targets],pieces:game.pieces.map(p=>p.placed?p.occupiedKeys:[])});
    const report=()=>{
        if (!ready||game.drag) return;
        const board=state(), key=JSON.stringify(board);
        if(key!==last){
            last=key;
            const complete=board.pieces.every(p=>p.length>0)&&game.occupancy.size===game.board.length-game.targets.size;
            send({...board,complete,serial:++serial,renderer:game.snapshot().renderer});
        }
    };
    const badge=document.createElement('div');
    badge.style.cssText='position:fixed;left:50%;bottom:5px;transform:translateX(-50%);padding:6px 18px;background:#15273eee;color:white;font:14px Microsoft YaHei;border-radius:15px;white-space:nowrap;pointer-events:none;';
    document.body.append(badge);
    const message=t=>badge.textContent=t;
    const overlay=document.createElement('div');
    overlay.style.cssText='position:fixed;inset:0;background:#122339bb;color:white;place-items:center;font:22px Microsoft YaHei;display:none';
    overlay.textContent='已暂停 · 空格继续';
    document.body.append(overlay);
    const sync=game.sync.bind(game);
    game.sync=()=>{sync();report()};
    const timer=setInterval(()=>{
        if(document.body.dataset.renderStatus==='failed'){clearInterval(timer);send({error:document.getElementById('load-status').textContent});}
        if(document.body.dataset.renderStatus==='passed'){clearInterval(timer);ready=true;report();}
    },50);
    window.addEventListener('keydown',e=>{
        const op={F2:'takeover',F3:'lock',Space:paused?'resume':'pause',KeyH:'help',KeyN:'next',KeyJ:'player',KeyD:'practice'}[e.code];
        if(op||paused){e.preventDefault();e.stopImmediatePropagation();if(op&&!e.repeat)send({op});}
    },true);
    window.petBoard=(cmd)=>{
        if(cmd.text)message(cmd.text);
        if(cmd.op==='practice'&&ready&&!paused){last='';game.setDate(1,1,0);return}
        if(cmd.op==='mode'){
            paused=cmd.paused;manual=cmd.manual;
            if(paused)game.cancelDrag();
            overlay.style.display=paused?'grid':'none';
            return;
        }
        if(cmd.op!=='place'||paused||!ready||game.drag||cmd.serial!==serial||manual&&!cmd.player)return;
        const p=game.pieces[cmd.i];
        if(!p||p.placed)return;
        const before={...p};
        Object.assign(p,{rotation:cmd.rot,flipped:cmd.flip,pivotX:cmd.x,pivotY:cmd.y});
        game.snap(p);
        if(!p.placed){Object.assign(p,before);send({error:'原游戏拒绝吸附'});return;}
        game.selected=p;
        game.sync();
        game.save();
        message((cmd.player?'你':'搭档')+'放好了「'+p.definition.name+'」 · H 帮放一块   N 连续协作   J 玩家提示落子   F2 接管');
    };
}
