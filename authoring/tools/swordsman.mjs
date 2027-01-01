// Original 96px pixel character, drawn at each pose. No resampled source artwork.
// node --conditions=import tools/swordsman.mjs ../../Engine
import {grid,png} from './sprite-grid.mjs';
import {clip} from './clip.mjs';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
const root='../avatars/swordsman/content';mkdirSync(root,{recursive:true});
const ink=0x171831,deep=0x29294a,navy=0x394571,blue=0x576a98,steel=0x8ba4c4,silver=0xcbdff0,white=0xfff9e4,
 skin=0xffd39e,skin2=0xd68972,skin3=0x994c50,red=0xcc304c,scarlet=0xff584b,wine=0x842344,maroon=0x471d3c,
 gold=0xf4af47,light=0xffeb8c,ochre=0xa55732,teal=0x2396a8,ice=0x66f1eb;
function knight(kind,k){
 const pixels=Array(96*96);
 const dot=(x,y,c)=>{x=Math.round(x);y=Math.round(y);if(x>=0&&x<96&&y>=0&&y<96)pixels[96*y+x]=c};
 function box(x,y,w,h,c){for(let j=0;j<h;j++)for(let i=0;i<w;i++)dot(x+i,y+j,c)}
 function line(x,y,u,v,c,r=0){let n=Math.max(1,Math.abs(x-u),Math.abs(y-v));for(let j=0;j<=n;j++)box(x+(u-x)*j/n-r,y+(v-y)*j/n-r,2*r+1,2*r+1,c)}
 function poly(c,...p){
   for(let y=0;y<96;y++){
    const xs=[];
    for(let i=0,j=p.length-2;i<p.length;j=i,i+=2){
      if((p[i+1]>y)!=(p[j+1]>y))xs.push(p[i]+(y-p[i+1])*(p[j]-p[i])/(p[j+1]-p[i+1]));
    }
    xs.sort((a,b)=>a-b);
    for(let i=0;i<xs.length;i+=2)for(let x=Math.ceil(xs[i]);x<=xs[i+1];x++)dot(x,y,c);
   }
 }
 const shape=(c,...p)=>{for(let j=0;j<p.length;j+=2)line(p[j],p[j+1],p[(j+2)%p.length],p[(j+3)%p.length],ink,1);poly(c,...p)};
 function star(x,y,c,r){line(x-r,y,x+r,y,c);line(x,y-r-1,x,y+r+1,c);box(x-1,y-1,3,3,c);dot(x,y,white)}
 const up=[0,1,2,2,1,0][k],swing=[0,2,3,0,-2,-3][k];
 const run=kind==='run',bow=kind==='sleep',busy=['controller','typing','eat','carry'].includes(kind);
 const raise=kind==='celebrate',wave=kind==='wave',praise=kind==='praise',pat=kind==='pat',think=kind==='think',sad=kind==='sad',happy=raise||pat||praise;
 const b=(run?[0,-3,-1,0,-3,-1][k]:up)+(bow?5:0),h=b+(pat||sad||think?2:0);
 // split tails of the crimson traveling cloak
 shape(maroon,34,47+b,61,51+b,66+swing,80,55,77,43,83,22+swing,80,29,65);
 poly(wine,32,53+b,55,57,30+swing,77,24+swing,78);
 poly(red,32,53+b,39,55,30+swing,69,25+swing,75);
 const z=39+swing;
 shape(wine,38,49+b,28,46+b,16,z,6,z-7,10,z+4,5,z+7,18,z+10,30,56+b,40,57+b);
 poly(scarlet,35,49+b,23,z+5,12,z,8,z-4,13,z+4,26,51+b);
 line(14,z+7,22,z+8,red);
 shape(red,32,52+b,23,54+b,12,62-swing,6,61-swing,12,68-swing,21,64,36,57+b);
 line(14,63-swing,24,56+b,scarlet);
 // boots, greaves, stance
 for(const s of [-1,1]){
   const x=46+s*9+(run?s*swing*2:0), y=90-(run?Math.max(0,s*[0,4,7,0,-4,-7][k]):0);
   line(46+s*7,69+b,x,y-6,ink,5);line(46+s*7,69+b,x,y-6,navy,3);
   shape(deep,x-5,y-8,x+4,y-8,x+5,y-5,x+8,y-3,x+8,y,x-5,y);
   box(x-3,y-2,10,2,navy);box(x+2,y-4,4,2,blue);
   shape(steel,x-5,y-14,x+5,y-14,x+4,y-8,x-3,y-6);
   box(x-3,y-13,5,4,blue);box(x+1,y-13,3,3,silver);
   line(x-4,y-13,x+5,y-13,gold);
 }
 // navy tunic, layered metal plates and belt
 shape(navy,34,50+b,56,48+b,61,71+b,47,76+b,44,70+b,39,76+b,29,73+b);
 poly(deep,34,57+b,44,63+b,38,75+b,30,72+b);
 line(31,72+b,39,74+b,ochre);line(49,74+b,60,70+b,gold);
 shape(blue,36,50+b,57,50+b,56,60+b,48,64+b,36,60+b);
 poly(steel,38,53+b,56,51+b,54,60+b,47,62+b);
 poly(silver,48,54+b,56,53+b,53,59+b,48,61+b);
 line(48,56+b,48,60+b,white);
 box(34,63+b,24,5,ink);box(35,64+b,21,2,ochre);box(45,63+b,7,5,gold);box(47,64+b,3,3,deep);
 // limbs behind scarf
 function hand(x,y){
   box(x-4,y-4,9,9,ink);box(x-3,y-3,7,6,blue);box(x-2,y-3,5,3,silver);box(x+1,y,3,2,steel);
 }
 function arm(s,x,y){const ox=46+s*13;
   line(ox,55+b,x,y,ink,4);line(ox,55+b,x,y,navy,3);
   shape(blue,ox-6,55+b,ox-3,51+b,ox+3,51+b,ox+6,57+b,ox+1,60+b,ox-6,58+b);
   line(ox-4,55+b,ox+3,53+b,silver,1);line(ox-5,58+b,ox+3,59+b,gold);
   hand(x,y)
 }
 const x1=busy?37:run?29+swing:29,y1=busy?65+b:run?59+b+swing:67+b;
 arm(-1,x1,y1);
 const x2=busy?60:think?52:wave||praise?73:raise?67:64;
 const y2=busy?66+b:think?51+b:wave?42+swing:praise?52-up:raise?44-up:66+b;
 arm(1,x2,y2);
 // head, ears, neck wrap
 shape(wine,31,44+h,60,43+h,59,52+b,45,57+b,30,52+b);
 poly(red,31,47+h,60,46+h,55,51+b,42,54+b,31,50+b);
 line(33,49+h,43,52+h,scarlet);line(43,52+h,55,49+h,scarlet);
 box(32,50+b,6,6,ink);box(33,51+b,4,4,gold);box(34,51+b,2,2,white);
 function hair(c,...p){shape(c,...p.map((v,i)=>v+(i%2?h:0)))}
 function fill(c,...p){poly(c,...p.map((v,i)=>v+(i%2?h:0)))}
 hair(blue,24,25,30,16,61,14,69,24,67,35,71,42,65,41,63,49,56,43,35,49,31,43,24,46,26,39,20,40);
 hair(skin2,28,29,42,21,64,23,64,39,60,45,52,48,42,48,33,44,30,39,27,39,25,34);
 fill(skin,33,30,54,24,63,29,63,40,58,45,51,47,43,47,36,43);
 fill(white,42,32,58,29,60,40,52,44,44,43);
 for(const x of [40,57]){
   box(x-2,41+h,6,2,0xf39a81);dot(x,41+h,0xffb99c);
   if(happy||bow||k===5&&kind==='idle'){
     line(x-3,37+h,x,35+h,ink,1);line(x,35+h,x+3,37+h,ink,1);
     if(bow)box(x-3,36+h,7,2,ink);
   }else{
     box(x-3,33+h,7,7,ink);box(x-2,36+h,5,4,teal);box(x-2,38+h,4,2,ice);
     box(x-2,33+h,2,3,white);line(x-4,32+h,x+3,33+h,ink);
   }
 }
 if(happy){box(47,41+h,6,3,skin3);box(48,43+h,4,2,scarlet)}
 else line(48,43+h,51,43+h,skin3);
 // swept silver bangs with sharp indigo shadow planes
 hair(steel,23,34,25,26,19,28,27,19,21,18,32,13,36,8,45,9,51,4,50,10,61,9,59,13,67,17,72,26,67,25,69,35,63,31,58,23,59,29,54,27,52,34,44,25,38,31,39,26,34,32,33,41,28,35,27,29);
 fill(silver,25,24,32,17,26,18,40,12,47,12,49,8,49,14,57,11,56,15,64,17,68,24,57,20,57,26,49,21,51,30,44,21,37,27,40,21,31,29,31,36,27,29,31,22);
 fill(white,29,20,40,12,47,13,38,16,36,20,35,17);
 fill(white,43,16,52,14,60,17,54,17,55,20,49,17,46,20);
 fill(blue,35,29,42,21,39,28,36,28,34,35);
 line(30,29+h,33,23+h,white);line(61,20+h,64,22+h,white);
 box(24,28+h,4,9,ink);box(25,28+h,3,7,gold);box(26,28+h,2,4,light);dot(26,37+h,ice);
 if(!busy&&!wave&&!praise&&!pat&&!think&&!bow&&!sad){
   // cut crystal blade, diamond guard and pommel
   const dx=raise?8+swing:26,dy=raise?-36:-25-up;
   const X=x2+dx,Y=y2+dy;
   const ax=x2+Math.round(dx*.22),ay=y2+Math.round(dy*.22);
   line(x2-3,y2+4,ax,ay,ink,2);line(x2-3,y2+4,ax,ay,ochre,1);
   shape(teal,ax-3,ay-2,X,Y,ax+3,ay+2);
   poly(ice,ax-3,ay-2,X,Y,ax,ay);line(ax-2,ay-2,X,Y,white);
   line(ax-5,ay-3,ax+5,ay+3,ink,2);line(ax-5,ay-3,ax+5,ay+3,gold,1);
   box(ax-1,ay-1,3,3,light);hand(x2,y2);
   if(k===1||k===4)star(X-2,Y+2,ice,2);
 }else if(wave||praise){
   hand(x2,y2);box(x2-2,y2-8,4,6,ink);box(x2-1,y2-7,2,5,silver);
   if(wave){box(x2+2,y2-7,3,5,ink);box(x2+3,y2-6,1,4,white)}
   star(81,y2-8,light,2);
 }else if(think){hand(51,48+b);star(78,23+up,ice,2);box(73,30+up,3,3,white)}
 if(kind==='controller'){
   shape(deep,34,62+b,60,62+b,65,73+b,59,73+b,55,69+b,41,69+b,36,74+b,30,73+b);
   box(38,63+b,3,6,silver);box(36,65+b,7,2,silver);box(55,65+b,3,3,scarlet);box(59,63+b,2,2,ice);
   hand(32,70+b-(k%2));hand(64,69+b+(k%2));
 }
 if(kind==='typing'){
   hand(36,67+(k%2)*2);hand(59,69-(k%2)*2);
   box(26,71,45,4,ink);box(28,72,41,2,steel);
   const top=k===0?68:54;
   shape(navy,38,top,73,top,68,72,34,72);
   line(38,top,72,top,steel);if(k>0)star(54,62,ice,3);
 }
 if(kind==='eat'){shape(white,35,60+b,45,49+b,52,49+b,60,61+b,56,65+b,38,65+b);box(44,58+b,8,8,deep)}
 if(kind==='play'){const y=40-up*9;box(69,y,11,11,ink);box(70,y+1,9,9,gold);star(73,y+3,light,2)}
 if(bow){for(let i=0;i<2;i++){let x=72+i*7,y=28-i*10-up;box(x,y,6,2,white);line(x+5,y,x,y+6,white);box(x,y+6,6,2,white)}}
 if(happy){star(14,23+up,light,2+k%2);star(80,30-up*3,ice,2);if(pat){box(73,11-up,4,4,red);box(79,11-up,4,4,red);poly(scarlet,73,14-up,82,14-up,78,20-up)}}
 if(sad){line(41,40+h,42,45+h,ice,1);line(57,40+h,56,44+h,ice,1)}
 return pixels;
}
const manifest={avatar_format:1,id:'haiyue.swordsman',version:JSON.parse(readFileSync(root+'/../package.json','utf8')).version,name:'凛 · 像素剑士',author:'Haiyue',license:'personal-preview',profile:'hya1-v3-sprite-512',anchors:{head:[.5,.265],feet:[.5,.92]},pages:{},clips:{}};
for(const key of ['idle','wave','think','pat','typing','controller','celebrate','praise','sleep','eat','play','run','sad','carry']){
 const image=key+'.png',binding='frost';
 // idle and wave share one page. Alternate the glove and cape during the wave.
 if(key!=='wave'){
   grid(root+'/'+image,i=>knight(key==='idle'&&i>=3?'wave':key,i===2&&key==='idle'?5:i));
   manifest.pages[key]={image,binding};
 }
 const page=key==='wave'?'idle':key;
 const frames=({idle:96,wave:36,think:64,typing:64,celebrate:48,sleep:144,run:16})[key]??48;
 const seq=key==='idle'?[0,0,1,1,1,0,0,1,1,1,2,0,0,0,1,0]:key==='wave'?[0,3,4,5,4,3,4,5,4,3,0]:key==='typing'?[0,1,2,3,4,5,2,3,4,5]:[0,1,2,3,4,5,0];
 const steps=seq.map((v,i)=>[Math.floor(i*frames/seq.length)/24,v]);
 const motion=Array.from({length:frames+1},(_,i)=>[i/24,key==='celebrate'?-32*Math.sin(Math.PI*i/frames)**4:Math.round(2*Math.sin(2*Math.PI*i/frames))]);
 clip(key,frames/24,['idle','think','controller','run','carry'].includes(key)?'loop':'hold',steps,motion,binding,page+'.png',512,root);
 manifest.clips[key]={page,file:key+'.hya'};
}
for(const [name,key] of Object.entries({lift:'carry',tap:'wave',toss:'wave',clap:'praise',ready:'idle',blast:'sad',ponder:'think'}))manifest.clips[name]=manifest.clips[key];
writeFileSync(root+'/avatar.json',JSON.stringify(manifest,null,2)+'\n');
mkdirSync('evidence',{recursive:true});
const views=['idle','wave','pat','controller','typing','celebrate'].map(k=>knight(k,3));
png('evidence/swordsman.png',6*192,192,(x,y)=>views[Math.floor(x/192)][Math.floor(y/2)*96+Math.floor(x%192/2)]??0xe4eef7);
