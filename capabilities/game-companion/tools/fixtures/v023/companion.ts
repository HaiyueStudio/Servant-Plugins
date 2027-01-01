import type { Category,Team,Companion,Impact } from './Adapter';
import type { Policy } from './Adapter';
import type { Direction, GameState, Input, Tank, canMove, stepGame } from '../../../../Games/games/tank-battle/rules/rules';

export type Tactic = 'guard' | 'press';
export interface Drill { stage: number; enemies: number; seed: number }
export interface Squad { tactic: Tactic; drill?: Drill }
export function parseSquad(query: URLSearchParams): Squad | null {
  const tactic = query.get('buddy');
  if (tactic !== 'guard' && tactic !== 'press') return null;
  if (!query.has('drill')) return { tactic };
  const match = /^([1-5])-([1-9]|1[0-9]|2[0-4])-([0-9]{1,6})$/.exec(query.get('drill') ?? '');
  if (!match) return null;
  return { tactic, drill: { stage: Number(match[1]), enemies: Number(match[2]), seed: Number(match[3]) } };
}

type Point = { x: number; y: number };
type Node = Point & { steps: number; first: Point | null };
const dirs = [0, 1, 2, 3] as const;
const dx = [0, 1, 0, -1] as const, dy = [-1, 0, 1, 0] as const;
const distance = (a: Point, b: Point) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y);
const idle = (): Input => ({ direction: null, fire: false });

// Never aim through the base or its protective ring, even if the target moves after firing.
export function safeRay(p: Point, d: Direction): boolean {
  if (d === 0) return p.y < 344 || Math.abs(p.x - 208) > 36;
  if (d === 2) return Math.abs(p.x - 208) > 36;
  return p.y < 344 || (d === 1 ? p.x > 244 : p.x < 172);
}
function aim(s: GameState, p: Point, t: Point): Direction | null {
  const d = Math.abs(t.x - p.x) < 11 ? (t.y > p.y ? 2 : 0)
    : Math.abs(t.y - p.y) < 11 ? (t.x > p.x ? 1 : 3) : null;
  if (d === null || !safeRay(p, d)) return null;
  for (let k = 16; k < distance(t, p) - 12; k += 8) {
    const col = Math.floor((p.x + dx[d] * k) / 16), row = Math.floor((p.y + dy[d] * k) / 16);
    if (s.tiles[row * 26 + col] === 'steel') return null;
  }
  return d;
}

// Estimate the cross-axis position at bullet arrival, bounded by the
// visible terrain. A flank runner can cross an entire lane during a long shot.
function intercept(s:GameState,p:Point,t:Tank,level:number):Direction|null{
  const ax=Math.abs(t.x-p.x),ay=Math.abs(t.y-p.y);
  const d:Direction=ax>ay?(t.x>p.x?1:3):(t.y>p.y?2:0);
  if(!t.moving || t.direction%2===d%2 || s.freeze)return aim(s,p,t);
  const speed=({runner:92,gunner:62,scout:56,heavy:42,player:88}[t.kind]+2*s.stage)/60;
  const ticks=Math.max(0,Math.max(ax,ay)-26)/(level?5:220/60);
  const delta=ticks*speed;
  const target={x:t.x+dx[t.direction]*delta,y:t.y+dy[t.direction]*delta};
  return aim(s,p,target);
}

// A bounded breadth-first search on the simulation's 16px grid. A waypoint is
// cached across ticks; no browser events, random draws or changes to game state.
export type Support = 'base'|'rescue'|'cover'|'lead';
/** Team roles are complementary. No human input history is needed until an
 * active style has been identified. Explicit orders bypass this layer. */
