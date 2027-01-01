/** Fixed-size statistics only. No key log, move list or scene history.
 * Wire order is shared with Pet/src/team.rs. Decay follows accepted actions,
 * not wall time, frames, saves or pauses. */
export type Category=0|1|2;
export interface TeamProfile {
  credit?:1; n:number; fast:number; slow:number; ms:number; recent:number;
  lanes:number[]; routes:number[]; chains:number[]; results:number[];
}
const zero=(n:number)=>Array<number>(n).fill(0);
const clamp=(v:number,lo:number,hi:number)=>Math.max(lo,Math.min(hi,v));
const smooth=(old:number,v:number,weight:number)=>Math.round(old*(1-weight)+v*weight);
function load(wire:string|null):TeamProfile {
  const a=wire?.split(',').map(Number)??[];
  if(a.length===34 && a.every(Number.isSafeInteger) && a[0]!>=6 && a[0]!<=1000000
    && a.slice(1,3).every(v=>Math.abs(v)<=100) && a.slice(3,5).every(v=>v>=0&&v<=3000)
    && a.slice(5).every(v=>v>=0&&v<=1000)){
    return {n:a[0]!,fast:a[1]!,slow:a[2]!,ms:a[3]!,recent:a[4]!,lanes:a.slice(5,8),
      routes:a.slice(8,17),chains:a.slice(17,26),results:a.slice(26)};
  }
  return {n:0,fast:0,slow:0,ms:0,recent:0,lanes:zero(3),routes:zero(9),chains:zero(9),results:zero(8)};
}
function vote(hist:number[],i:number){
  for(let j=0;j<hist.length;j++)hist[j]=smooth(hist[j]!,i===j?1000:0,.10);
}
function confident(hist:number[],offset=0){
  const row=hist.slice(offset,offset+3);
  const high=Math.max(...row);
  return high>=110 && high>=.55*row.reduce((a,b)=>a+b,0)?row.indexOf(high):undefined;
}
export class Team {
  readonly data:TeamProfile;
  readonly inherited:boolean;
  private lastLane:Category|undefined;
  private lastAction:Category|undefined;
  constructor(wire:string|null){
    this.data=load(wire);
    this.inherited=this.data.n>=6;
  }
  resetSequence(){this.lastLane=this.lastAction=undefined;}
  activity(bias:number){
    const d=this.data;
    d.fast=smooth(d.fast,bias,d.n ? .32:1);
    d.slow=smooth(d.slow,bias,d.n ? .045:1);
    d.n=Math.min(1000000,d.n+1);
  }
  get preference(){
    const d=this.data;
    const drift=Math.abs(d.fast-d.slow)>35;
    return smooth(d.slow,d.fast,drift ? .90:.56);
  }
  event(lane:Category, action:Category, elapsedMs?:number){
    const d=this.data;
    vote(d.lanes,lane);
    if(this.lastLane!==undefined && lane!==this.lastLane)vote(d.routes,this.lastLane*3+lane);
    if(this.lastAction!==undefined)vote(d.chains,this.lastAction*3+action);
    this.lastLane=lane;
    this.lastAction=action;
    if(elapsedMs!==undefined && elapsedMs>=60 && elapsedMs<=3000){
      d.ms=smooth(d.ms,elapsedMs,d.ms ? .06:1);
      d.recent=smooth(d.recent,elapsedMs,d.recent ? .38:1);
    }
  }
  get cadence(){
    const {ms,recent}=this.data;
    return smooth(ms,recent,Math.abs(ms-recent)>210 ? .90 : .55);
  }
  lane(from:Category){
    if(this.data.n<6)return;
    return confident(this.data.routes,3*from)??confident(this.data.lanes);
  }
  next(){
    if(this.data.n<6 || this.lastAction===undefined)return;
    return confident(this.data.chains,this.lastAction*3);
  }
  // Two complementary choices per context. Each unobserved arm begins at 1/2.
  reward(pushing:boolean,cover:boolean,success:boolean,weight=24){
    this.data.credit=1;
    const start=Number(pushing)*4, index=start+Number(cover)*2+Number(success);
    const a=this.data.results;
    for(let i=start;i<start+4;i++)a[i]=clamp(Math.round(a[i]!*(1-weight/350))+(i===index?weight:0),0,1000);
  }
  cover(pushing:boolean,defaultCover:boolean){
    const a=this.data.results, base=Number(pushing)*4;
    const mean=(i:number)=>(24+a[i+1]!)/(48+a[i]!+a[i+1]!);
    const diff=mean(base+2)-mean(base);
    return Math.abs(diff)>.10?diff>0:defaultCover;
  }
}

