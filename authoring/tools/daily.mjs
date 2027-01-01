// Shared HYA clips. Each role uses the same cell order on its runtime pages.
import assert from 'node:assert/strict';
import {mkdirSync} from 'node:fs';
import {clip} from './clip.mjs';
const out='assets/daily';
if (!process.argv.includes('--check')) mkdirSync(out,{recursive:true});
// Bake shape-preserving cubic motion into the native HYA linear track.
// Zero velocity at reversals keeps the contact and apex keys exact. At a
// pass-through key, share one slope across segments, even with unequal spacing.
function inbetweens(keys) {
  const slopes=keys.slice(1).map(([x,y],i)=>(y-keys[i][1])/(x-keys[i][0]));
  const tangent=keys.map((_,i)=>{
    const a=slopes[i-1], b=slopes[i];
    return a*b>0 ? 2*a*b/(a+b) : 0;
  });
  const out=[];
  for(let i=0;i<slopes.length;i++) {
    const [start,y]=keys[i], [end,z]=keys[i+1], span=end-start;
    for(let f=start;f<end;f++) {
      const t=(f-start)/span, u=1-t;
      const v=y+(z-y)*t*t*(1+2*u)+span*t*u*(u*tangent[i]-t*tangent[i+1]);
      assert(v>=Math.min(y,z) && v<=Math.max(y,z), 'Overshoot on the shoe line');
      out.push([f,v]);
    }
  }
  return [...out,keys.at(-1)];
}
function action(name,frames,images,offsets,kind='hold'){
  const seconds=keys=>keys.map(([f,x])=>[f/24,x]);
  const motion=inbetweens(offsets);
  assert.equal(motion.length,frames+1);
  for(const [frame,y] of offsets) assert.equal(motion[frame][1],y);
  if(kind==='loop') {
    assert.equal(motion[0][1],motion.at(-1)[1]);
    assert.equal(images[0][1],images.at(-1)[1]);
  }
  clip(name,frames/24,kind,seconds(images),seconds(motion),'daily','atlas.png',512,out);
}
// Page A: chin, concentrate, yawn, sleep, grin, blush.
action('think',108,[[0,0],[19,1],[38,0],[82,1],[91,0]],
  [[0,3],[15,1],[23,8],[34,8],[44,0],[70,3],[86,6],[96,1],[108,3]],'loop');
action('sleep',432,[[0,2],[32,3],[399,2],[420,3]],
  [[0,4],[13,-3],[28,5],[39,13],[72,8],[104,13],[136,8],[168,13],[200,8],[232,13],[264,8],[296,13],[328,8],[360,13],[391,8],[407,1],[432,5]]);
action('pat',48,[[0,5],[4,4],[17,5],[20,4],[35,5]],
  [[0,5],[3,11],[7,-4],[12,6],[17,3],[22,-3],[28,6],[33,3],[41,8],[48,5]]);
// Page B: ready, toss, catch, bite, chew, satisfied.
action('play',108,[[0,0],[11,1],[22,2],[29,0],[42,1],[56,2],[65,0],[75,1],[88,2],[95,0]],
  [[0,5],[8,12],[12,-3],[16,-5],[21,2],[24,10],[29,5],[38,13],[44,-4],[48,-5],[55,4],[58,10],[66,5],[71,12],[76,-4],[81,-5],[87,3],[90,10],[99,4],[108,5]]);
action('eat',130,[[0,3],[15,4],[42,3],[54,4],[77,3],[87,4],[108,5]],
  [[0,5],[10,1],[15,8],[21,4],[26,8],[31,4],[36,8],[44,1],[49,2],[54,8],[60,4],[65,8],[70,4],[78,1],[87,8],[93,4],[99,8],[104,4],[110,0],[120,8],[130,5]]);
// Each runtime game page combines the role's original and in-between rows.
// Grip, lift, lean into the turn, then relax. Save the happy blink for beat two.
action('controller',72,[
  [0,0],[6,3],[9,4],[12,5],[15,2],[19,5],[21,4],[23,3],[26,0],
  [28,3],[30,4],[33,1],[40,4],[43,3],[46,0],
  [49,3],[51,4],[54,5],[57,2],[60,5],[63,4],[66,3],[69,0]],
  [[0,5],[9,7],[14,1],[19,4],[23,8],[30,2],[36,6],[40,2],[46,7],[52,1],[60,6],[67,3],[72,5]],'loop');

// Neutral, airborne cheer, thumbs up / crouch, lift, small thumb.
// Bend on contact, lift the arms, tuck the feet, then reverse for landing.
action('win',66,[
  [0,0],[3,3],[6,4],[8,1],[18,4],[21,3],
  [25,4],[28,1],[37,4],[40,3],
  [43,4],[46,1],[54,4],[57,3],[61,0]],
  [[0,0],[4,9],[6,0],[8,-18],[11,-30],[13,-32],[15,-30],[18,-18],[20,0],[22,9],[25,4],[26,0],
   [29,-19],[32,-25],[34,-24],[37,-13],[39,0],[41,8],[44,0],[47,-13],[50,-18],[53,-13],[56,0],[58,6],[62,-1],[66,0]]);
action('praise',66,[[0,0],[4,5],[8,2],[56,5],[61,0]],
  [[0,0],[4,7],[6,0],[9,-12],[13,-3],[17,3],[21,0],[26,-5],[31,2],[37,-3],[44,1],[52,-3],[59,0],[62,5],[66,0]]);

// Open once, then repeat frames 12..191. Match y and cell at the seam.
// The seated thinking pose keeps the same laptop and feet on screen.
const strokes=[[0,0],[10,1]];
const taps=[[0,8],[5,1],[10,5],[12,4]];
function burst(from,to){
  for(let f=from,n=0;f<to;f+=6,n++){
    strokes.push([f,n%2?4:3],[f+3,1]);
    taps.push([f,2+(n%2)],[f+3,5]);
  }
}
burst(14,62);
strokes.push([63,5],[89,1]);
taps.push([63,4],[72,0],[83,3],[89,5]);
burst(92,146);
strokes.push([147,2],[156,1]);
taps.push([147,2],[151,1],[156,5]);
burst(158,188);
taps.push([192,4]);
action('typing',192,strokes,taps);

// Spider: locomotion, hands down/up, airborne release, applause and a slouch.
// The runtime maps the local HYA frame ids to the selected actor's 4x2 bank.
action('run',8,[[0,0],[2,1],[4,0],[6,1],[8,0]],[[0,4],[2,-12],[4,4],[6,-12],[8,4]],'loop');
action('lift',5,[[0,2],[3,3]],[[0,4],[2,14],[5,-5]]);
action('carry',8,[[0,3],[2,4],[4,3],[6,4],[8,3]],[[0,2],[2,-6],[4,2],[6,-6],[8,2]],'loop');
action('toss',8,[[0,3],[2,4],[6,2]],[[0,6],[3,-22],[7,6],[8,3]]);
action('clap',27,[[0,0],[3,1],[7,0],[10,1],[14,0],[17,1],[20,0],[23,1]],[[0,3],[3,-14],[7,4],[10,-14],[14,3],[17,-14],[20,4],[23,-14],[27,3]]);
action('sad',60,[[0,2],[10,3]],[[0,0],[10,16],[24,12],[38,16],[46,13],[60,16]]);