export function supportRole(s:GameState,style:Tactic):Support|undefined {
  const ally=s.tanks.find(t=>t.player===1&&t.hp>0);
  if(!ally)return;
  if(s.tanks.some(t=>!t.player&&(t.y>304||distance(t,{x:208,y:400})<126)))return 'base';
  if(s.tanks.some(t=>!t.player&&distance(t,ally)<102))return 'rescue';
  return style==='press'?'cover':'lead';
}
export const lane=(x:number):Category=>x<164?0:x>252?2:1;
function protectLastLife(s:GameState){
  return s.players[0]!.lives===1 && s.tanks.some(t=>t.player===1&&t.y>=272);
}
export class Coordination {
  private lastTick=-1;
  private lastAction:Category|undefined;
  private changed=0;
  private lastStage=0;
  reset(){
    this.lastAction=undefined;
    this.lastTick=-1;
  }
  record(s:GameState, human:Tank, input:Input, team:Team){
    if(this.lastStage!==s.stage || s.tick<=this.lastTick || s.tick-this.lastTick>120){
      this.reset();team.resetSequence();
    }
    this.lastStage=s.stage;
    this.lastTick=s.tick;
    const action:Category=input.fire?2:input.direction===0?0:1;
    const changed=this.lastAction!==action;
    team.event(lane(human.x),action,changed&&this.lastAction!==undefined?(s.tick-this.changed)*1000/60:undefined);
    if(changed)this.changed=s.tick;
    this.lastAction=action;
  }
  role(s:GameState,style:Tactic,team:Team):Support|undefined{
    const danger=supportRole(s,style);
    if(!danger || danger==='rescue' || danger==='base')return danger;
    const push=style==='press';
    // Allow an early cover move when the next input is likely to be a shot.
    const anticipate=this.lastAction!==undefined && team.next()===2 && team.cadence>0 &&
      Math.abs(s.tick-this.changed-team.cadence*.06)<=9;
    // Preserve the central screen while the owner is in the rear third.
    const rear=s.tanks.some(t=>t.player===1&&t.y>=272);
    const cover=team.cover(push,push||anticipate||rear);
    // A learned raid is safe only while the human keeps a route back.
    const overextended=push && !cover && s.tanks.some(t=>t.player===1&&t.y<272);
    return cover||overextended||protectLastLife(s)?'cover':'lead';
  }
}
export class Wingman {
  // Standalone policy synthesis and explicit orders keep their calibrated
  // movement model. Only the adaptive teammate and its rival lead targets.
  private readonly adaptive:boolean;
  constructor(adaptive=false){this.adaptive=adaptive;}
  private role:Support|undefined;
  private target: Point | null = null;
  private until = -1;
  reset(): void { this.target = null; this.until = -1; }

  decide(s: GameState, tactic: Tactic, passable: typeof canMove, policy?: Policy, support?: Support, predictedLane?: number): Input {
    const me = s.tanks.find(t => t.player === 2);
    if (!me || s.mode !== 2 || s.phase !== 'playing') return idle();
    const adaptive = this.adaptive || support !== undefined;
    const base = { x: 208, y: 400 };
    // Leaves choose among defend, pursue, intercept and resupply. Safety always has priority.
    if(this.role!==support){this.reset();this.role=support;}
    const ally=s.tanks.find(t=>t.player===1);
    const custom = policy?.([tactic === 'guard', s.tanks.some(t => !t.player && t.y > 225),
      s.pickups.length > 0, me.y < 208]) ?? (tactic === 'guard' ? 0 : 1);
    const mode=support==='cover'||support==='base'?0:support==='rescue'?2:support==='lead'?1:custom;
    const rank = (t: Tank) => support==='base'?distance(t,base)*4+distance(t,me):support==='rescue' && ally ? distance(t,ally)*3+distance(t,me) : distance(t, me) + distance(t, base) * (mode === 0 ? 2 : mode === 2 ? 1 : 0.3);
    const foes = s.tanks.filter(t => !t.player).sort((a, b) => rank(a) - rank(b) || a.id - b.id);
    const can = (d: Direction) => passable(s, me, me.x + dx[d] * 3, me.y + dy[d] * 3);
    // A shot can cancel a head-on shell, keeping the lane covered. A shot
    // already in flight cannot be spent twice. At point blank range evade.
    const loaded=adaptive && me.cooldown<=1 && s.bullets.filter(b=>b.owner===me.id).length<(me.level>=2?2:1);
    if (!me.shield) for (const b of s.bullets) {
      if (b.player || distance(b, me) > 96) continue;
      const x = me.x - b.x, y = me.y - b.y;
      if (x * dx[b.direction] + y * dy[b.direction] <= 0 || Math.abs(x * dy[b.direction] - y * dx[b.direction]) >= 16) continue;
      const across=x*dy[b.direction]-y*dx[b.direction];
      const counter=dirs[(b.direction+2)%4]!;
      if(loaded && Math.abs(across)<5 && distance(b,me)>19 && safeRay(me,counter)){
        this.reset();return {direction:me.direction===counter?null:counter,fire:true};
      }
      const dodge = dirs.filter(d => d % 2 !== b.direction % 2 && can(d))
        .sort((a,c)=>adaptive?across*((dx[c]-dx[a])*dy[b.direction]-(dy[c]-dy[a])*dx[b.direction]):0)[0];
      if (dodge !== undefined) { this.reset(); return { direction: dodge, fire: false }; }
    }
    for (const foe of foes) {
      const d = adaptive?intercept(s,me,foe,me.level):aim(s,me,foe);
      if (d === null) continue;
      this.reset();
      return { direction: me.direction === d ? null : d, fire: true };
    }
    if (s.tick >= this.until || (this.target && distance(me, this.target) < 2)) {
      this.until = s.tick + 14;
      const start = { x: Math.round(me.x / 16) * 16, y: Math.round(me.y / 16) * 16 };
      const queue: Node[] = [{ ...start, steps: 0, first: null }];
      const seen = new Set([start.y * 416 + start.x]);
      const goal = foes[0] ?? { x: 272, y: mode === 0 ? 320 : 208 };
      // Cover the approach opposite the player. Keep a free corridor for 1P.
      const otherSide=predictedLane===0?288:predictedLane===2?128:ally&&ally.x<208?288:128;
      const flank=ally && support==='cover'?{x:otherSide,y:288}:undefined;
      // Keep a moving screen between the attackers and the base. Scoring
      // a firing line takes priority over staying on a fixed flank.
      const holdingLine=flank && foes.length?{x:Math.max(48,Math.min(368,goal.x)),y:288}:flank;
      let best = Infinity;
      this.target = null;
      for (let i = 0; i < queue.length; i++) {
        const p = queue[i]!;
        const line=foes[0] && (adaptive?intercept(s,p,foes[0],me.level):aim(s,p,foes[0]))!==null;
        const score = p.steps * (adaptive?3:8) + distance(p, goal) * (adaptive ? 0.65 : 0.55)
          + (holdingLine && flank ? distance(p,holdingLine)*3 + distance(p,flank)*0.46 : 0)
          + (support && ally ? Math.max(0,64-distance(p,ally))*3 : 0)
          + (mode === 0 ? Math.max(0, distance(p, base) - 168) * (adaptive ? 0.75 : 1.8) : 0)
          - (line ? (adaptive?470:mode===2?390:220) : 0)
          - (s.pickups.some(item => distance(item, p) < 20) ? (adaptive?(mode===3?330:185):(mode===3?240:64)) : 0);
        if (score < best) { best = score; this.target = p.first; }
        for (const d of dirs) {
          const x = p.x + dx[d] * 16, y = p.y + dy[d] * 16;
          const key = y * 416 + x;
          if (seen.has(key)) continue;
          seen.add(key);
          if (passable(s, me, x, y)) queue.push({ x, y, steps: p.steps + 1, first: p.first ?? { x, y } });
        }
      }
    }
    if (!this.target) {
      if(!adaptive)return idle();
      // Open a safe firing corridor through destructible obstacles.
      const d=dirs.find(d=>safeRay(me,d) && s.tiles[Math.floor((me.y+dy[d]*20)/16)*26+Math.floor((me.x+dx[d]*20)/16)]==='brick');
      return d===undefined?idle():{direction:me.direction===d?null:d,fire:true};
    }
    const x = this.target.x - me.x, y = this.target.y - me.y;
    const d: Direction = Math.abs(x) > Math.abs(y) ? (x > 0 ? 1 : 3) : (y > 0 ? 2 : 0);
    if (!can(d)) { this.reset(); return idle(); }
    return { direction: d, fire: false };
  }
}