/** A depth-two decision program. 3 predicate indices followed by 4 action indices.
 * No dynamic code execution or unbounded instructions. Each game owns its vocabulary. */
export type Policy = (features: readonly [boolean, boolean, boolean, boolean]) => number;
// Native Pet supplies only validated, import-free modules. Standalone Games
// keeps a reference implementation for replay, browser tests and comparisons.
type PolicyHost = typeof globalThis & {
  petPolicyBytes?: number[];
  petCompile?: (code: string) => WebAssembly.Exports;
};
export function policyBytes() { return (globalThis as PolicyHost).petPolicyBytes; }
export function compilePolicy(code: string, bytes = policyBytes()): Policy | undefined {
  const rust = /^R[a-f0-9]{64}$/.test(code);
  if (!rust && !/^[0-3]{7}(K[0-7]{4}[123])?$/.test(code)) return undefined;
  const plugin = bytes ? new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.from(bytes))).exports
    : (globalThis as PolicyHost).petCompile?.(code);
  if (plugin) {
    const choose = plugin.choose as (mask: number) => number;
    if (typeof choose !== 'function') throw Error('Missing policy export');
    return f => choose(+f[0] + 2 * +f[1] + 4 * +f[2] + 8 * +f[3]);
  }
  if (rust) return undefined;
  const ops = Array.from(code, Number);
  return features => {
    const child = features[ops[0]!] ? 1 : 2;
    const fallback = child * 2 + (features[ops[child]!] ? 1 : 2);
    if (code.length === 7) return ops[fallback]!;
    const view = +features[1] + 2 * +features[2] + 4 * +features[3];
    let best = Infinity, action = 0;
    for (let i = 0; i < 4; i++) {
      const delta = view ^ ops[8+i]!;
      const distance = (delta & 1) + ((delta >> 1) & 1) + (delta >> 2)
        + ((i < 2) === features[0] ? 0 : ops[12]!);
      const score = distance * 2 + Number(i + 3 !== fallback);
      if (score < best) { best = score; action = ops[i+3]!; }
    }
    return action;
  };
}
export type Style = 'guard' | 'press';
export type Phase = 'playing' | 'waiting' | 'paused' | 'cleared' | 'gameover' | 'victory';
export interface Impact {
  helped:number; neutral:number; hurt:number; lives:number; bases:number; kills:number;
}
export interface Observation { impact?: Impact; motion?: import('../../../../Games/games/shared/companion/Pointer').Motion; phase: Phase; tick: number; x: number; y: number; score: number }
export function petStyle(params: URLSearchParams): Style | undefined {
  const s = params.get('buddy');
  return s === 'guard' || s === 'press' ? s : undefined;
}

/** Rolling human-only activity. One vote per active 200ms, independent of render FPS. */
export class PlayRhythm {
  count = 0;
  bias = 0;
  locked = false;
  private elapsed = 0;
  private integral = 0;
  private active = 0;
  private changedAt = 0;
  private previous: Style | undefined;
  resetWindow() { this.elapsed = this.integral = this.active = 0; }
  sample(seconds: number, intensity: number | undefined, style: Style): Style {
    if (this.locked || !Number.isFinite(seconds) || seconds <= 0 || seconds > .25) return style;
    if (intensity !== undefined && !Number.isFinite(intensity)) return style;
    if (this.previous !== style) this.resetWindow();
    this.previous = style;
    this.elapsed += seconds;
    if (intensity !== undefined) {
      this.integral += Math.min(1, Math.max(0, intensity))*seconds;
      this.active += seconds;
    }
    if (this.elapsed < .2 - 1e-8) return style;
    const vote = this.active > 0 ? Math.min(1,this.integral / this.elapsed) : undefined;
    this.resetWindow();
    if (vote === undefined) return style;
    this.bias = .75*this.bias + .25*(vote*200-100);
    this.count++;
    // Hysteresis and minimum dwell avoid oscillating on a single input.
    if (this.count-this.changedAt < 6) return style;
    const next = this.bias > 35 ? 'press' : this.bias < -35 ? 'guard' : style;
    if (next !== style) this.changedAt = this.count;
    return next;
  }
}

