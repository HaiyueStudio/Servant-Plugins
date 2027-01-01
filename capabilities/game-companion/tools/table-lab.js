(function(root){
  function controller(api,g,w){
    const [[left,y],[right]]=api.poles,mid=(left+right)/2;
    const track=Horizon.track('y');
    let hold=0,index=-1,flips=0;
    function clear(){
      if(index>=0)api.toggle(g,index,false);
      index=-1;hold=0;
    }
    function step(s){
      const p=track(s.ball,s.time,w[1]/120);
      if(index>=0&&s.time>=hold)clear();
      if(s.phase!=='playing'||w[0]===0){clear();return}
      if(index<0&&p.vy<0&&p.y<=y+w[2]*3&&s.ball.y>y-60&&p.x>left-32&&p.x<right+32){
        index=p.x<mid?0:1;api.toggle(g,index,true);
        hold=s.time+.115;flips++;
      }
    }
    return {clear,step,count:()=>flips};
  }
  function trial(api,g,w,id){
    const side=id%2,t=Math.floor(id/2),x=api.poles[side][0]+(side?-1:1)*(55+(t*13)%38);
    const y=-155-(t*11)%29,v=-1-(t%11);
    api.reset(g);for(let k=0;k<32;k++)api.tick(g);api.drop(g,x,y,0,v);
    const pilot=controller(api,g,w);
    let peak=-450,low=0,score=0,returned=false;
    for(let i=0;i<72;i++){
      const s=api.read(g);score=s.score;
      if(s.phase!=='playing')break;
      low=Math.min(low,s.ball.y);
      if(low<-222)peak=Math.max(peak,s.ball.y);
      pilot.step(s);api.tick(g);
      if(low<-222&&peak>-140)returned=true;
    }
    pilot.clear();
    const balls=api.read(g).balls;
    peak=Math.round(peak);
    const reward=balls*100+Number(returned)*1000+Math.max(0,Math.floor((peak+350)/10));
    return {id,balls,peak,score,returned,cost:pilot.count(),reward};
  }
  function learn(api,g,old,signal){
    const first=!old[0],epoch=Math.floor(signal[0]/2),shift=epoch*120;
    const ids=(n,k)=>Array.from({length:n},(_,i)=>i+k);
    const a=ids(8,shift),b=ids(12,shift+40),guard=ids(4,96);
    for(let i=0;i<epoch;i++)guard.push(...ids(8,i*120),...ids(12,i*120+40));
    const cache=new Map();
    function run(w,id){
      const key=w.join()+':'+id;
      if(!cache.has(key))cache.set(key,trial(api,g,w,id));
      return cache.get(key);
    }
    const candidates=first?[[1,0,12]]:[3,5,7,9,11].flatMap(k=>[-4,0,4].map(j=>[2,k,j]));
    if(!first&&signal[1]>0&&signal[1]<=12&&!(signal[1]%2)){
      for(const height of [-4,0,4])candidates.push([2,signal[1],height]);
    }
    const choices=Horizon.compare(candidates,run,a);
    const w=choices[0].weights;
    const pair=group=>group.map(id=>({before:run(old,id),after:run(w,id)}));
    const train=pair(a),hold=pair(b),memory=pair(guard);
    const sum=(rs,k)=>rs.reduce((s,row)=>s+row[k].reward,0);
    const wins=hold.filter(x=>x.after.reward>x.before.reward).length;
    const regressions=[...train,...hold,...memory].filter(({before:x,after:y})=>y.balls<x.balls||x.returned&&!y.returned).length;
    const score={program:{weights:w},tried:candidates.length,train:8,hold:12,before:sum(train,'before'),after:sum(train,'after'),
      held_before:sum(hold,'before'),held_after:sum(hold,'after'),regressions};
    score.passed=!regressions&&wins>=3&&score.after>score.before&&score.held_after>score.held_before;
    const rows=rs=>rs.map(({before:x,after:y})=>({key:'drop-'+x.id,actions:[[1,x.peak,x.id],[2,y.peak,y.id],[0,0,0]],reward:[x.reward,y.reward,0]}));
    return {data:{features:['actuator','lead','height'],train:rows(train),hold:rows(hold)},calibration:{stage:'table',old,epoch,train,hold,guard:memory,choices,score,wins}};
  }
  root.TableLab={learn,controller};
})(globalThis);