// Passive and alternative policies each run at most one extra step per
// real tick, never sample future controls or alter the real game's PRNG.
const emptyImpact=():Impact=>({helped:0,neutral:0,hurt:0,bases:0,lives:0,kills:0});
const win=(s:GameState)=>Number(s.phase==='cleared'||s.phase==='victory');
export function difference(a:GameState,b:GameState){
  const bases=Number(a.baseAlive)-Number(b.baseAlive);
  const lives=a.players[0]!.lives-b.players[0]!.lives;
  const kills=a.killed-b.killed;
  const cost=a.players[1]!.lives-b.players[1]!.lives;
  const score=12*(win(a)-win(b))+10*bases+5*lives+2*cost+Math.max(-3,Math.min(3,kills));
  return {bases,lives,kills,score};
}
export class Credit {
  impact=emptyImpact();
  private shadow:GameState|undefined;
  private rival:{state:GameState;bot:Wingman;style:Tactic;cover:boolean;move:Input}|undefined;
  private samples=0;
  private readonly counts=[0,0,0,0];
  // Discounted eligibility for the last few seconds of discretionary tactics.
  private readonly trace=[0,0,0,0];
  reset(){
    this.shadow=undefined;this.rival=undefined;this.trace.fill(0);
  }
  begin(s:GameState,role:Support|undefined,style:Tactic,passable?:typeof canMove,predicted?:number){
    if(s.phase!=='playing'){this.reset();return;}
    if(this.shadow && (this.shadow.stage!==s.stage || this.shadow.tick!==s.tick))this.reset();
    if(!this.shadow){
      if(!role || !s.tanks.some(t=>t.player===2)){
        // A terminal transition may happen between windows during a respawn.
        for(let i=0;i<4;i++)this.trace[i]=this.trace[i]!*Math.pow(.56,1/90);
        return;
      }
      this.shadow=structuredClone(s);
      // Explore an alternative *off the live board*. Its outcome can supply
      // evidence for the less played formation without risking the owner.
      this.rival=passable && !protectLastLife(s) && (role==='lead'||role==='cover')
        ? {state:structuredClone(s),bot:new Wingman(true),style,cover:role==='lead',move:idle()}:undefined;
      this.samples=0;this.counts.fill(0);
    }
    const rival=this.rival;
    if(rival && passable){
      const danger=supportRole(rival.state,rival.style);
      const role=danger==='lead'||danger==='cover'?(rival.cover?'cover':'lead'):danger;
      rival.move=rival.bot.decide(rival.state,rival.style,passable,undefined,role,predicted);
    }
    this.samples++;
    if(!protectLastLife(s) && (role==='cover'||role==='lead') && s.tanks.some(t=>t.player===2)){
      const i=Number(style==='press')*2+Number(role==='cover');
      this.counts[i]=this.counts[i]!+1;
    }
  }
  finish(s:GameState,human:Input,team:Team,step:typeof stepGame){
    const alt=this.shadow;
    if(!alt){
      if(s.phase==='gameover'||win(s)){
        this.trace.forEach((v,i)=>{
          const weight=Math.round((win(s)?54:36)*Math.min(1,v));
          if(weight)team.reward(i>=2,i%2===1,!!win(s),weight);
        });
        this.reset();
      }
      return;
    }
    if(s.tick!==alt.tick+1 || s.stage!==alt.stage){this.reset();return;}
    step(alt,[human,idle()]);
    const rival=this.rival;
    if(rival)step(rival.state,[human,rival.move]);
    const terminal=s.phase!=='playing';
    if(this.samples<90 && !terminal && alt.phase==='playing' && (!rival||rival.state.phase==='playing'))return;
    this.shadow=undefined;
    const {bases,lives,kills,score}=difference(s,alt);
    this.rival=undefined;
    const r=this.impact;
    r.bases+=bases;r.lives+=lives;r.kills+=kills;
    if(score>0)r.helped++;else if(score<0)r.hurt++;else r.neutral++;
    this.counts.forEach((n,i)=>{
      const fraction=n/this.samples;
      this.trace[i]=this.trace[i]!*Math.pow(.56,this.samples/90)+n/90;
      // Never train a lead/cover choice on a rescue or a forced base defence.
      // Use paired advantage only for a stable formation, never as a
      // claim about helping the player. Mixed windows get no paired update.
      const paired=rival && i===Number(rival.style==='press')*2+Number(!rival.cover) && fraction>=.8
        ? difference(s,rival.state).score:0;
      const local=(score*.35+paired*1.5)*Math.min(1,n/30)*fraction;
      if(paired)team.reward(i>=2,i%2===0,paired<0,Math.min(48,Math.abs(paired)*12));
      const outcome=terminal?(win(s)?6:-4)*Math.min(1,this.trace[i]!):0;
      const value=local+outcome;
      const weight=Math.min(64,Math.round(9*Math.abs(value)));
      if(weight)team.reward(i>=2,i%2===1,value>0,weight);
    });
    if(terminal)this.reset();
  }
}