/** Shared lifecycle for solo pilots and multiplayer companions. Games supply observation and legal action adapters. */
export class Companion {
  readonly id: string;
  readonly policy: Policy | undefined;
  readonly code: string;
  style: Style;
  manual = false;
  private sent = '';
  readonly rhythm = new PlayRhythm();
  readonly team:Team;
  observe(dt: number, effort?: number): boolean {
    if (this.manual) return false;
    const before = this.style;
    const count=this.rhythm.count;
    this.style = this.rhythm.sample(dt,effort,before);
    if(this.rhythm.count!==count)this.team.activity(Math.round(this.rhythm.bias));
    return this.style !== before;
  }
  constructor(id: string, style: Style, params: URLSearchParams) {
    this.id = id;
    this.style = style;
    this.rhythm.locked = params.get('locked') === '1';
    this.team=new Team(this.rhythm.locked?null:params.get('team'));
    if(this.id==='tank-v1')this.team.data.credit=1;
    this.code = params.get('policy') ?? '';
    this.policy = compilePolicy(this.code);
    if (!this.policy && !/^(R[a-f0-9]{64}|W1[DHSC]{1,5}[0-9]{4}|(P1[GL][a-h0-9ASMXN]{1,48}|P2[GLB][a-h0-9ASMXNQRT]{1,48})(Z[1-6][2-9][0-3])?)$/.test(this.code)) this.code = '';
  }
  key(e: KeyboardEvent, styleKey = 'KeyG'): boolean {
    if (e.repeat || e.altKey || e.metaKey || e.ctrlKey) return false;
    if (e.code === 'F2') this.manual = !this.manual;
    else if (e.code === styleKey) {
      this.style = this.style === 'guard' ? 'press' : 'guard';
      this.rhythm.locked = true;
    }
    else return false;
    this.rhythm.resetWindow();
    this.team.resetSequence();
    e.preventDefault();
    return true;
  }
  report(obs: Observation, unavailable = false, perceive?: () => import('../../../../Games/games/shared/companion/Scene').BattleScene|undefined): void {
    const phase = (this.manual || unavailable) && obs.phase === 'playing' ? 'manual' : obs.phase;
    const motion = obs.motion;
    const key = [phase, this.style, Math.floor(obs.tick / 12),
      motion?.kind, motion?.x, motion?.y, motion?.left].join(':');
    if (key === this.sent) return;
    this.sent = key;
    const ipc = (window as Window & { ipc?: { postMessage: (msg: string) => void } }).ipc;
    if (!ipc) return;
    const scene=perceive?.();
    const rhythm=(scene || (this.id==='tank-v1' && obs.impact)) && ['tank-v1','pong-v1','fps-v1','ink-v1','path-v1','pool-v1','pool3-v1'].includes(this.id) ? { count:this.rhythm.count, bias:Math.round(this.rhythm.bias), locked:this.rhythm.locked, profile:this.team.data } : undefined;
    ipc.postMessage(JSON.stringify({ ...obs, scene, rhythm, phase, style: this.style, game: this.id, policy: this.code }));
  }
}

/** WebView2 local resources are fetched through the host before creating a module Worker. */
export async function localWorker(path: string, signal?: AbortSignal): Promise<URL> {
  const url = new URL(path, location.href);
  if (location.hostname !== 'arcade.localhost') return url;
  const res = await fetch(url, signal ? {signal} : {});
  if (!res.ok) throw Error('Missing companion worker');
  const blob = URL.createObjectURL(await res.blob());
  if (signal?.aborted) { URL.revokeObjectURL(blob); throw Error('Cancelled'); }
  signal?.addEventListener('abort', () => URL.revokeObjectURL(blob), {once:true});
  return new URL(blob);
}
