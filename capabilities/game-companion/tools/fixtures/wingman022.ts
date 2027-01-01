// Frozen 0.22 controller for paired regression testing only.
import type { Category,Team } from './adapter022';
import type { Policy } from './adapter022';
import type { Direction, GameState, Input, Tank, canMove } from '../../../Games/games/tank-battle/rules/rules';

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

// A bounded breadth-first search on the simulation's 16px grid. A waypoint is
// cached across ticks; no browser events, random draws or changes to game state.
export type Support = 'base'|'rescue'|'cover'|'lead';
/** Team roles are complementary. No human input history is needed until an
 * active style has been identified. Explicit orders bypass this layer. */
export function supportRole(s:GameState,style:Tactic):Support|undefined {
  const ally=s.tanks.find(t=>t.player===1&&t.hp>0);
  if(!ally)return;
  if(s.tanks.some(t=>!t.player&&distance(t,{x:208,y:400})<126))return 'base';
  if(s.tanks.some(t=>!t.player&&distance(t,ally)<102))return 'rescue';
  return style==='press'?'cover':'lead';
}
export const lane=(x:number):Category=>x<164?0:x>252?2:1;
export class Coordination {
  private lastTick=-1;
  private lastAction:Category|undefined;
  private changed=0;
  private pending:{push:boolean;cover:boolean;tick:number;kills:number;lives:number}|undefined;
  private lastStage=0;
  reset(){
    this.pending=undefined;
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
    const cover=team.cover(push,push||anticipate);
    // A learned raid is safe only while the human keeps a route back.
    const overextended=push && !cover && s.tanks.some(t=>t.player===1&&t.y<272);
    return cover||overextended?'cover':'lead';
  }
  feedback(s:GameState,role:Support|undefined,style:Tactic,team:Team){
    const p=this.pending;
    const lives=s.players[0]?.lives??0;
    if(p){
      // A forced return to base means the preceding formation leaked a threat.
      // A single breach receives one penalty, never one per frame.
      const loss=!s.baseAlive || lives<p.lives || (role==='base' && s.tick-p.tick>=30);
      const success=s.killed>p.kills;
      if(s.tick<p.tick||s.killed<p.kills||this.lastStage!==s.stage)this.pending=undefined;
      else if(loss||success){
        team.reward(p.push,p.cover,!loss);
        this.pending=undefined;
      }else if(s.tick-p.tick>=120 || role!==(p.cover?'cover':'lead') || p.push!==(style==='press')){
        this.pending=undefined;
      }
    }
    if(!this.pending && (role==='lead'||role==='cover') && s.phase==='playing' && s.tanks.some(t=>t.player===2)){
      this.pending={push:style==='press',cover:role==='cover',tick:s.tick,kills:s.killed,lives};
    }
  }
}
export class Wingman {
  private role:Support|undefined;
  private target: Point | null = null;
  private until = -1;
  reset(): void { this.target = null; this.until = -1; }

  decide(s: GameState, tactic: Tactic, passable: typeof canMove, policy?: Policy, support?: Support, predictedLane?: number): Input {
    const me = s.tanks.find(t => t.player === 2);
    if (!me || s.mode !== 2 || s.phase !== 'playing') return idle();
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
    if (!me.shield) for (const b of s.bullets) {
      if (b.player || distance(b, me) > 96) continue;
      const x = me.x - b.x, y = me.y - b.y;
      if (x * dx[b.direction] + y * dy[b.direction] <= 0 || Math.abs(x * dy[b.direction] - y * dx[b.direction]) >= 16) continue;
      const dodge = dirs.find(d => d % 2 !== b.direction % 2 && can(d));
      if (dodge !== undefined) { this.reset(); return { direction: dodge, fire: false }; }
    }
    for (const foe of foes) {
      const d = aim(s, me, foe);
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
      const flank=ally && support==='cover'?{x:otherSide,y:304}:undefined;
      // Keep a moving screen between the attackers and the base. Scoring
      // a firing line takes priority over staying on a fixed flank.
      const holdingLine=flank && foes.length?{x:Math.max(48,Math.min(368,goal.x)),y:304}:flank;
      let best = Infinity;
      this.target = null;
      for (let i = 0; i < queue.length; i++) {
        const p = queue[i]!;
        const score = p.steps * 8 + distance(p, goal) * 0.55
          + (holdingLine && flank ? distance(p,holdingLine)*0.62 + distance(p,flank)*0.26 : 0)
          + (support && ally ? Math.max(0,64-distance(p,ally))*3 : 0)
          + (mode === 0 ? Math.max(0, distance(p, base) - 168) * 1.8 : 0)
          - (foes.length && aim(s, p, goal) !== null ? (mode === 2 ? 390 : 220) : 0)
          - (s.pickups.some(item => distance(item, p) < 20) ? (mode === 3 ? 240 : 64) : 0);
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
    if (!this.target) return idle();
    const x = this.target.x - me.x, y = this.target.y - me.y;
    const d: Direction = Math.abs(x) > Math.abs(y) ? (x > 0 ? 1 : 3) : (y > 0 ? 2 : 0);
    if (!can(d)) { this.reset(); return idle(); }
    return { direction: d, fire: false };
  }
}