// The WebView and deterministic acceptance arena share this exact controller.
export class Pilot {
  readonly credit=new Credit();
  private readonly coordination=new Coordination();
  private readonly bot=new Wingman(true);
  private readonly policyBot=new Wingman();
  reset(){
    this.credit.reset();this.coordination.reset();this.bot.reset();this.policyBot.reset();
  }
  start(){this.reset();this.credit.impact=emptyImpact();}
  role(s:GameState,pet:Companion){
    if(pet.manual || pet.rhythm.locked || pet.team.data.n<6)return;
    return this.coordination.role(s,pet.style,pet.team);
  }
  before(s:GameState,input:Input,pet:Companion,passable:typeof canMove):Input{
    if(pet.manual || s.mode!==2 || s.phase!=='playing'){this.reset();return idle();}
    const human=s.tanks.find(t=>t.player===1&&t.hp>0);
    if(human){
      const count=pet.rhythm.count;
      const effort=input.fire||input.direction===0?1:input.direction===null?undefined:.15;
      pet.observe(1/60,effort);
      if(pet.rhythm.count!==count && effort!==undefined)this.coordination.record(s,human,input,pet.team);
    }
    const role=this.role(s,pet);
    if(!pet.rhythm.locked)this.credit.begin(s,role,pet.style,passable,human?pet.team.lane(lane(human.x)):undefined);
    else this.credit.reset();
    const bot=pet.rhythm.locked||pet.policy?this.policyBot:this.bot;
    return bot.decide(s,pet.style,passable,pet.policy,role,human?pet.team.lane(lane(human.x)):undefined);
  }
}

