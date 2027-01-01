(function () {
  'use strict';

  /** Deterministic versus rules. No DOM, clocks, audio or hidden future-card search. */
                                             
                                           
                                              
                                                 
                                           
                                
                                                                       
                                                                         
                        
   
                                                                             
                                                             
                                                               
                                                                                                            
                                                                      
                                
                                                                                               
                                                                                     
                                                                   
   
                                                                                                  
  const VERSUS_DIRECTIONS                   = [
    { q: 1, r: 0 }, { q: 0, r: 1 }, { q: -1, r: 1 },
    { q: -1, r: 0 }, { q: 0, r: -1 }, { q: 1, r: -1 },
  ];
  const cellKey = ({ q, r }       )         => `${q},${r}`;
  const mod12 = (n        )         => (n % 12 + 12) % 12;
  const opposite = (port        )         => ((Math.floor(port / 2) + 3) % 6) * 2 + 1 - port % 2;
  function hash(seed        , index        )         {
    let n = (seed ^ Math.imul(index + 1, 0x9e3779b9)) >>> 0;
    n = Math.imul(n ^ n >>> 16, 0x21f0aaad); n = Math.imul(n ^ n >>> 15, 0x735a2d97);
    return (n ^ n >>> 15) >>> 0;
  }
  function seededTile(level             , seed        , id        )             {
    const pairs = level.tileLibrary[hash(seed, id * 2) % level.tileLibrary.length];
    if (!pairs) throw new Error('Versus needs a nonempty tile library');
    return { id, pairs: pairs.map(([a, b]) => [a, b]), variant: hash(seed, id * 2 + 1) % 5 };
  }
  function connectedPort(tile            , rotation        , entry        )         {
    const local = mod12(entry - rotation * 2);
    for (const [a, b] of tile.pairs) {
      if (a === local) return mod12(b + rotation * 2);
      if (b === local) return mod12(a + rotation * 2);
    }
    throw new Error('Tile does not pair every port');
  }
  function playable(level             , point       )          {
    return !level.wallKeys.has(cellKey(point)) && (level.unbounded === true || level.cells.some(c => c.q === point.q && c.r === point.r));
  }
  function createSeededBoard(level             , seed        )              {
    let current = { ...level.start }, entry = level.entry, sourceExit                = null;
    if (level.startWall) {
      const candidates                                   = [];
      for (let port = 0; port < 12; port++) {
        const d = VERSUS_DIRECTIONS[Math.floor(port / 2)] ;
        const point = { q: current.q + d.q, r: current.r + d.r };
        if (playable(level, point)) candidates.push({ point, port });
      }
      const candidate = candidates[level.randomStartExit ? hash(seed, 0) % candidates.length : 0];
      if (!candidate) throw new Error('Versus source has no playable neighbor');
      current = candidate.point; entry = opposite(candidate.port); sourceExit = candidate.port;
    }
    return { placed: new Map(), current, incoming: entry, start: { ...current }, entry, sourceExit,
      next: seededTile(level, seed, 1), reserve: seededTile(level, seed, 2), serial: 2,
      score: 0, length: 0, ended: false, routes: [] };
  }
  function traceBoard(level             , board             )       {
    let point = { ...board.start }, entry = board.entry;
    const visited = new Set        (), segments = new Set        ();
    board.routes = []; board.ended = true;
    for (let i = 0; i <= board.placed.size * 12; i++) {
      const id = cellKey(point);
      if (!playable(level, point)) break;
      const tile = board.placed.get(id);
      if (!tile) { board.current = point; board.incoming = entry; board.ended = false; break; }
      const visit = `${id}:${entry}`;
      if (visited.has(visit)) break;
      visited.add(visit);
      const exit = connectedPort(tile.tile, tile.rotation, entry);
      board.routes.push({ cell: id, entry, exit });
      segments.add(`${id}:${Math.min(entry, exit)}-${Math.max(entry, exit)}`);
      const direction = VERSUS_DIRECTIONS[Math.floor(exit / 2)] ;
      point = { q: point.q + direction.q, r: point.r + direction.r }; entry = opposite(exit);
    }
    const gain = Math.max(0, segments.size - board.length);
    board.length = segments.size; board.score += gain * (gain + 1) / 2;
  }
  function validChoice(choice        )          {
    return typeof choice.swap === 'boolean' && Number.isInteger(choice.rotation) && choice.rotation >= 0 && choice.rotation < 6;
  }
  function applyBoardChoice(level             , seed        , board             , choice        )       {
    if (board.ended || !validChoice(choice) || !playable(level, board.current) || board.placed.has(cellKey(board.current))) {
      throw new Error('Invalid versus placement');
    }
    if (choice.swap) [board.next, board.reserve] = [board.reserve, board.next];
    board.placed.set(cellKey(board.current), { tile: board.next, rotation: choice.rotation,
      entry: board.incoming, exit: connectedPort(board.next, choice.rotation, board.incoming), order: board.placed.size + 1 });
    traceBoard(level, board);
    if (!board.ended) board.next = seededTile(level, seed, ++board.serial);
  }
                                                                                            
  function evaluateChoices(level             , seed        , board             )               {
    if (board.ended) return [];
    const choices               = [];
    for (const swap of [false, true]) for (let rotation = 0; rotation < 6; rotation++) {
      const copy = { ...board, placed: new Map(board.placed) };
      applyBoardChoice(level, seed, copy, { swap, rotation });
      choices.push({ swap, rotation, ended: copy.ended, gain: copy.score - board.score, score: copy.score });
    }
    return choices;
  }
  /** Survival first, then the largest immediate score; stable ties prefer the current card and lower rotation. */
  function greedyChoice(level             , seed        , board             )         {
    const options = evaluateChoices(level, seed, board);
    options.sort((a, b) => Number(a.ended) - Number(b.ended) || b.gain - a.gain || Number(a.swap) - Number(b.swap) || a.rotation - b.rotation);
    const best = options[0]; if (!best) throw new Error('No move on an ended board');
    return { swap: best.swap, rotation: best.rotation };
  }
  class VersusMatch {
             level             ;
             seed        ;
             mode            ;
             human             ;
             machine             ;
             moves               = [];
    turn         = 'human';
    winner         = null;
    constructor(level             , seed        , mode            ) {
      this.level = level; this.seed = seed; this.mode = mode;
      if (!Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) throw new Error('Seed must be uint32');
      if (!level.cells.length || level.cells.length > 512) throw new Error('Versus board must contain 1–512 cells');
      this.human = createSeededBoard(level, seed);
      this.machine = mode === 'shared' ? this.human : createSeededBoard(level, seed);
    }
    board(player        )              { return player === 'human' ? this.human : this.machine; }
    play(player        , choice        )       {
      if (this.winner || player !== this.turn) throw new Error('It is not this player’s turn');
      applyBoardChoice(this.level, this.seed, this.board(player), choice);
      this.moves.push({ player, swap: choice.swap, rotation: choice.rotation });
      if (this.mode === 'shared') {
        if (this.human.ended) this.winner = player === 'human' ? 'machine' : 'human';
        else this.turn = player === 'human' ? 'machine' : 'human';
      } else if (this.human.ended && this.machine.ended) {
        this.winner = this.human.score === this.machine.score ? 'draw' : this.human.score > this.machine.score ? 'human' : 'machine';
      } else {
        const other = player === 'human' ? 'machine' : 'human';
        this.turn = this.board(other).ended ? player : other;
      }
    }
    machineMove()         {
      const choice = greedyChoice(this.level, this.seed, this.machine); this.play('machine', choice); return choice;
    }
    record()              { return { version: 1, mode: this.mode, seed: this.seed, moves: this.moves.map(m => ({ ...m })) }; }
    static restore(level             , record             )              {
      if (!isMatchRecord(record)) throw new Error('Invalid versus record');
      const match = new VersusMatch(level, record.seed, record.mode);
      for (const move of record.moves) match.play(move.player, move);
      return match;
    }
  }
  function isMatchRecord(value         )                       {
    if (!value || typeof value !== 'object') return false;
    const v = value                           ;
    return v.version === 1 && (v.mode === 'shared' || v.mode === 'race')
      && typeof v.seed === 'number' && Number.isInteger(v.seed) && v.seed >= 0 && v.seed <= 0xffffffff
      && Array.isArray(v.moves) && v.moves.length <= 1024 && v.moves.every(m => m && typeof m === 'object'
        && (m.player === 'human' || m.player === 'machine') && validChoice(m));
  }

  const TILE_LIBRARY            = [
    [[0, 7], [1, 10], [2, 5], [3, 8], [4, 11], [6, 9]],
    [[0, 4], [1, 9], [2, 7], [3, 11], [5, 8], [6, 10]],
    [[0, 11], [1, 6], [2, 9], [3, 5], [4, 8], [7, 10]],
    [[0, 8], [1, 3], [2, 10], [4, 7], [5, 11], [6, 9]],
    [[0, 5], [1, 8], [2, 11], [3, 6], [4, 9], [7, 10]],
    [[0, 9], [1, 4], [2, 6], [3, 10], [5, 7], [8, 11]],
    [[0, 6], [1, 11], [2, 8], [3, 5], [4, 10], [7, 9]],
    [[0, 10], [1, 5], [2, 7], [3, 9], [4, 6], [8, 11]],
    [[0, 3], [1, 7], [2, 10], [4, 11], [5, 8], [6, 9]],
    [[0, 1], [2, 7], [3, 10], [4, 9], [5, 11], [6, 8]],
    [[0, 6], [1, 8], [2, 3], [4, 11], [5, 9], [7, 10]],
    [[0, 9], [1, 5], [2, 8], [3, 10], [4, 6], [7, 11]],
    [[0, 4], [1, 7], [2, 10], [3, 6], [5, 11], [8, 9]],
  ];

  /** Evaluate all 12 placements. Only the two visible tiles and the resulting exit matter.
   * A fixed dummy seed makes the next draw inaccessible to the policy. */
  function pathChoice(match             , style       , policy         )         {
    if (match.winner || match.turn !== 'machine' || match.machine.ended) throw Error('Not a live machine turn');
    const {machine:board,level}=match;
    const open=new Set(level.cells.map(cellKey).filter(k=>!level.wallKeys.has(k)&&!board.placed.has(k)));
    open.delete(cellKey(board.current));
    const options                                                         =[];
    for(const swap of [false,true]) for(let rotation=0;rotation<6;rotation++){
      const next={...board,placed:new Map(board.placed)};
      applyBoardChoice(level,0,next,{swap,rotation});
      const space=VERSUS_DIRECTIONS.filter(d=>open.has(cellKey({q:next.current.q+d.q,r:next.current.r+d.r}))).length;
      options.push({swap,rotation,space,gain:next.score-board.score,ended:next.ended});
    }
    const safe=options.filter(o=>!o.ended), race=match.mode==='race';
    const mode=policy?.([style==='guard',race,safe.length<=5,safe.some(o=>o.gain>1)]) ?? (style==='guard'?0:1);
    const value=(o                       )=>{
      if(!safe.length)return o.gain;
      const room=race?o.space:-o.space;
      return [o.gain,2*o.gain+room,room*32+o.gain,room*3+o.gain][mode] ;
    };
    const choices=safe.length?safe:options;
    const best=choices.reduce((a,b)=>value(b)>value(a)?b:a);
    return {swap:best.swap,rotation:best.rotation};
  }

  // Same outer ridge, source and pairings as 山河 / 环山.
  function pathLevel(radius    )             {
    const cells=[],wallKeys=new Set        ();
    for(let q=-radius;q<=radius;q++)for(let r=-radius;r<=radius;r++){
      const d=Math.max(Math.abs(q),Math.abs(r),Math.abs(q+r));
      if(d<=radius)cells.push({q,r});
      if(d===radius)wallKeys.add(cellKey({q,r}));
    }
    const start={q:radius===4?0:-3,r:0};
    wallKeys.add(cellKey(start));
    return {cells,wallKeys,start,entry:4,startWall:true,randomStartExit:radius===4,tileLibrary:TILE_LIBRARY};
  }

  /** A depth-two decision program. 3 predicate indices followed by 4 action indices.
   * No dynamic code execution or unbounded instructions. Each game owns its vocabulary. */
                                                                                           
  // Native Pet supplies only validated, import-free modules. Standalone Games
  // keeps a reference implementation for replay, browser tests and comparisons.
                                         
                              
                                                       
    
  function policyBytes() { return (globalThis              ).petPolicyBytes; }
  function compilePolicy(code        , bytes = policyBytes())                     {
    const rust = /^R[a-f0-9]{64}$/.test(code);
    if (!rust && !/^[0-3]{7}(K[0-7]{4}[123])?$/.test(code)) return undefined;
    const plugin = bytes ? new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.from(bytes))).exports
      : (globalThis              ).petCompile?.(code);
    if (plugin) {
      const choose = plugin.choose                            ;
      if (typeof choose !== 'function') throw Error('Missing policy export');
      return f => choose(+f[0] + 2 * +f[1] + 4 * +f[2] + 8 * +f[3]);
    }
    if (rust) return undefined;
    const ops = Array.from(code, Number);
    return features => {
      const child = features[ops[0] ] ? 1 : 2;
      const fallback = child * 2 + (features[ops[child] ] ? 1 : 2);
      if (code.length === 7) return ops[fallback] ;
      const view = +features[1] + 2 * +features[2] + 4 * +features[3];
      let best = Infinity, action = 0;
      for (let i = 0; i < 4; i++) {
        const delta = view ^ ops[8+i] ;
        const distance = (delta & 1) + ((delta >> 1) & 1) + (delta >> 2)
          + ((i < 2) === features[0] ? 0 : ops[12] );
        const score = distance * 2 + Number(i + 3 !== fallback);
        if (score < best) { best = score; action = ops[i+3] ; }
      }
      return action;
    };
  }

  // Every round selects on training only. Compare both modes and both maps on the
  // same unseen seeds; reopening a game never runs a tournament.

  const maps=[pathLevel(3),pathLevel(4)];
  function cases(round,holdout){
    if(!Number.isSafeInteger(round)||round<1||round>1000000)throw Error('invalid path round');
    // Non-overlapping intervals even if the user re-runs or rolls back a strategy.
    const offset=100000000+round*256+(holdout?128:0);
    return Array.from({length:holdout?96:72},(_,n)=>({level:maps[n%2],seed:offset+n}));
  }
  function match(level,seed,mode,style,policy) {
    const m=new VersusMatch(level,seed,mode);
    while(!m.winner){
      if(m.moves.length>=2*level.cells.length)throw Error('path did not terminate');
      const choice=m.turn==='human'?greedyChoice(level,seed,m.human):pathChoice(m,style,policy);
      m.play(m.turn,choice);
    }
    const outcome=m.winner==='machine'?2:m.winner==='draw'?1:0;
    return [outcome,mode==='race'?m.machine.score:0];
  }
  function evaluate(suite,mode,style,policy){
    const data=[0,0,0]; // 2 per win, 1 per draw. Then path points and outright wins.
    for(const {level,seed} of suite){
      const [outcome,points]=match(level,seed,mode,style,policy);
      data[0]+=outcome;
      data[1]+=points;
      if(outcome===2)data[2]++;
    }
    return data;
  }
  function combine(a,b){return a.map((v,i)=>v+b[i]);}
  const score=([result,points])=>result*100+points;
  const total=pair=>score(pair[0])+score(pair[1]);
  function measure(code,suite){
    const program=compilePolicy(code);
    return ['shared','race'].map(mode=>combine(
      evaluate(suite,mode,'guard',program),evaluate(suite,mode,'press',program)));
  }
  // Style is the root decision. The next condition is the board mode.
  // Each leaf chooses one of four legal visible-card heuristics. Cache branches
  // by mode and leaf to evaluate all 4^4 combinations using eight simulations/seed.
  function choose(suite,previous){
    const scores=['shared','race'].map(mode=>[0,1,2,3].map(action=>
      evaluate(suite,mode,'guard',()=>action)));
    const prior=measure(previous,suite);
    let candidates=0, best;
    for(let n=0;n<256;n++){
      const [guardRace,guardShared,pressRace,pressShared]=n.toString(4).padStart(4,'0').split('').map(Number);
      if(guardRace===pressRace&&guardShared===pressShared)continue;
      const code='011'+n.toString(4).padStart(4,'0');
      if(code===previous)continue;
      candidates++;
      const pair=[combine(scores[0][guardShared],scores[0][pressShared]),
        combine(scores[1][guardRace],scores[1][pressRace])];
      const value=total(pair);
      const deficit=pair.reduce((s,mode,i)=>s+Math.max(0,score(prior[i])-score(mode)),0);
      // Prefer robust policies. On ties keep space-oriented play on the guard branch.
      const rank=value-2*deficit;
      const tie=(guardShared===2?2:0)+(pressRace===3?1:0);
      if(!best||rank>best.rank||rank===best.rank&&tie>best.tie)best={rank,tie,code,value};
    }
    return {code:best.code,candidates,initial:total(prior),score:best.value};
  }
  function pathTrial({game,previous='',round=1,rust,transfer,proposals=[]}){
    if(game!=='path-v1'||(previous&&!compilePolicy(previous)))throw Error('invalid path trial');
    const train=cases(round,false),test=cases(round,true);
    const elected=rust?{code:rust,candidates:1,initial:total(measure(previous,train)),score:total(measure(rust,train))}:choose(train,previous);
    if(rust&&!compilePolicy(rust))throw Error('Missing Rust tactic');
    // Compare the transferred state-dependent policy against the full
    // style/mode search on training matches before touching either holdout.
    for(const candidate of (transfer?[transfer]:proposals)){
      if(candidate===previous||!compilePolicy(candidate)) throw Error('Invalid tactic seed');
      const score=total(measure(candidate,train));
      if(score>elected.score){ elected.score=score; elected.code=candidate; }
    }
    const baseline=measure(previous,test);
    const candidate=measure(elected.code,test);
    const replay=measure(elected.code,test);
    if(replay.some((a,i)=>a.some((v,j)=>v!==candidate[i][j])))throw Error('path replay diverged');
    return {game,previous,round,...elected,...(proposals.length?{tactics:proposals}:{}),before:total(baseline),after:total(candidate),replay:total(replay),
      breakdown:{baseline,candidate,replay}};
  }
  // Mirror the native installation policy for offline smoke runs only.
  function qualifies(t){
    const {baseline,candidate,replay}=t.breakdown;
    return t.score>=t.initial&&t.after*100>=t.before*102&&t.after>t.before&&t.after===t.replay
      &&candidate.every((mode,i)=>score(mode)>=score(baseline[i])&&mode[0]>=baseline[i][0]
        &&mode.every((v,j)=>v===replay[i][j]));
  }

  // An eligible result must generalize to another independent cohort. The first
  // cohort and its replay are still returned unchanged for audit/comparisons.
  function confirmationCases(round){
    return cases(round,true).map(({level},n)=>({level,seed:750000000+round*128+n}));
  }
  function verifiedTrial(args){
    const t=pathTrial(args);
    if(!qualifies(t))return t;
    const suite=confirmationCases(t.round);
    const baseline=measure(t.previous,suite);
    const candidate=measure(t.code,suite);
    const replay=measure(t.code,suite);
    t.confirmation={baseline,candidate,replay};
    return t;
  }
  function confirmed(t){
    if(!qualifies(t)||!t.confirmation)return false;
    const {baseline,candidate,replay}=t.confirmation;
    return total(candidate)>total(baseline)&&total(candidate)*100>=total(baseline)*102&&
      candidate.every((mode,i)=>score(mode)>=score(baseline[i])&&mode[0]>=baseline[i][0]&&mode.every((v,j)=>v===replay[i][j]));
  }

  const SPIDER_RUN_LENGTH = 13;
  const SPIDER_INITIAL_DEAL = [6, 6, 6, 6, 5, 5, 5, 5, 5, 5]         ;
  const SPIDER_DIFFICULTY_SUITS                                                  = {
    easy: ['spades'],
    normal: ['spades', 'hearts'],
    hard: ['spades', 'hearts', 'diamonds', 'clubs'],
  };

  function createSpiderDeck(difficulty                  , random = Math.random)               {
    const cards               = [];
    const suits = SPIDER_DIFFICULTY_SUITS[difficulty];
    const copiesPerSuit = 8 / suits.length;
    let id = 1;
    for (const suit of suits) {
      for (let copy = 0; copy < copiesPerSuit; copy++) {
        for (let rank = 1; rank <= SPIDER_RUN_LENGTH; rank++) {
          cards.push({ id: id++, rank: rank              , suit, faceUp: false });
        }
      }
    }
    return shuffleSpiderCards(cards, random);
  }

  function isSpiderMovableRun(cards                       )          {
    if (cards.length === 0) return false;
    for (let index = 0; index < cards.length; index++) {
      const card = requiredItemAt(cards, index, 'Spider movable run');
      if (!card.faceUp) return false;
      if (index === 0) continue;
      const previous = requiredItemAt(cards, index - 1, 'Spider movable run');
      if (previous.suit !== card.suit || previous.rank !== card.rank + 1) return false;
    }
    return true;
  }

  function isSpiderCompleteRun(cards                       )          {
    if (cards.length !== SPIDER_RUN_LENGTH || !isSpiderMovableRun(cards)) return false;
    return requiredItemAt(cards, 0, 'completed Spider run').rank === 13
      && requiredItemAt(cards, cards.length - 1, 'completed Spider run').rank === 1;
  }

  function shuffleSpiderCards   (items     , random = Math.random)      {
    for (let index = items.length - 1; index > 0; index--) {
      const target = Math.floor(random() * (index + 1));
      const current = requiredItemAt(items, index, 'Spider shuffle items');
      items[index] = requiredItemAt(items, target, 'Spider shuffle items');
      items[target] = current;
    }
    return items;
  }

  function requiredItemAt   (items              , index        , label        )    {
    const value = items[index];
    if (value === undefined) throw new RangeError(`${label} index ${index} is out of bounds.`);
    return value;
  }

  // Face down cards have neither a rank, a suit nor an id (ids encode deck order).
                                                                  
                                       
                          
                      
                  
                          
                                 
   
                                                                                                    
  function visibleTable(
    columns                ,
    stock        ,
    completedRuns        ,
    difficulty                  ,
  )        {
    return {
      columns: columns.map((c) => c.map(({ faceUp, rank, suit }) => (faceUp ? { rank, suit, faceUp } : null))),
      stock,
      completedRuns,
      difficulty,
    };
  }

  function encoded(col        ) {
    return col.map((c) => (c ? String.fromCharCode(c.suit.charCodeAt(0) * 16 + c.rank) : '?')).join('');
  }
  function signature(cols          , stock        ) {
    return stock + '|' + cols.slice().sort().join('|');
  }
  function position(t       ) {
    return signature(t.columns.map(encoded), t.stock);
  }

  // Search the movable suffix of every column. Block symmetric moves and repeated
  // visible positions. A deal is possible only after filling all empty columns.
  function plan(t       , seen                     , style       , policy         )                   {
    const keys = t.columns.map(encoded);
    const empty = t.columns.filter((c) => !c.length).length;
    const mode =
      policy?.([style === 'guard', empty > 0, t.stock === 0, t.difficulty !== 'easy']) ??
      (style === 'guard' ? 0 : 1);
    const reveal = [52, 28, 88, 38][mode] ,
      join = [26, 50, 20, 34][mode] ;
    // Finishing another run must leave at least ten cards for the next deal.
    // Fill the board and deal before spending the last free spaces.
    const finishDeal = t.stock >= 10 && (8 - t.completedRuns) * 13 - t.stock < 23;
    if (finishDeal && !empty) return { kind: 'deal' };
    let best                  ,
      score = -Infinity;
    for (const [column, src] of t.columns.entries()) {
      for (let index = src.length - 1; index >= 0; index--) {
        const head = src[index],
          below = src[index + 1],
          above = src[index - 1];
        if (!head || (below && (head.rank !== below.rank + 1 || head.suit !== below.suit))) break;
        const split = above && above.suit === head.suit && above.rank === head.rank + 1;
        let prefix = 0;
        for (let j = index - 1; j >= 0; j--) {
          const c = src[j];
          if (c?.suit !== head.suit || c.rank !== head.rank + prefix + 1) break;
          prefix++;
        }
        const length = src.length - index;
        for (const [to, dest] of t.columns.entries()) {
          if (to === column) continue;
          const top = dest.at(-1);
          if (top ? top.rank !== head.rank + 1 : !index) continue;
          const same = top?.suit === head.suit;
          let chain = 0;
          if (same)
            for (let i = dest.length - 1; i >= 0; i--) {
              const c = dest[i];
              if (c?.suit !== head.suit || c.rank !== head.rank + chain + 1) break;
              chain++;
            }
          const clear = chain + length === 13,
            flip = above === null;
          const fill = !top && t.stock > 0;
          // Do not dismantle a suited run for a shorter one or shuffle junk
          // between unrelated suits without freeing a card or column.
          const multi = t.difficulty !== 'easy';
          if (
            !clear &&
            !flip &&
            index > 0 &&
            !fill &&
            (top ? (!same && (!multi || split)) || (same && chain <= prefix) : split)
          )
            continue;
          if (!clear && !flip) {
            const next = keys.slice();
            next[column] = keys[column] .slice(0, index);
            next[to] += keys[column] .slice(index);
            if (seen.has(signature(next, t.stock))) continue;
          }
          let setup = 0;
          if (multi) {
            // Reward a newly exposed top that immediately joins a suited run.
            // Matching a blocked pile unlocks its next face-down card.
            if (above && !split) {
              for (let i = 0; i < t.columns.length; i++) {
                if (i === column || i === to) continue;
                const other = t.columns[i] ;
                const end = other.at(-1);
                if (!end) continue;
                let k = other.length - 1;
                while (k > 0 && other[k - 1]?.suit === end.suit && other[k - 1] .rank === other[k] .rank + 1)
                  k--;
                const first = other[k] ;
                if (above.rank === first.rank + 1 && (other[k - 1] === null || k === 0))
                  setup = Math.max(setup, 24);
                if (above.rank + 1 === end.rank && (src[index - 2] === null || index === 1))
                  setup = Math.max(setup, 25);
                if (above.rank === first.rank + 1 && above.suit === first.suit)
                  setup = Math.max(setup, other[k - 1] === null ? 34 : 19);
                if (above.rank + 1 === end.rank && above.suit === end.suit)
                  setup = Math.max(setup, src[index - 2] === null ? 34 : 18);
              }
            }
            if (!same && top && !flip && index > 0 && !setup) continue;
            if (!same && top && !flip && index > 0) setup -= 16;
            if (!top && !split && !flip) setup += 12;
            if (!top && split) setup -= 30;
            if (same && !split) setup += 28;
            if (index === 0) setup += 12;
          }
          const value =
            setup +
            (finishDeal && !top ? 3000 : 0) +
            (clear ? 2000 : 0) +
            (flip ? reveal : 0) +
            (same ? join + 3 * chain + 2 * length : 0) +
            (index === 0 ? 30 : 0) -
            (split ? 37 : 0) -
            (top ? 0 : 25) +
            (fill ? 5 : 0);
          if (value > score) {
            score = value;
            best = { kind: 'drag', column, index, to };
          }
        }
      }
    }
    if (t.stock >= 10 && !empty && score <= 0) return { kind: 'deal' };
    return best;
  }

  class Attempt {
                     seen = new Set        ();
            lastProgress = '';
            quiet = 0;
    next(t       , style       , policy         )                   {
      const progress = [
        t.stock,
        t.completedRuns,
        t.columns.reduce((sum, c) => sum + c.filter((v) => !v).length, 0),
      ].join('/');
      if (progress !== this.lastProgress) {
        this.lastProgress = progress;
        this.quiet = 0;
        this.seen.clear();
      }
      const key = position(t);
      if (this.seen.has(key) || ++this.quiet > 40) return undefined;
      this.seen.add(key);
      return plan(t, this.seen, style, policy);
    }
  }

  function randomFor(seed        ) {
    return () => {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      return seed / 4294967296;
    };
  }
  function simulate(seed        , difficulty                  , style       , policy         ) {
    const stock = createSpiderDeck(difficulty, randomFor(seed));
    const columns = SPIDER_INITIAL_DEAL.map((n) => {
      const c = Array.from({ length: n }, () => stock.pop() );
      c.at(-1) .faceUp = true;
      return c;
    });
    const bot = new Attempt();
    let runs = 0,
      moves = 0;
    const expose = (c              ) => {
      if (c.length) c.at(-1) .faceUp = true;
    };
    function apply(m      ) {
      if (m.kind === 'deal') {
        if (stock.length < 10 || columns.some((c) => !c.length)) throw Error('Invalid deal');
        for (const c of columns) c.push({ ...stock.pop() , faceUp: true });
      } else {
        const src = columns[m.column] ,
          dest = columns[m.to] ,
          top = dest.at(-1);
        const stack = src.splice(m.index);
        if (src === dest || !isSpiderMovableRun(stack) || (top && top.rank !== stack[0] .rank + 1))
          throw Error('Invalid drag');
        dest.push(...stack);
        expose(src);
      }
      for (const c of columns)
        while (c.length >= 13 && isSpiderCompleteRun(c.slice(-13))) {
          c.splice(-13);
          expose(c);
          runs++;
        }
    }
    while (moves < 400 && runs < 8) {
      const move = bot.next(visibleTable(columns, stock.length, runs, difficulty), style, policy);
      if (!move) break;
      apply(move);
      moves++;
    }
    const revealed = 44 - columns.flat().filter((c) => !c.faceUp).length;
    return { runs, moves, revealed };
  }
  function spiderArena(seed        , policy         ) {
    const { runs, revealed } = simulate(
      seed,
      seed % 5 === 0 ? 'hard' : seed % 5 === 1 ? 'normal' : 'easy',
      seed % 2 ? 'guard' : 'press',
      policy,
    );
    return runs * 100 + revealed * 3 + (runs === 8 ? 400 : 0);
  }

  /**
   * Reads an element whose presence is part of the caller's data contract.
   *
   * Keeping the bounds check here makes fixed-width vector/matrix access explicit
   * without scattering non-null assertions throughout numerical code.
   */
  function requiredNumberAt(values, index, label = 'numeric array') {
      const value = values[index];
      if (value === undefined) {
          throw new RangeError(`${label} is missing required element ${index} (length ${values.length}).`);
      }
      return value;
  }

  const EngineErrorCode = {
      EngineRecoveryFailed: 'E_ENGINE_RECOVERY_FAILED',
      ResourceOwnerReleased: 'E_RESOURCE_OWNER_RELEASED',
      ResourceUnrecoverable: 'E_RESOURCE_UNRECOVERABLE',
      RendererResourceNotReady: 'E_RENDERER_RESOURCE_NOT_READY',
      AssetDisposed: 'E_ASSET_DISPOSED',
      AssetHandleReleased: 'E_ASSET_HANDLE_RELEASED',
      AssetNotReady: 'E_ASSET_NOT_READY',
      AssetLoadFailed: 'E_ASSET_LOAD_FAILED',
      AssetInvalidData: 'E_ASSET_INVALID_DATA',
      AssetJobAborted: 'E_ASSET_JOB_ABORTED',
      WorkerProtocolInvalid: 'E_WORKER_PROTOCOL_INVALID',
      SceneDataInvalid: 'E_SCENE_DATA_INVALID',
      GameplayInvalidInput: 'E_GAMEPLAY_INVALID_INPUT',
      SceneFlowAborted: 'E_SCENE_FLOW_ABORTED',
      SceneFlowSuperseded: 'E_SCENE_FLOW_SUPERSEDED',
      PhysicsShapeCastUnsupported: 'E_PHYSICS_SHAPE_CAST_UNSUPPORTED',
      PhysicsQueryLimit: 'E_PHYSICS_QUERY_LIMIT',
      CharacterBodyOwnership: 'E_CHARACTER_BODY_OWNERSHIP',
      AudioCapabilityUnavailable: 'E_AUDIO_CAPABILITY_UNAVAILABLE',
      SessionDataInvalid: 'E_SESSION_DATA_INVALID',
      EditorImportFailed: 'E_EDITOR_IMPORT_FAILED',
      ComponentScriptExecutionDisabled: 'E_COMPONENT_SCRIPT_EXECUTION_DISABLED',
      ComponentScriptFailed: 'E_COMPONENT_SCRIPT_FAILED',
      GeometryInvalidParameter: 'E_GEOMETRY_INVALID_PARAMETER'};
  const ErrorDomain = {
      Engine: 'engine',
      Asset: 'asset',
      Component: 'component',
      Editor: 'editor',
      Worker: 'worker',
      Serialization: 'serialization',
      Script: 'script',
  };
  const ErrorRecovery = {
      Ignore: 'ignore',
      Retry: 'retry',
      ReleaseResource: 'release-resource',
      TerminateRuntime: 'terminate-runtime',
  };
  class EngineError extends Error {
      domain;
      code;
      recoverable;
      recovery;
      context;
      path;
      hint;
      docsPath;
      cause;
      constructor(code, message, options = {}) {
          super(message, { cause: options.cause });
          this.name = 'EngineError';
          this.domain = options.domain ?? inferDomain(code);
          this.code = code;
          this.recovery = options.recovery ?? inferRecovery(code);
          this.recoverable = options.recoverable ?? isRecoverableStrategy(this.recovery);
          this.context = options.context ?? {};
          this.path = options.path;
          this.hint = options.hint;
          this.docsPath = options.docsPath;
          this.cause = options.cause;
      }
      toJSON() {
          return serializeEngineError(this);
      }
  }
  function serializeEngineError(error, fallback = {}) {
      const normalized = error instanceof EngineError
          ? error
          : new EngineError(fallback.code ?? EngineErrorCode.WorkerProtocolInvalid, error instanceof Error ? error.message : fallback.message ?? String(error), { ...fallback.options, cause: error instanceof Error ? error : fallback.options?.cause });
      const serialized = {
          name: 'EngineError',
          domain: normalized.domain,
          code: normalized.code,
          message: normalized.message,
          recoverable: normalized.recoverable,
          recovery: normalized.recovery,
          context: sanitizeContext(normalized.context),
      };
      if (normalized.path !== undefined)
          serialized.path = normalized.path;
      if (normalized.hint !== undefined)
          serialized.hint = normalized.hint;
      if (normalized.docsPath !== undefined)
          serialized.docsPath = normalized.docsPath;
      if (normalized.stack !== undefined)
          serialized.stack = normalized.stack;
      const cause = serializeCause(normalized.cause);
      if (cause !== undefined)
          serialized.cause = cause;
      return serialized;
  }
  function isRecoverableStrategy(recovery) {
      return recovery === ErrorRecovery.Ignore || recovery === ErrorRecovery.Retry;
  }
  function inferDomain(code) {
      if (code.startsWith('E_ASSET_'))
          return ErrorDomain.Asset;
      if (code.startsWith('E_WORKER_'))
          return ErrorDomain.Worker;
      if (code === EngineErrorCode.SceneDataInvalid)
          return ErrorDomain.Serialization;
      if (code.startsWith('E_SESSION_') || code.startsWith('E_EDITOR_'))
          return ErrorDomain.Editor;
      if (code === EngineErrorCode.ComponentScriptExecutionDisabled || code === EngineErrorCode.ComponentScriptFailed)
          return ErrorDomain.Script;
      if (code.startsWith('E_COMPONENT_'))
          return ErrorDomain.Component;
      return ErrorDomain.Engine;
  }
  function inferRecovery(code) {
      if (code === EngineErrorCode.AudioCapabilityUnavailable)
          return ErrorRecovery.Ignore;
      if (code === EngineErrorCode.PhysicsShapeCastUnsupported || code === EngineErrorCode.PhysicsQueryLimit
          || code === EngineErrorCode.CharacterBodyOwnership)
          return ErrorRecovery.Ignore;
      if (code === EngineErrorCode.GameplayInvalidInput || code === EngineErrorCode.SceneFlowAborted
          || code === EngineErrorCode.SceneFlowSuperseded)
          return ErrorRecovery.Ignore;
      if (code === EngineErrorCode.SessionDataInvalid || code === EngineErrorCode.EditorImportFailed)
          return ErrorRecovery.Ignore;
      if (code === EngineErrorCode.AssetLoadFailed
          || code === EngineErrorCode.AssetNotReady
          || code === EngineErrorCode.AssetJobAborted
          || code === EngineErrorCode.EngineRecoveryFailed)
          return ErrorRecovery.Retry;
      if (code === EngineErrorCode.AssetDisposed
          || code === EngineErrorCode.AssetHandleReleased
          || code === EngineErrorCode.AssetInvalidData
          || code === EngineErrorCode.ResourceOwnerReleased
          || code === EngineErrorCode.ResourceUnrecoverable
          || code === EngineErrorCode.RendererResourceNotReady)
          return ErrorRecovery.ReleaseResource;
      return ErrorRecovery.TerminateRuntime;
  }
  function serializeCause(cause) {
      if (cause instanceof EngineError)
          return serializeEngineError(cause);
      if (cause instanceof Error) {
          return {
              name: cause.name,
              message: cause.message,
              ...(cause.stack === undefined ? {} : { stack: cause.stack }),
          };
      }
      return undefined;
  }
  function sanitizeContext(context) {
      const sanitized = {};
      for (const [key, value] of Object.entries(context)) {
          try {
              sanitized[key] = structuredClone(value);
          }
          catch {
              sanitized[key] = describeValue(value);
          }
      }
      return sanitized;
  }
  function describeValue(value) {
      if (value === null)
          return 'null';
      if (Array.isArray(value))
          return 'array';
      return typeof value;
  }

  /** Indexed binary heap with a deterministic cell-index tie break. */
  class NavigationHeap {
      _fScore;
      _heap;
      _heapPosition;
      _heapSize = 0;
      constructor(_fScore) {
          this._fScore = _fScore;
          this._heap = new Int32Array(_fScore.length);
          this._heapPosition = new Int32Array(_fScore.length);
          this.reset();
      }
      get size() { return this._heapSize; }
      reset() { this._heapSize = 0; this._heapPosition.fill(-1); }
      pushOrDecrease(node) {
          let position = requiredNumberAt(this._heapPosition, node, 'Navigation heap positions');
          if (position < 0) {
              position = this._heapSize++;
              this._heap[position] = node;
              this._heapPosition[node] = position;
          }
          while (position > 0) {
              const parent = (position - 1) >> 1;
              const parentNode = requiredNumberAt(this._heap, parent, 'Navigation heap');
              if (this._compareHeapNodes(parentNode, node) <= 0)
                  break;
              this._heap[position] = parentNode;
              this._heapPosition[parentNode] = position;
              position = parent;
          }
          this._heap[position] = node;
          this._heapPosition[node] = position;
      }
      pop() {
          const result = requiredNumberAt(this._heap, 0, 'Navigation heap');
          this._heapPosition[result] = -1;
          this._heapSize--;
          if (this._heapSize === 0)
              return result;
          const last = requiredNumberAt(this._heap, this._heapSize, 'Navigation heap');
          let position = 0;
          while (true) {
              const left = position * 2 + 1;
              if (left >= this._heapSize)
                  break;
              const right = left + 1;
              let child = left;
              if (right < this._heapSize) {
                  const leftNode = requiredNumberAt(this._heap, left, 'Navigation heap');
                  const rightNode = requiredNumberAt(this._heap, right, 'Navigation heap');
                  if (this._compareHeapNodes(rightNode, leftNode) < 0)
                      child = right;
              }
              const childNode = requiredNumberAt(this._heap, child, 'Navigation heap');
              if (this._compareHeapNodes(last, childNode) <= 0)
                  break;
              this._heap[position] = childNode;
              this._heapPosition[childNode] = position;
              position = child;
          }
          this._heap[position] = last;
          this._heapPosition[last] = position;
          return result;
      }
      _compareHeapNodes(a, b) {
          return requiredNumberAt(this._fScore, a, 'Navigation scores')
              - requiredNumberAt(this._fScore, b, 'Navigation scores') || a - b;
      }
  }

  const DEFAULT_MAX_SLOPE = Math.PI / 4;
  const SQRT_HALF = Math.SQRT1_2;
  const EPSILON = 1e-6;
  /**
   * Internal Y-up heightfield implementation. The public NavMesh owns no search
   * or obstacle state and delegates through NavBackend.
   */
  class HeightfieldNavBackend {
      originX;
      originZ;
      cellSize;
      columns;
      rows;
      maxStepHeight;
      heights;
      walkable;
      clearance;
      _obstacles = new Map();
      _gScore;
      _fScore;
      _parent;
      _state;
      _open;
      _nodePath = [];
      constructor(options) {
          validateGridOptions(options);
          this.originX = options.origin[0];
          this.originZ = options.origin[1];
          this.cellSize = options.cellSize;
          this.columns = options.columns;
          this.rows = options.rows;
          this.maxStepHeight = options.maxStepHeight ?? options.cellSize * 0.75;
          const count = options.columns * options.rows;
          this.heights = new Float32Array(count);
          this.walkable = new Uint8Array(count);
          for (let i = 0; i < count; i++) {
              const height = requiredNumberAt(options.heights, i, 'NavMesh heights');
              this.heights[i] = height;
              this.walkable[i] = Number.isFinite(height)
                  && (options.walkable === undefined || requiredNumberAt(options.walkable, i, 'NavMesh walkable mask') !== 0)
                  ? 1
                  : 0;
          }
          this.clearance = computeStaticClearance(this.originX, this.originZ, this.cellSize, this.columns, this.rows, this.walkable);
          this._gScore = new Float64Array(count);
          this._fScore = new Float64Array(count);
          this._parent = new Int32Array(count);
          this._state = new Uint8Array(count);
          this._open = new NavigationHeap(this._fScore);
      }
      static fromGeometry(geometry, options) {
          validateBuildOptions(options);
          const triangles = collectTriangles(geometry, options.maxSlopeRadians ?? DEFAULT_MAX_SLOPE);
          if (triangles.length === 0)
              throw navigationParameterError('NavMesh geometry contains no complete finite triangles.');
          let minX = Infinity;
          let maxX = -Infinity;
          let minZ = Infinity;
          let maxZ = -Infinity;
          for (const triangle of triangles) {
              minX = Math.min(minX, triangle.minX);
              maxX = Math.max(maxX, triangle.maxX);
              minZ = Math.min(minZ, triangle.minZ);
              maxZ = Math.max(maxZ, triangle.maxZ);
          }
          const padding = options.boundsPadding ?? options.cellSize * 0.5;
          const originX = minX - padding;
          const originZ = minZ - padding;
          const columns = Math.max(1, Math.ceil((maxX - minX + padding * 2) / options.cellSize));
          const rows = Math.max(1, Math.ceil((maxZ - minZ + padding * 2) / options.cellSize));
          const heights = new Float32Array(columns * rows);
          const walkable = new Uint8Array(columns * rows);
          heights.fill(Number.NaN);
          for (let row = 0; row < rows; row++) {
              const z = originZ + (row + 0.5) * options.cellSize;
              for (let column = 0; column < columns; column++) {
                  const x = originX + (column + 0.5) * options.cellSize;
                  let bestHeight = -Infinity;
                  let bestWalkable = false;
                  for (const triangle of triangles) {
                      if (x < triangle.minX - EPSILON || x > triangle.maxX + EPSILON
                          || z < triangle.minZ - EPSILON || z > triangle.maxZ + EPSILON)
                          continue;
                      const sample = sampleTriangleHeightXZ(triangle, x, z);
                      if (sample === null || sample <= bestHeight)
                          continue;
                      bestHeight = sample;
                      bestWalkable = triangle.walkable;
                  }
                  if (bestHeight === -Infinity)
                      continue;
                  const index = row * columns + column;
                  heights[index] = bestHeight;
                  walkable[index] = bestWalkable ? 1 : 0;
              }
          }
          return new HeightfieldNavBackend({
              origin: [originX, originZ],
              cellSize: options.cellSize,
              columns,
              rows,
              heights,
              walkable,
              ...(options.maxStepHeight === undefined ? {} : { maxStepHeight: options.maxStepHeight }),
          });
      }
      get obstacleCount() { return this._obstacles.size; }
      setObstacle(obstacle) {
          const x = pointValue(obstacle.position, 0, 'NavMesh obstacle position');
          const z = pointValue(obstacle.position, 2, 'NavMesh obstacle position');
          if (!isObstacleId(obstacle.id) || !Number.isFinite(x) || !Number.isFinite(z)
              || !Number.isFinite(obstacle.radius) || obstacle.radius < 0) {
              throw navigationParameterError('NavMesh obstacle id, position, and radius must be finite and valid.');
          }
          this._obstacles.set(obstacle.id, {
              id: obstacle.id,
              x,
              z,
              radius: obstacle.radius,
              enabled: obstacle.enabled ?? true,
          });
          return this;
      }
      removeObstacle(id) { return this._obstacles.delete(id); }
      clearObstacles() { this._obstacles.clear(); }
      isPositionWalkable(position, options) {
          validateAgentOptions(options);
          const x = pointValue(position, 0, 'NavMesh position');
          const z = pointValue(position, 2, 'NavMesh position');
          const cell = this._cellAt(x, z);
          if (cell < 0 || !this._isCellAllowed(cell, options))
              return false;
          return this._distanceToCellCenterSquared(cell, x, z) <= this.cellSize * this.cellSize * 0.5 + EPSILON;
      }
      sampleSurface(position, options, out) {
          validateAgentOptions(options);
          if (out.length < 3)
              throw navigationParameterError('NavMesh output point requires at least three elements.');
          const x = pointValue(position, 0, 'NavMesh surface sample');
          const z = pointValue(position, 2, 'NavMesh surface sample');
          const cell = this._cellAt(x, z);
          if (cell < 0 || !this._isCellAllowed(cell, options))
              return null;
          out[0] = x;
          out[1] = requiredNumberAt(this.heights, cell, 'NavMesh heights');
          out[2] = z;
          return out;
      }
      /** Projects a point to the closest cell available to the supplied agent. */
      projectPoint(position, options, out) {
          validateAgentOptions(options);
          const x = pointValue(position, 0, 'NavMesh project point');
          const z = pointValue(position, 2, 'NavMesh project point');
          const cell = this._findClosestAllowedCell(x, z, options);
          if (cell < 0)
              return null;
          this._writeCellPoint(cell, out);
          return out;
      }
      findPath(start, target, options, out) {
          validateAgentOptions(options);
          out.reset();
          const startX = pointValue(start, 0, 'NavMesh path start');
          const startZ = pointValue(start, 2, 'NavMesh path start');
          const targetX = pointValue(target, 0, 'NavMesh path target');
          const targetY = pointValue(target, 1, 'NavMesh path target');
          const targetZ = pointValue(target, 2, 'NavMesh path target');
          out.requestedTarget.set([targetX, targetY, targetZ]);
          const startCell = this._findClosestAllowedCell(startX, startZ, options);
          if (startCell < 0)
              return out;
          const directTargetCell = this._cellAt(targetX, targetZ);
          const requestedTargetAllowed = directTargetCell >= 0 && this._isCellAllowed(directTargetCell, options);
          const goalCell = requestedTargetAllowed
              ? directTargetCell
              : this._findClosestAllowedCell(targetX, targetZ, options);
          if (goalCell < 0)
              return out;
          this._beginSearch(startCell, goalCell);
          let bestCell = startCell;
          let bestDistance = this._distanceToCellCenterSquared(startCell, targetX, targetZ);
          let reachedGoal = false;
          while (this._open.size > 0) {
              const current = this._open.pop();
              this._state[current] = 2;
              out.visitedNodeCount++;
              const targetDistance = this._distanceToCellCenterSquared(current, targetX, targetZ);
              if (targetDistance < bestDistance) {
                  bestDistance = targetDistance;
                  bestCell = current;
              }
              if (current === goalCell) {
                  bestCell = current;
                  reachedGoal = true;
                  break;
              }
              this._visitNeighbours(current, goalCell, options);
          }
          const resolvedCell = reachedGoal ? goalCell : bestCell;
          this._reconstructPath(startCell, resolvedCell);
          this._writePath(startX, startZ, targetX, targetZ, requestedTargetAllowed && reachedGoal, options, out);
          out.status = requestedTargetAllowed && reachedGoal ? 'complete' : 'partial';
          const lastOffset = (out.pointCount - 1) * 3;
          out.resolvedTarget[0] = requiredNumberAt(out.points, lastOffset, 'NavMesh result points');
          out.resolvedTarget[1] = requiredNumberAt(out.points, lastOffset + 1, 'NavMesh result points');
          out.resolvedTarget[2] = requiredNumberAt(out.points, lastOffset + 2, 'NavMesh result points');
          return out;
      }
      _beginSearch(startCell, goalCell) {
          this._gScore.fill(Infinity);
          this._fScore.fill(Infinity);
          this._parent.fill(-1);
          this._state.fill(0);
          this._open.reset();
          this._gScore[startCell] = 0;
          this._fScore[startCell] = this._heuristic(startCell, goalCell);
          this._state[startCell] = 1;
          this._open.pushOrDecrease(startCell);
      }
      _visitNeighbours(current, goal, options) {
          const column = current % this.columns;
          const row = Math.floor(current / this.columns);
          for (let dz = -1; dz <= 1; dz++) {
              for (let dx = -1; dx <= 1; dx++) {
                  if (dx === 0 && dz === 0)
                      continue;
                  const nextColumn = column + dx;
                  const nextRow = row + dz;
                  if (nextColumn < 0 || nextColumn >= this.columns || nextRow < 0 || nextRow >= this.rows)
                      continue;
                  const next = nextRow * this.columns + nextColumn;
                  if (this._state[next] === 2 || !this._canTransition(current, next, options))
                      continue;
                  if (dx !== 0 && dz !== 0) {
                      const horizontal = row * this.columns + nextColumn;
                      const vertical = nextRow * this.columns + column;
                      if (!this._canTransition(current, horizontal, options)
                          || !this._canTransition(current, vertical, options))
                          continue;
                  }
                  const currentScore = requiredNumberAt(this._gScore, current, 'NavMesh gScore');
                  const tentative = currentScore + (dx === 0 || dz === 0 ? 1 : Math.SQRT2);
                  if (tentative >= requiredNumberAt(this._gScore, next, 'NavMesh gScore'))
                      continue;
                  this._parent[next] = current;
                  this._gScore[next] = tentative;
                  this._fScore[next] = tentative + this._heuristic(next, goal);
                  this._state[next] = 1;
                  this._open.pushOrDecrease(next);
              }
          }
      }
      _canTransition(from, to, options) {
          if (!this._isCellAllowed(to, options))
              return false;
          const maxStep = options.maxStepHeight ?? this.maxStepHeight;
          return Math.abs(requiredNumberAt(this.heights, from, 'NavMesh heights')
              - requiredNumberAt(this.heights, to, 'NavMesh heights')) <= maxStep + EPSILON;
      }
      _isCellAllowed(cell, options) {
          if (requiredNumberAt(this.walkable, cell, 'NavMesh walkable mask') === 0)
              return false;
          if (requiredNumberAt(this.clearance, cell, 'NavMesh clearance') + EPSILON < options.radius)
              return false;
          const x = this._cellX(cell);
          const z = this._cellZ(cell);
          const ignored = options.ignoreObstacleIds;
          for (const obstacle of this._obstacles.values()) {
              if (!obstacle.enabled || includesObstacleId(ignored, obstacle.id))
                  continue;
              const radius = options.radius + obstacle.radius;
              const dx = x - obstacle.x;
              const dz = z - obstacle.z;
              if (dx * dx + dz * dz < radius * radius - EPSILON)
                  return false;
          }
          return true;
      }
      _cellAt(x, z) {
          const column = Math.floor((x - this.originX) / this.cellSize);
          const row = Math.floor((z - this.originZ) / this.cellSize);
          if (column < 0 || column >= this.columns || row < 0 || row >= this.rows)
              return -1;
          return row * this.columns + column;
      }
      _findClosestAllowedCell(x, z, options) {
          const direct = this._cellAt(x, z);
          if (direct >= 0 && this._isCellAllowed(direct, options))
              return direct;
          let best = -1;
          let bestDistance = Infinity;
          const count = this.columns * this.rows;
          for (let cell = 0; cell < count; cell++) {
              if (!this._isCellAllowed(cell, options))
                  continue;
              const distance = this._distanceToCellCenterSquared(cell, x, z);
              if (distance < bestDistance) {
                  bestDistance = distance;
                  best = cell;
              }
          }
          return best;
      }
      _reconstructPath(start, end) {
          this._nodePath.length = 0;
          let current = end;
          this._nodePath.push(current);
          while (current !== start) {
              current = requiredNumberAt(this._parent, current, 'NavMesh parent table');
              if (current < 0)
                  break;
              this._nodePath.push(current);
          }
          this._nodePath.reverse();
      }
      /** Walk each grid boundary between actual waypoints, including both sides of a diagonal corner. */
      _canTraverseSegment(x0, z0, x1, z1, options) {
          let cell = this._cellAt(x0, z0);
          const goal = this._cellAt(x1, z1);
          const lastColumn = goal % this.columns, lastRow = Math.floor(goal / this.columns);
          let column = cell % this.columns, row = Math.floor(cell / this.columns);
          const dx = x1 - x0, dz = z1 - z0, sx = Math.sign(dx), sz = Math.sign(dz);
          while (cell !== goal) {
              const tx = column === lastColumn ? Infinity :
                  (this.originX + (column + (sx > 0 ? 1 : 0)) * this.cellSize - x0) / dx;
              const tz = row === lastRow ? Infinity :
                  (this.originZ + (row + (sz > 0 ? 1 : 0)) * this.cellSize - z0) / dz;
              const crossX = tx <= tz + 1e-12, crossZ = tz <= tx + 1e-12;
              if (crossX && crossZ && (!this._canTransition(cell, cell + sx, options)
                  || !this._canTransition(cell, cell + sz * this.columns, options)))
                  return false;
              if (crossX)
                  column += sx;
              if (crossZ)
                  row += sz;
              const next = row * this.columns + column;
              if (!this._canTransition(cell, next, options))
                  return false;
              cell = next;
          }
          return true;
      }
      _writePath(startX, startZ, targetX, targetZ, exactTarget, options, out) {
          const path = this._nodePath;
          const first = requiredNumberAt(path, 0, 'NavMesh path'), last = requiredNumberAt(path, path.length - 1, 'NavMesh path');
          const directStart = this._cellAt(startX, startZ) === first;
          let x = directStart ? startX : this._cellX(first), z = directStart ? startZ : this._cellZ(first);
          out.writePoint(0, x, requiredNumberAt(this.heights, first, 'NavMesh heights'), z);
          // The original cell centres remain available when a shortcut to the requested endpoint is blocked.
          const end = exactTarget ? path.length : path.length - 1;
          for (let i = 0; i <= end;) {
              let next = end;
              for (; next > i; next--) {
                  const cell = path[next] ?? last;
                  const nx = next === path.length ? targetX : this._cellX(cell);
                  const nz = next === path.length ? targetZ : this._cellZ(cell);
                  if (this._canTraverseSegment(x, z, nx, nz, options))
                      break;
              }
              const cell = path[next] ?? last;
              const nx = next === path.length ? targetX : this._cellX(cell);
              const nz = next === path.length ? targetZ : this._cellZ(cell);
              if (nx !== x || nz !== z)
                  out.writePoint(out.pointCount, nx, requiredNumberAt(this.heights, cell, 'NavMesh heights'), nz);
              x = nx;
              z = nz;
              i = next + 1;
          }
      }
      _heuristic(a, b) {
          const ax = a % this.columns;
          const az = Math.floor(a / this.columns);
          const bx = b % this.columns;
          const bz = Math.floor(b / this.columns);
          const dx = Math.abs(ax - bx);
          const dz = Math.abs(az - bz);
          return Math.max(dx, dz) + (Math.SQRT2 - 1) * Math.min(dx, dz);
      }
      _cellX(cell) { return this.originX + (cell % this.columns + 0.5) * this.cellSize; }
      _cellZ(cell) { return this.originZ + (Math.floor(cell / this.columns) + 0.5) * this.cellSize; }
      _distanceToCellCenterSquared(cell, x, z) {
          const dx = this._cellX(cell) - x;
          const dz = this._cellZ(cell) - z;
          return dx * dx + dz * dz;
      }
      _writeCellPoint(cell, out) {
          if (out.length < 3)
              throw navigationParameterError('NavMesh output point requires at least three elements.');
          out[0] = this._cellX(cell);
          out[1] = requiredNumberAt(this.heights, cell, 'NavMesh heights');
          out[2] = this._cellZ(cell);
      }
  }
  function validateGridOptions(options) {
      if (!Number.isFinite(options.origin[0]) || !Number.isFinite(options.origin[1])
          || !Number.isFinite(options.cellSize) || options.cellSize <= 0
          || !Number.isInteger(options.columns) || options.columns <= 0
          || !Number.isInteger(options.rows) || options.rows <= 0
          || !Number.isFinite(options.maxStepHeight ?? options.cellSize * 0.75)
          || (options.maxStepHeight ?? 0) < 0) {
          throw navigationParameterError('NavMesh grid dimensions, origin, cell size, and step height must be finite and valid.');
      }
      const count = options.columns * options.rows;
      if (options.heights.length !== count || (options.walkable !== undefined && options.walkable.length !== count)) {
          throw navigationParameterError(`NavMesh grid arrays must contain exactly ${count} cells.`);
      }
  }
  function validateBuildOptions(options) {
      const slope = options.maxSlopeRadians ?? DEFAULT_MAX_SLOPE;
      if (!Number.isFinite(options.cellSize) || options.cellSize <= 0
          || !Number.isFinite(slope) || slope < 0 || slope >= Math.PI * 0.5
          || !Number.isFinite(options.maxStepHeight ?? options.cellSize * 0.75)
          || (options.maxStepHeight ?? 0) < 0
          || !Number.isFinite(options.boundsPadding ?? 0) || (options.boundsPadding ?? 0) < 0) {
          throw navigationParameterError('NavMesh build options must use positive cell size and valid slope, step, and padding values.');
      }
  }
  function validateAgentOptions(options) {
      if (!Number.isFinite(options.radius) || options.radius < 0
          || !Number.isFinite(options.maxStepHeight ?? 0) || (options.maxStepHeight ?? 0) < 0) {
          throw navigationParameterError('NavMesh agent radius and optional step height must be finite and non-negative.');
      }
  }
  function collectTriangles(geometry, maxSlopeRadians) {
      const result = [];
      const positions = geometry.positions;
      const indices = geometry.indices;
      const triangleCount = indices ? Math.floor(indices.length / 3) : Math.floor(positions.length / 9);
      const minNormalY = Math.cos(maxSlopeRadians);
      for (let triangle = 0; triangle < triangleCount; triangle++) {
          const ia = indices ? requiredNumberAt(indices, triangle * 3, 'NavMesh geometry indices') : triangle * 3;
          const ib = indices ? requiredNumberAt(indices, triangle * 3 + 1, 'NavMesh geometry indices') : triangle * 3 + 1;
          const ic = indices ? requiredNumberAt(indices, triangle * 3 + 2, 'NavMesh geometry indices') : triangle * 3 + 2;
          const ax = requiredNumberAt(positions, ia * 3, 'NavMesh geometry positions');
          const ay = requiredNumberAt(positions, ia * 3 + 1, 'NavMesh geometry positions');
          const az = requiredNumberAt(positions, ia * 3 + 2, 'NavMesh geometry positions');
          const bx = requiredNumberAt(positions, ib * 3, 'NavMesh geometry positions');
          const by = requiredNumberAt(positions, ib * 3 + 1, 'NavMesh geometry positions');
          const bz = requiredNumberAt(positions, ib * 3 + 2, 'NavMesh geometry positions');
          const cx = requiredNumberAt(positions, ic * 3, 'NavMesh geometry positions');
          const cy = requiredNumberAt(positions, ic * 3 + 1, 'NavMesh geometry positions');
          const cz = requiredNumberAt(positions, ic * 3 + 2, 'NavMesh geometry positions');
          if (![ax, ay, az, bx, by, bz, cx, cy, cz].every(Number.isFinite))
              continue;
          const e1x = bx - ax;
          const e1y = by - ay;
          const e1z = bz - az;
          const e2x = cx - ax;
          const e2y = cy - ay;
          const e2z = cz - az;
          const nx = e1y * e2z - e1z * e2y;
          const ny = e1z * e2x - e1x * e2z;
          const nz = e1x * e2y - e1y * e2x;
          const normalLength = Math.hypot(nx, ny, nz);
          if (normalLength < EPSILON)
              continue;
          result.push({
              ax, ay, az, bx, by, bz, cx, cy, cz,
              minX: Math.min(ax, bx, cx),
              maxX: Math.max(ax, bx, cx),
              minZ: Math.min(az, bz, cz),
              maxZ: Math.max(az, bz, cz),
              walkable: Math.abs(ny) / normalLength >= minNormalY,
          });
      }
      return result;
  }
  function sampleTriangleHeightXZ(triangle, x, z) {
      const v0x = triangle.bx - triangle.ax;
      const v0z = triangle.bz - triangle.az;
      const v1x = triangle.cx - triangle.ax;
      const v1z = triangle.cz - triangle.az;
      const v2x = x - triangle.ax;
      const v2z = z - triangle.az;
      const denominator = v0x * v1z - v1x * v0z;
      if (Math.abs(denominator) < EPSILON)
          return null;
      const u = (v2x * v1z - v1x * v2z) / denominator;
      const v = (v0x * v2z - v2x * v0z) / denominator;
      if (u < -EPSILON || v < -EPSILON || u + v > 1 + EPSILON)
          return null;
      return triangle.ay + u * (triangle.by - triangle.ay) + v * (triangle.cy - triangle.ay);
  }
  function computeStaticClearance(originX, originZ, cellSize, columns, rows, walkable) {
      const result = new Float32Array(columns * rows);
      const blocked = [];
      for (let i = 0; i < walkable.length; i++) {
          if (requiredNumberAt(walkable, i, 'NavMesh walkable mask') === 0)
              blocked.push(i);
      }
      const maxX = originX + columns * cellSize;
      const maxZ = originZ + rows * cellSize;
      for (let cell = 0; cell < walkable.length; cell++) {
          if (requiredNumberAt(walkable, cell, 'NavMesh walkable mask') === 0) {
              result[cell] = 0;
              continue;
          }
          const x = originX + (cell % columns + 0.5) * cellSize;
          const z = originZ + (Math.floor(cell / columns) + 0.5) * cellSize;
          let clearance = Math.min(x - originX, maxX - x, z - originZ, maxZ - z);
          for (const blockedCell of blocked) {
              const bx = originX + (blockedCell % columns + 0.5) * cellSize;
              const bz = originZ + (Math.floor(blockedCell / columns) + 0.5) * cellSize;
              const dx = Math.max(Math.abs(x - bx) - cellSize * 0.5, 0);
              const dz = Math.max(Math.abs(z - bz) - cellSize * 0.5, 0);
              clearance = Math.min(clearance, Math.hypot(dx, dz));
              if (clearance <= 0)
                  break;
          }
          result[cell] = Math.max(0, clearance - cellSize * SQRT_HALF * 0.05);
      }
      return result;
  }
  function pointValue(point, index, label) {
      const value = requiredNumberAt(point, index, label);
      if (!Number.isFinite(value))
          throw navigationParameterError(`${label} must contain finite coordinates.`);
      return value;
  }
  function includesObstacleId(values, id) {
      if (!values)
          return false;
      return Array.isArray(values)
          ? values.includes(id)
          : values.has(id);
  }
  function isObstacleId(value) {
      return (typeof value === 'number' && Number.isFinite(value)) || (typeof value === 'string' && value.length > 0);
  }
  function navigationParameterError(message) {
      return new EngineError(EngineErrorCode.GeometryInvalidParameter, message, {
          path: 'navigation',
          hint: 'Validate NavMesh geometry, grid dimensions, and agent/obstacle settings before building or querying.',
          docsPath: 'errors/E_GEOMETRY_INVALID_PARAMETER',
      });
  }

  const INTERNAL_BACKEND = Symbol('NavMesh.internalBackend');
  /** Reusable typed-array result for allocation-free steady-state path queries. */
  class NavMeshPath {
      points = new Float32Array(24);
      pointCount = 0;
      status = 'invalid-start';
      visitedNodeCount = 0;
      requestedTarget = new Float32Array(3);
      resolvedTarget = new Float32Array(3);
      get reachedTarget() { return this.status === 'complete'; }
      reset() {
          this.pointCount = 0;
          this.status = 'invalid-start';
          this.visitedNodeCount = 0;
          this.requestedTarget.fill(0);
          this.resolvedTarget.fill(0);
          return this;
      }
      writePoint(index, x, y, z) {
          this.ensurePointCapacity(index + 1);
          const offset = index * 3;
          this.points[offset] = x;
          this.points[offset + 1] = y;
          this.points[offset + 2] = z;
          if (index >= this.pointCount)
              this.pointCount = index + 1;
      }
      ensurePointCapacity(pointCount) {
          const required = pointCount * 3;
          if (required <= this.points.length)
              return;
          let capacity = this.points.length;
          while (capacity < required)
              capacity *= 2;
          const next = new Float32Array(capacity);
          next.set(this.points.subarray(0, this.pointCount * 3));
          this.points = next;
      }
  }
  /**
   * Terrain-oriented, Y-up navigation mesh.
   *
   * Geometry is rasterized once. Agent radius and dynamic circular obstacles are
   * applied at query time, so differently sized agents share the same mesh.
   */
  class NavMesh {
      originX;
      originZ;
      cellSize;
      columns;
      rows;
      maxStepHeight;
      heights;
      walkable;
      clearance;
      _backend;
      constructor(options) {
          const binding = isInternalBackendOptions(options)
              ? options[INTERNAL_BACKEND]
              : createHeightfieldBinding(new HeightfieldNavBackend(options));
          const { backend, compatibilityView } = binding;
          this._backend = backend;
          this.originX = compatibilityView.originX;
          this.originZ = compatibilityView.originZ;
          this.cellSize = compatibilityView.cellSize;
          this.columns = compatibilityView.columns;
          this.rows = compatibilityView.rows;
          this.maxStepHeight = compatibilityView.maxStepHeight;
          this.heights = compatibilityView.heights;
          this.walkable = compatibilityView.walkable;
          this.clearance = compatibilityView.clearance;
      }
      static fromGeometry(geometry, options) {
          const backend = HeightfieldNavBackend.fromGeometry(geometry, options);
          return createNavMeshFacade(backend, backend);
      }
      get obstacleCount() { return this._backend.obstacleCount; }
      setObstacle(obstacle) {
          this._backend.setObstacle(obstacle);
          return this;
      }
      removeObstacle(id) { return this._backend.removeObstacle(id); }
      clearObstacles() { this._backend.clearObstacles(); }
      isPositionWalkable(position, options) {
          return this._backend.isPositionWalkable(position, options);
      }
      /**
       * Samples the navigation surface directly below/above the supplied X/Z.
       *
       * Unlike projectPoint(), this never searches another cell. A null result is
       * therefore an explicit local "no support" signal for holes, boundaries,
       * agent-clearance failures, and dynamic obstacles. X/Z are preserved in the
       * output so locomotion code can combine the sampled Y with continuous motion.
       */
      sampleSurface(position, options, out = new Float32Array(3)) {
          return this._backend.sampleSurface(position, options, out);
      }
      /** Projects a point to the closest cell available to the supplied agent. */
      projectPoint(position, options, out = new Float32Array(3)) {
          return this._backend.projectPoint(position, options, out);
      }
      findPath(start, target, options, out = new NavMeshPath()) {
          return this._backend.findPath(start, target, options, out);
      }
  }
  function createNavMeshFacade(backend, compatibilityView) {
      return new NavMesh({
          [INTERNAL_BACKEND]: { backend, compatibilityView },
      });
  }
  function createHeightfieldBinding(backend) {
      return { backend, compatibilityView: backend };
  }
  function isInternalBackendOptions(options) {
      return INTERNAL_BACKEND in options;
  }

  const p = (x        , z        , y = 0)       => ({ x, y, z });
  function arena(id       , width        , depth        )           {
    return { id, title: id === 'dust-route' ? '沙城 / DUST ROUTE' : '冰域 / ICE ARENA',
      subtitle: id === 'dust-route' ? '沙城路线 · 楼梯高台与攀跳箱组' : 'Iceworld 四掩体布局 · 原创竞技场',
      width, depth, blocks: [], spawns: [[], []], routes: [], areas: [] };
  }
  function block(m          , x        , z        , w        , d        , h = 5, kind                = 'wall', y = h / 2)       {
    m.blocks.push({ x, y, z, w, d, h, kind, solid: true });
  }
  function boundary(m          )       {
    block(m, 0, -m.depth / 2, m.width + 2, 1.2, 7);
    block(m, 0, m.depth / 2, m.width + 2, 1.2, 7);
    block(m, -m.width / 2, 0, 1.2, m.depth, 7);
    block(m, m.width / 2, 0, 1.2, m.depth, 7);
  }
  function dust()           {
    const m = arena('dust-route', 72, 64); boundary(m);
    // B tunnels west, open middle, long A east, short A and two sites north.
    block(m, -23, 10, 6, 26, 6); block(m, -12, 19, 10, 9, 6);
    block(m, -11, 1, 10, 15, 6); block(m, -23, -17, 6, 12, 6);
    block(m, -13, -24, 14, 3, 5); block(m, 4, -10, 3, 16, 6);
    block(m, 14, 17, 10, 8, 6); block(m, 22, 2, 6, 20, 6);
    block(m, 14, -15, 10, 4, 5); block(m, 23, -27, 14, 3, 5);
    // Mid doors leave a traversable, sight-breaking central gap.
    block(m, -4.4, -7, 3.8, 1, 3.5, 'door'); block(m, 2.2, -5, 2.4, 1, 3.5, 'door');
    // Tunnel roof is solid above the player, but never blocks navigation on the floor.
    block(m, -30, 7, 6.5, 24, .5, 'wall', 4.3);
    block(m, -30, -8, 6.5, 5, .5, 'wall', 4.3);
    // A terrace has a long stair approach; short A is a second, lower fighting level.
    block(m,29,-16,10,12,1.8,'platform');
    for(let i=0;i<10;i++)block(m,29.5,-4.3-i*.6,4.5,.6,(i+1)*.18,'stair');
    block(m,11.5,-6,8,4,1.44,'platform');
    for(let i=0;i<8;i++)block(m,11,-0.25-i*.5,3.5,.5,(i+1)*.18,'stair');
    // Waist-high parapets preserve views and cover without closing the stair entrances.
    block(m,33.8,-16,.4,12,.85,'wall',2.225);
    block(m,25,-21.8,2,.4,.85,'wall',2.225);
    for (const [x,z,w,d,h] of [[-29,-24,3,3,2.2],[-18,-13,2.5,3,1.6],[-5,8,3,3,1.8],[8,10,3,3,2.5],[19,-22,3,3,1.8],[30,9,2.5,3,1.8],[1,24,3,2,1.4]]         ) block(m,x,z,w,d,h,'crate');
    block(m,28,-19,2.7,2.7,1.4,'crate',2.5);
    // Each rise is below the jump apex; none can be climbed merely by walking.
    for(const [x,z,w,d,h] of [[-31.5,-20.7,1.6,1.6,.65],[-30.2,-22.1,1.8,1.8,1.3],[3.1,23.8,1.5,1.5,.7],[4.1,22.2,1.8,1.8,1.4],[5.3,20.6,2,2,2.1]]         )block(m,x,z,w,d,h,'crate');
    m.spawns = [Array.from({length:5},(_,i)=>p(-8+i*3,27)),Array.from({length:5},(_,i)=>p(-6+i*3,-28))];
    m.routes = [p(-30,20),p(-30,-4),p(-28,-19),p(-17,-18),p(-5,-17),p(0,5),p(8,1),p(13,-6,1.44),p(31,-14,1.8),p(30,20),p(20,27)];
    m.areas = [{name:'T 出生点',x:0,z:27,radius:10},{name:'B 区',x:-28,z:-22,radius:12},{name:'B 洞',x:-30,z:6,radius:10},{name:'中门',x:0,z:0,radius:12},{name:'A 大道',x:30,z:10,radius:16},{name:'A 区',x:26,z:-20,radius:12},{name:'CT 出生点',x:0,z:-27,radius:10}];
    return m;
  }
  function ice()           {
    const m = arena('ice-arena', 36, 36); boundary(m);
    for(const x of [-7,7]) for(const z of [-6,6]) block(m,x,z,7,7,3.2,'ice');
    block(m,0,0,2,2,1.15,'crate');
    m.spawns = [Array.from({length:5},(_,i)=>p(-12+i*6,14)),Array.from({length:5},(_,i)=>p(-12+i*6,-14))];
    m.routes = [p(-14,0),p(0,-7),p(14,0),p(0,7),p(-13,-12),p(13,12)];
    m.areas = [{name:'南侧出生点',x:0,z:14,radius:8},{name:'北侧出生点',x:0,z:-14,radius:8},{name:'中央交战区',x:0,z:0,radius:24}];
    return m;
  }
  function outpost()          {
    const m=arena('swarm-outpost',84,88);boundary(m);m.title='虫潮 / LAST OUTPOST';m.subtitle='合作坚守 · 守住反应堆五分钟 · 攻击精英发光弱点';
    // Broken canyon approaches converge on three entrances to a raised firing line.
    for(const [x,z,w,d,h] of [[-31,-29,9,10,6],[30,-31,10,8,7],[-17,-18,6,5,3.5],[18,-21,7,5,4],[-31,8,8,11,7],[31,8,8,11,7],[-26,30,8,12,8],[26,30,8,12,8]]         )block(m,x,z,w,d,h,'rock');
    for(const [x,w] of [[-20,10],[-7,6],[7,6],[20,10]]         )block(m,x,3,w,1.4,1.05);
    for(const x of [-16,16]){
      block(m,x,12,6,8,1.8,'platform');
      for(let i=0;i<10;i++)block(m,x,21.7-i*.6,3.4,.6,(i+1)*.18,'stair');
      block(m,x+(x<0?-3:3),12,.4,8,.8,'wall',2.2);
    }
    block(m,0,21,3.8,3.8,3.2,'core');
    for(const x of [-7,7])block(m,x,21,1.8,1.4,1,'crate');
    block(m,-11,33,12,5,4);block(m,11,33,12,5,4);
    m.spawns=[Array.from({length:5},(_,i)=>p(-12+i*6,12)),Array.from({length:5},(_,i)=>p(-12+i*6,27))];
    m.routes=[p(-12,8),p(0,8),p(12,8),p(-22,-3),p(22,-3),p(-7,18),p(7,18),p(-16,12,1.8),p(16,12,1.8)];
    m.areas=[{name:'反应堆',x:0,z:21,radius:5},{name:'补给站',x:-7,z:21,radius:4},{name:'补给站',x:7,z:21,radius:4},{name:'前沿防线',x:0,z:7,radius:25},{name:'虫群峡谷',x:0,z:-24,radius:35}];return m;
  }
  const MAPS$1                          = { 'dust-route': dust(), 'ice-arena': ice(), 'swarm-outpost':outpost() };

  const STEP$1 = 1 / 60, RADIUS = .32, HEIGHT = 1.75, STEP_HEIGHT = .28;
  function random$2(m      )        { m.seed = (Math.imul(m.seed,1664525)+1013904223)>>>0; return m.seed/4294967296; }
  function direction$1(yaw       ,pitch       )      { const c=Math.cos(pitch);return {x:-Math.sin(yaw)*c,y:Math.sin(pitch),z:-Math.cos(yaw)*c}; }
  function eye(p        )      { return {x:p.pos.x,y:p.pos.y+(p.crouch?1.05:1.57),z:p.pos.z}; }
  function inside(pos     ,b      ,r=0)         { return Math.abs(pos.x-b.x)<b.w/2+r && Math.abs(pos.z-b.z)<b.d/2+r; }
  function obstructed(map         ,pos     ,r=RADIUS,height=HEIGHT)         {
    return Math.abs(pos.x)>map.width/2-r-.6 || Math.abs(pos.z)>map.depth/2-r-.6 || map.blocks.some(b=>b.solid && b.y-b.h/2<pos.y+height-.01 && b.y+b.h/2>pos.y+.035 && inside(pos,b,r));
  }
  /** Highest supporting top below the feet; also used for ledge landings and grounded jumps. */
  function groundHeight(map         ,pos     ,ceiling=pos.y+.06,r=RADIUS*.6)        {
    let floor=0;for(const b of map.blocks)if(b.solid&&inside(pos,b,r)&&b.y+b.h/2<=ceiling)floor=Math.max(floor,b.y+b.h/2);return floor;
  }
  function grounded(map         ,p                         )         {
    return p.vy<=0&&Math.abs(p.pos.y-groundHeight(map,p.pos))<.06;
  }
  /** Slab intersection, in world metres. Shared by hitscan, cover visibility and grenades. */
  function rayBox(origin     ,dir     ,b      ,limit=Infinity,padding=0)             {
    let near=0,far=limit;
    for(const [axis,size] of [['x','w'],['y','h'],['z','d']]         ) {
      const lo=b[axis]-b[size]/2-padding,hi=b[axis]+b[size]/2+padding,d=dir[axis],o=origin[axis];
      if(Math.abs(d)<1e-8){if(o<lo||o>hi)return null;continue;}
      const a=(lo-o)/d,c=(hi-o)/d;near=Math.max(near,Math.min(a,c));far=Math.min(far,Math.max(a,c));if(near>far)return null;
    }
    return near>=0&&near<=limit?near:null;
  }
  function coverDistance(map         ,origin     ,dir     ,limit       )        {
    let distance=limit;for(const b of map.blocks)if(b.solid){const t=rayBox(origin,dir,b,distance);if(t!==null)distance=t;}return distance;
  }
  function visible(map         ,from     ,to     )         {
    const d=Math.hypot(to.x-from.x,to.y-from.y,to.z-from.z);if(d<.001)return true;
    return coverDistance(map,from,{x:(to.x-from.x)/d,y:(to.y-from.y)/d,z:(to.z-from.z)/d},d)>=d-.05;
  }

  const GRENADE_TYPES = {
    he: { title:'手雷', key:'4', fuse:1.8, inventory:'grenades' },
    flash: { title:'闪光弹', key:'5', fuse:1.45, inventory:'flashbangs' },
    smoke: { title:'烟雾弹', key:'6', fuse:1.8, inventory:'smokeGrenades' },
  }         ;
                                                       
  const GRENADE_ORDER = ['he','flash','smoke']         ;
                                                               
  const SMOKE_SECONDS = 18, MAX_SMOKES = 12, MAX_GRENADES = 32;
  const clamp$1 = (n       ,a=0,b=1)=>Math.max(a,Math.min(b,n));
  const grenadeCount = (p        ,kind            )=>p[GRENADE_TYPES[kind].inventory];
  const smokeRadius = (cloud           )=>4.5*clamp$1(cloud.age/1.2,.04,1);
  const smokeOpacity = (cloud           )=>clamp$1(cloud.age/.65)*clamp$1((SMOKE_SECONDS-cloud.age)/2);

  /** Integrate the actual length inside growing ellipsoids, including observers inside smoke. */
  function smokeObscuration(m                     ,from     ,to     )        {
    const dx=to.x-from.x,dy=to.y-from.y,dz=to.z-from.z,distance=Math.hypot(dx,dy,dz);
    if(distance<1e-6)return 0;
    let density=0;
    for(const cloud of m.smokes){
      const r=smokeRadius(cloud),h=r*.65,ox=(from.x-cloud.pos.x)/r,oy=(from.y-cloud.pos.y-1.25)/h,oz=(from.z-cloud.pos.z)/r;
      const vx=dx/r,vy=dy/h,vz=dz/r,a=vx*vx+vy*vy+vz*vz,b=2*(ox*vx+oy*vy+oz*vz),c=ox*ox+oy*oy+oz*oz-1,disc=b*b-4*a*c;
      if(disc<=0)continue;
      const entry=clamp$1((-b-Math.sqrt(disc))/(2*a)),exit=clamp$1((-b+Math.sqrt(disc))/(2*a));
      density+=Math.max(0,exit-entry)*distance*1.7*smokeOpacity(cloud);
    }
    return 1-Math.exp(-density);
  }

  /** Walls are checked by the simulation before applying this distance/facing exposure. */
  function flashExposure(p        ,source     )        {
    const eyeY=p.pos.y+(p.crouch?1.05:1.57),dx=source.x-p.pos.x,dy=source.y-eyeY,dz=source.z-p.pos.z,distance=Math.hypot(dx,dy,dz);
    if(distance>=24)return 0;
    const facing=distance<.01?1:(-Math.sin(p.yaw)*Math.cos(p.pitch)*dx+Math.sin(p.pitch)*dy-Math.cos(p.yaw)*Math.cos(p.pitch)*dz)/distance;
    return clamp$1((24-distance)/18)*(.16+.84*clamp$1((facing+.15)/.85));
  }
  const flashOpacity = (p                                      )=>clamp$1(Math.min(p.flashStrength,p.flash/2));

  const HORIZONTAL_HALF_FOV = 55 * Math.PI / 180;
  const VERTICAL_HALF_FOV = 50 * Math.PI / 180;
  const SIGHT_RANGE = 55;

  function angleDiff(a        , b        )         {
    return Math.atan2(Math.sin(a - b), Math.cos(a - b));
  }

  function canSeeOpponent(match       , observer         , point      )          {
    const origin = eye(observer);
    const x = point.x - origin.x;
    const y = point.y - origin.y;
    const z = point.z - origin.z;
    const horizontal = Math.hypot(x, z);
    if (Math.hypot(horizontal, y) > SIGHT_RANGE) return false;
    if (horizontal > .001 && Math.abs(angleDiff(Math.atan2(-x, -z), observer.yaw)) > HORIZONTAL_HALF_FOV) return false;
    if (Math.abs(Math.atan2(y, horizontal) - observer.pitch) > VERTICAL_HALF_FOV) return false;
    return visible(match.map, origin, point) && smokeObscuration(match, origin, point) < .55;
  }

  /** A damage cue carries a direction from the impact, never the attacker's identity or location. */
  function noticeSideHit(victim         , incoming      , time        )       {
    if (victim.controller !== 'ai' || Math.hypot(incoming.x, incoming.z) < .001) return;
    const yaw = Math.atan2(incoming.x, incoming.z);
    if (Math.abs(angleDiff(yaw, victim.yaw)) > HORIZONTAL_HALF_FOV) {
      victim.hitBearing = { yaw, until: time + 1.25 };
      victim.target = -1;
      victim.think = 0;
    }
  }

  function turnTowardHit(player         , time        , dt        )                     {
    const bearing = player.hitBearing;
    if (!bearing) return;
    const remaining = angleDiff(bearing.yaw, player.yaw);
    if (time >= bearing.until || Math.abs(remaining) < .06) {
      delete player.hitBearing;
      return;
    }
    const turn = 5 * dt;
    return player.yaw + Math.max(-turn, Math.min(turn, remaining));
  }

  const WORM_PHASES=['warning','rise','track','windup','charge','aim','spit','dive']         ;
                                        
  const PHASE_TIME                     ={warning:2.5,rise:.65,track:2,windup:1.15,charge:.92,aim:1.7,spit:3.8,dive:1.15};
                                                                                   
  const BURST_RADIUS=4.4,POOL_RADIUS=2.25;
  function wormHeight(b     ){
    const t=Math.min(1,b.clock/PHASE_TIME[b.phase]);
    if(b.phase==='warning')return 0;
    if(b.phase==='rise')return 6.6*(1-(1-t)**3);
    if(b.phase==='dive')return 6.6*(1-t*t);
    if(b.phase==='windup')return 6.6-3.6*t;
    if(b.phase==='charge')return 3;
    if(b.phase==='aim')return 3+3.6*Math.min(1,t*3);
    return 6.6;
  }
  const planar=(a     ,b     )=>Math.hypot(a.x-b.x,a.z-b.z);
  function locate(m      ){
    const living=m.fighters.filter(p=>p.alive&&!p.protection);
    const target=living[Math.floor(random$2(m)*living.length)]?.pos??{x:0,z:8};
    // Keep the full body clear of cover, even when targeting a player on a ledge.
    for(let i=0;i<40;i++){
      const a=i*2.4,d=i*.24;
      const pos={x:target.x+Math.cos(a)*d,y:0,z:target.z+Math.sin(a)*d};
      if(!obstructed(m.map,pos,1.65,7))return pos;
    }
    return {x:0,y:0,z:8};
  }
  function spawnWorm(m      )     {
    const hp=12500;
    return {id:++m.serial,kind:'worm',phase:'warning',clock:0,struck:0,pos:locate(m),yaw:0,hp,maxHp:hp,
      attack:0,death:0,age:0,stun:0,lane:0,waypoint:0,poison:0};
  }
  function face(m      ,b     ){
    let target=m.swarm .core.pos,best=Infinity;
    for(const p of m.fighters){
      const d=planar(b.pos,p.pos);
      if(p.alive&&!p.protection&&d<best){target=p.pos;best=d;}
    }
    b.yaw=Math.atan2(b.pos.x-target.x,b.pos.z-target.z);
  }
  function spit(m      ,b     ){
    const s=m.swarm ;
    for(let i=0;i<8;i++){
      const dir=direction$1(b.yaw+(random$2(m)+i-4)*.22,0),d=3+random$2(m)*13;
      const pos={x:b.pos.x+dir.x*d,y:0,z:b.pos.z+dir.z*d};
      if(Math.abs(pos.x)>40||Math.abs(pos.z)>42)continue;
      pos.y=groundHeight(m.map,pos,9,0);
      s.pools.push({pos,origin:{...b.pos,y:5.4},age:0,flight:.62+d*.045});
    }
  }
  function tickWorm(m      ,dt       ,hit                                                     ){
    const s=m.swarm ;
    if(!s.boss&&m.remaining<=90.00001&&m.remaining>0)s.boss=spawnWorm(m);
    const b=s.boss;if(!b)return;
    if(!b.hp){b.death+=dt;return;}
    b.age+=dt;b.clock+=dt;
    if(b.phase==='track'||b.phase==='aim')face(m,b);
    if(b.phase==='charge'){
      const dir=direction$1(b.yaw,0),next={x:b.pos.x+dir.x*dt*21,y:0,z:b.pos.z+dir.z*dt*21};
      if(!obstructed(m.map,next,1.42,3))b.pos=next;
      else b.clock=PHASE_TIME.charge;
      for(const p of m.fighters)if(p.alive&&!(b.struck&(1<<p.id))&&planar(p.pos,b.pos)<2.1){
        b.struck|=1<<p.id;hit(m,b,p,62);
      }
      if(planar(s.core.pos,b.pos)<4.5&&!(b.struck&1024)){s.core.hp=Math.max(0,s.core.hp-95);b.struck|=1024;}
    }
    if(b.clock<PHASE_TIME[b.phase])return;
    b.clock=0;b.phase=WORM_PHASES[(WORM_PHASES.indexOf(b.phase)+1)%WORM_PHASES.length] ;
    if(b.phase==='warning'){b.pos=locate(m);b.struck=0;}
    if(b.phase==='rise'){
      m.blasts.push({pos:{...b.pos},age:0});
      m.events.push({kind:'explosion',actor:-b.id,pos:{...b.pos}});
      for(const p of m.fighters)if(p.alive&&planar(p.pos,b.pos)<BURST_RADIUS)hit(m,b,p,72);
      if(planar(s.core.pos,b.pos)<BURST_RADIUS+1)s.core.hp=Math.max(0,s.core.hp-100);
      face(m,b);
    }
    if(b.phase==='spit')spit(m,b);
  }

  const MAX_STINGS=32,MAX_BURSTS=24;
  const distance$2=(a     ,b     )=>Math.hypot(a.x-b.x,a.y-b.y,a.z-b.z);
  function damageDefender(m      ,e                            ,p        ,amount       ,toxic=false){
    if(!p.alive||p.protection>0)return;
    const absorb=Math.min(p.armor,amount*.35);
    p.armor-=absorb;p.hp=Math.max(0,p.hp-amount+absorb);
    if(amount>=1)p.damageFlash=.35;
    if(toxic)m.swarm .poison[p.id]=4;
    const dx=p.pos.x-e.pos.x,dz=p.pos.z-e.pos.z,len=Math.hypot(dx,dz)||1;
    if(amount>=1){
      noticeSideHit(p,{x:dx,z:dz},m.time);
      m.events.push({kind:'hit',actor:-e.id,victim:p.id,pos:{...p.pos,y:p.pos.y+.9},direction:{x:dx/len,y:0,z:dz/len}});
    }
    if(p.hp>0)return;
    p.alive=false;p.deaths++;p.respawn=3;p.reload=p.muzzle=0;p.aiming=false;m.swarm .poison[p.id]=0;m.scores[1]++;
    m.events.push({kind:'kill',actor:-e.id,victim:p.id,pos:{...p.pos}});
  }
  function burst(m      ,e           ){
    const s=m.swarm ,pos={...e.pos,y:e.pos.y+.65};
    s.bursts.push({pos,age:0});if(s.bursts.length>MAX_BURSTS)s.bursts.shift();
    m.blasts.push({pos,age:0});m.events.push({kind:'explosion',actor:-e.id,pos});
    for(const p of m.fighters){
      const d=distance$2(pos,{...p.pos,y:p.pos.y+.7});
      if(d<5)damageDefender(m,e,p,62-7*d,true);
    }
    if(distance$2(pos,s.core.pos)<5)s.core.hp=Math.max(0,s.core.hp-48);
    const victims=s.boss&&wormHeight(s.boss)>0?[...s.enemies,s.boss]:s.enemies;
    for(const bug of victims){
      const d=distance$2(pos,bug.pos);
      if(bug.hp<=0||d>=5)continue;
      bug.poison=4;bug.hp=Math.max(0,bug.hp-(106-12*d));
    }
  }
  function fly(m      ,e           ,dt       ){
    const s=m.swarm ,origin={...e.pos,y:e.pos.y+.75};
    let aim={...s.core.pos,y:1.6},range=Infinity;
    for(const p of m.fighters){
      if(!p.alive||p.protection>0)continue;
      const body={...p.pos,y:eye(p).y*.65+p.pos.y*.35},d=distance$2(origin,body);
      if(d<range&&visible(m.map,origin,body)&&smokeObscuration(m,origin,body)<.65){aim=body;range=d;}
    }
    const dx=aim.x-origin.x,dz=aim.z-origin.z,xz=Math.hypot(dx,dz)||1;
    e.yaw=Math.atan2(-dx,-dz);
    const along=xz>16?4:xz<8?-2:0,side=Math.sin(e.age*1.35+e.id)*2.5;
    const next={x:e.pos.x+(dx*along+dz*side)*dt/xz,z:e.pos.z+(dz*along-dx*side)*dt/xz,y:4.2+Math.sin(e.age*2.7)*.55};
    if(!obstructed(m.map,next,.48,1.6))e.pos=next;
    if(xz>24||e.attack>0||s.stings.length>=MAX_STINGS)return;
    e.attack=2.45;
    const speed=12/distance$2(origin,aim);
    s.stings.push({pos:origin,velocity:{x:dx*speed,y:(aim.y-origin.y)*speed,z:dz*speed},ttl:3,owner:e.id});
  }
  function advanceSting(m      ,shot      ,dt       ){
    const {velocity:v,pos}=shot,len=Math.hypot(v.x,v.y,v.z),dir={x:v.x/len,y:v.y/len,z:v.z/len};
    let nearest=coverDistance(m.map,pos,dir,len*dt),victim                  ;
    for(const p of m.fighters){
      if(!p.alive||p.protection)continue;
      const h=p.crouch?1.2:1.75;
      const d=rayBox(pos,dir,{...p.pos,y:p.pos.y+h/2,w:.6,d:.6,h,kind:'wall',solid:true},nearest,.075);
      if(d!==null&&d<nearest){nearest=d;victim=p;}
    }
    if(victim){damageDefender(m,{id:shot.owner,pos},victim,17,true);return false;}
    pos.x+=dir.x*nearest;pos.y+=dir.y*nearest;pos.z+=dir.z*nearest;
    if(nearest<len*dt){
      const core=m.swarm .core;
      if(Math.abs(pos.x-core.pos.x)<=1.91&&Math.abs(pos.z-core.pos.z)<=1.91)core.hp=Math.max(0,core.hp-12);
      return false;
    }
    return (shot.ttl-=dt)>0&&pos.y>0;
  }
  function tickVenom(m      ,dt       ){
    const s=m.swarm ;
    s.bursts=s.bursts.filter(b=>(b.age+=dt)<.72);
    s.stings=s.stings.filter(shot=>advanceSting(m,shot,dt));
    s.pools=s.pools.filter(pool=>{
      pool.age+=dt;if(pool.age<pool.flight)return true;
      for(const p of m.fighters)if(p.alive&&!p.protection&&Math.abs(p.pos.y-pool.pos.y)<.65&&Math.hypot(p.pos.x-pool.pos.x,p.pos.z-pool.pos.z)<POOL_RADIUS){
        if(pool.age-dt<pool.flight)damageDefender(m,s.boss ,p,23,true);
        else s.poison[p.id]=4;
      }
      if(pool.age-dt<pool.flight&&distance$2(pool.pos,s.core.pos)<3.5)s.core.hp=Math.max(0,s.core.hp-35);
      return pool.age<pool.flight+5;
    });
    for(const p of m.fighters)if(s.poison[p.id] >0){
      const t=Math.min(dt,s.poison[p.id] );s.poison[p.id] -=t;
      damageDefender(m,{id:0,pos:p.pos},p,6*t);
    }
    for(const e of s.enemies)if(e.kind==='bomber'&&e.hp>0&&m.fighters.some(p=>p.alive&&distance$2(p.pos,e.pos)<1.14))e.hp=0;
    const all=s.boss?[...s.enemies,s.boss]:s.enemies;
    for(const e of all)if(e.hp>0&&e.poison>0){
      const t=Math.min(dt,e.poison);e.poison-=t;e.hp=Math.max(0,e.hp-9*t);
    }
    // Resolve chains once, including victims earlier in the array.
    for(;;){
      const bomb=s.enemies.find(e=>e.kind==='bomber'&&e.hp<=0&&!e.exploded);
      if(!bomb)break;
      bomb.exploded=true;burst(m,bomb);
    }
  }

  const CHAMBER_SECONDS=.98;
  const WEAPONS = {
    rifle: { title:'AK-47', magazine:30, reserve:120, interval:.105, reload:2.35, damage:29, spread:.012, range:100, speed:5.3 },
    pistol: { title:'M1911', magazine:12, reserve:60, interval:.23, reload:1.4, damage:25, spread:.009, range:65, speed:6.1 },
    sniper: { title:'SVD', magazine:5, reserve:25, interval:1.25, reload:3, damage:95, spread:.0015, range:140, speed:4.3 },
    shotgun: { title:'M870', magazine:8, reserve:40, interval:.92, reload:.64, damage:18, pellets:9, spread:.085, range:42, speed:4.85 },
    hmg: { title:'MG-100', magazine:100, reserve:300, interval:.065, reload:4.2, damage:24, spread:.021, range:105, speed:3.85 },
  }         ;
  function shotgunHalfAngle(aim        ){return WEAPONS.shotgun.spread*(aim ? .82 : 1);}

  /** Stratify by azimuth, sampling solid angle uniformly inside a circular cone. */
  function pelletDirections(yaw       ,pitch       ,aim        ,random           ){
    const {pellets}=WEAPONS.shotgun;
    const cy=Math.cos(yaw),sy=Math.sin(yaw),cp=Math.cos(pitch),sp=Math.sin(pitch);
    const phase=random(),cap=1-Math.cos(shotgunHalfAngle(aim));
    return Array.from({length:pellets},(_,i)=>{
      const theta=2*Math.PI*(phase+(i+random())/pellets);
      const forward=1-random()*cap,r=Math.sqrt(1-forward*forward);
      const across=r*Math.cos(theta),up=r*Math.sin(theta),flat=forward*cp-up*sp;
      return {x:across*cy-flat*sy,y:forward*sp+up*cp,z:-flat*cy-across*sy};
    });
  }

  function pelletFalloff(distance       ){
    return 1-.8*Math.min(1,Math.max(0,(distance-5)/25));
  }

  function cycling(p                                                              ){
    return p.alive && p.weapon==='sniper' && !p.reload && p.cooldown>WEAPONS.sniper.interval-CHAMBER_SECONDS;
  }

  const MAX_SWARM_ENEMIES=48, MAX_SWARM_ELITES=8;
                                                                         
                                                                                                                                                                                                           
                                                                                                                                                                                                                                              
  const SWARM_SUPPLIES=[{x:-7,y:0,z:21},{x:7,y:0,z:21}]         ;
  function swarmDifficulty(time       ){const wave=Math.min(10,1+Math.floor(time/30));return {wave,interval:Math.max(.55,3.2-wave*.27),batch:wave<4?1:wave<8?2:3,cap:Math.min(40,5+wave*4)};}
  function bugShape(e                        ){
    if(e.kind==='worm')return {w:3.2,h:6.6,d:3.2,r:1.6,speed:21};
    if(e.kind==='flyer')return {w:1.5,h:1.75,d:1.55,r:.6,speed:4};
    if(e.kind==='bomber')return {w:1.85,h:1.42,d:1.9,r:.48,speed:4.9};
    return e.kind==='elite'?{w:2.9,h:2.15,d:3.1,r:.8,speed:2.2}:{w:1.9,h:.85,d:1.9,r:.42,speed:e.kind==='runner'?4.5:3.1};}
  function weakPoint(e           )                         {const z=.25;return {pos:{x:e.pos.x+Math.sin(e.yaw)*z,y:e.pos.y+1.85,z:e.pos.z+Math.cos(e.yaw)*z},radius:.36};}
  const delta=(a       ,b       )=>Math.atan2(Math.sin(a-b),Math.cos(a-b));
  function createSwarm(m      )            {
    const lanes=[[-26,-39],[-9,-39],[9,-39],[26,-39],[-38,-7],[38,-7]],paths=lanes.map(([x,z])=>{
      const path=m.nav.findPath([x ,0,z ],[0,0,17.5],{radius:.85},new NavMeshPath());
      if(path.status!=='complete')throw Error('Outpost approach is not connected');
      return Array.from({length:path.pointCount},(_,i)=>({x:path.points[i*3] ,y:path.points[i*3+1] ,z:path.points[i*3+2] }));
    });
    return {boss:null,stings:[],bursts:[],poison:Array(10).fill(0),pools:[],core:{pos:{x:0,y:0,z:21},hp:2400,maxHp:2400},enemies:[],wave:1,spawned:0,kills:0,eliteKills:0,nextSpawn:2,nextElite:65,paths,supplies:Array(10).fill(-20)};
  }
  function spawnBug(m      ,kind                        ='crawler',lane        )                 {
    const s=m.swarm;if(!s||s.enemies.length>=MAX_SWARM_ENEMIES)return null;
    if(s.enemies.filter(e=>e.kind==='elite').length>=(kind==='elite'?MAX_SWARM_ELITES:Infinity))return null;
    if(kind!=='elite'&&s.enemies.filter(e=>e.kind!=='elite').length>=40)return null;
    lane??=Math.floor(random$2(m)*s.paths.length);const start=s.paths[lane] [0] ,hp=kind==='elite'?520+s.wave*30:(kind==='runner'?55:kind==='flyer'?105:kind==='bomber'?48:70)*(1+(s.wave-1)*.06);
    const candidate={x:start.x+(random$2(m)-.5)*2,y:start.y,z:start.z+(random$2(m)-.5)*2};
    const e           ={id:++m.serial,kind,pos:obstructed(m.map,candidate,.85,2.15)?{...start}:candidate,yaw:0,hp,maxHp:hp,attack:0,death:0,stun:0,lane,waypoint:1,age:0,poison:0};
    if(kind==='flyer'){e.pos.y=4.2;e.attack=1;}
    s.enemies.push(e);s.spawned++;return e;
  }
  function attackable(s           ){
    return s.boss&&s.boss.hp>0&&wormHeight(s.boss)>.03?[...s.enemies,s.boss]:s.enemies;
  }
  /** Rotated local body bounds and a protruding front weak sac share the renderer's coordinates. */
  function raySwarm(m      ,origin     ,dir     ,limit       )                                                      {
    let found                            =null;
    if(!m.swarm)return null;
    for(const e of attackable(m.swarm)){
      if(e.hp<=0)continue;const shape=bugShape(e),c=Math.cos(e.yaw),s=Math.sin(e.yaw),dx=origin.x-e.pos.x,dz=origin.z-e.pos.z;
      const from={x:dx*c-dz*s,y:origin.y-e.pos.y,z:dx*s+dz*c},d={x:dir.x*c-dir.z*s,y:dir.y,z:dir.x*s+dir.z*c};
      const height=e.kind==='elite'?1.05:e.kind==='worm'?wormHeight(m.swarm.boss ):shape.h,body      ={x:0,y:height/2,z:0,w:shape.w,h:height,d:shape.d,kind:'wall',solid:true};
      let hit=rayBox(from,d,body,limit);
      if(e.kind==='elite'){const tail=rayBox(from,d,{x:0,y:1.6,z:.72,w:.6,h:1.1,d:.6,kind:'wall',solid:true},limit);if(tail!==null&&(hit===null||tail<hit))hit=tail;}
      let distance=hit,weak=false;
      if(e.kind==='elite'){
        const point=weakPoint(e),ox=origin.x-point.pos.x,oy=origin.y-point.pos.y,oz=origin.z-point.pos.z,b=ox*dir.x+oy*dir.y+oz*dir.z,disc=b*b-(ox*ox+oy*oy+oz*oz-point.radius**2);
        if(disc>=0){const t=Math.max(0,-b-Math.sqrt(disc));if(t<limit&&(hit===null||t<=hit+.08)){distance=t;weak=true;}}
      }
      if(distance!==null&&distance<limit){limit=distance;found={enemy:e,distance,weak};}
    }return found;
  }
  function hurtBug(m      ,e           ,damage       ,p        ,weak        ,pos     ,dir     ,explosive=false)      {
    if(!m.swarm||e.hp<=0)return;
    const multiplier=e.kind==='elite'?(explosive?.65:weak?3.5:.12):1;e.hp=Math.max(0,e.hp-damage*multiplier);p.hit=.15;
    m.events.push({kind:'hit',actor:p.id,enemy:e.id,weakpoint:weak,pos:{...pos},direction:{...dir},weapon:explosive?'grenade':p.weapon});
    if(e.hp>0)return;e.death=0;p.kills++;m.scores[0]++;m.swarm.kills++;if(e.kind==='elite')m.swarm.eliteKills++;
    m.events.push({kind:'kill',actor:p.id,enemy:e.id,weakpoint:weak,pos:{...e.pos},weapon:explosive?'grenade':p.weapon});
    if(e.kind==='elite'||e.kind==='worm'){m.feed.unshift({text:`${p.name}  ›  ${e.kind==='worm'?'裂地巨蠕虫':'重甲精英'}`,team:0,time:m.time,actor:p.id});m.feed.length=Math.min(5,m.feed.length);}
  }
  function swarmCommand(m      ,p        ,dt       )         {
    const s=m.swarm ;if(p.flash>.5)return {reload:p.ammo[p.weapon].clip===0,crouch:true};
    const hitYaw=turnTowardHit(p,m.time,dt);
    if(hitYaw!==undefined)return {yaw:hitYaw,pitch:p.pitch*.9,reload:p.ammo[p.weapon].clip===0};
    const low=p.ammo[p.weapon].reserve<10||p.hp<35;
    let target               ,range=Infinity;
    if(!low)for(const enemy of attackable(s)){
      const distance=Math.hypot(enemy.pos.x-p.pos.x,enemy.pos.z-p.pos.z);
      if(enemy.hp<=0||distance>=range)continue;
      const weak=enemy.kind==='elite'?weakPoint(enemy).pos:undefined;
      const body={...enemy.pos,y:enemy.pos.y+(enemy.kind==='worm'?Math.min(1.7,wormHeight(s.boss )*.6):enemy.kind==='elite'?1.1:enemy.kind==='flyer'?.8:.45)};
      const point=weak&&canSeeOpponent(m,p,weak)?weak:canSeeOpponent(m,p,body)?body:undefined;
      if(point){target=point;range=distance;}
    }
    const station=[...SWARM_SUPPLIES].sort((a,b)=>Math.hypot(a.x-p.pos.x,a.z-p.pos.z)-Math.hypot(b.x-p.pos.x,b.z-p.pos.z))[0] ;
    let moveGoal          =null;
    p.think-=dt;
    if(!target||low){const destination=low?station:{x:(p.id%5-2)*5,y:0,z:p.id<5?8:15};const goalKey=low?(station.x<0?100:101):200+p.id;if(p.route!==goalKey||p.think<=0&&Math.hypot(destination.x-p.pos.x,destination.z-p.pos.z)>2){p.route=goalKey;p.think=1.2;const path=m.nav.findPath([p.pos.x,p.pos.y,p.pos.z],[destination.x,destination.y,destination.z],{radius:.32},new NavMeshPath());p.path=Array.from({length:path.pointCount},(_,i)=>({x:path.points[i*3] ,y:path.points[i*3+1] ,z:path.points[i*3+2] }));}while(p.path.length&&Math.hypot(p.path[0] .x-p.pos.x,p.path[0] .z-p.pos.z)<.6)p.path.shift();moveGoal=p.path[0]??destination;}
    const aim=target??moveGoal ;
    const dx=aim.x-p.pos.x,dz=aim.z-p.pos.z,dist=Math.hypot(dx,dz),standingGuard=!target&&!low&&dist<=.6;
    const yaw=standingGuard?(p.id%5-2)*-0.32:Math.atan2(-dx,-dz),pitch=standingGuard?0:Math.atan2(aim.y-eye(p).y,dist),turn=dt*4.5;
    const facing=p.yaw+Math.max(-turn,Math.min(turn,delta(yaw,p.yaw))),up=p.pitch+Math.max(-turn,Math.min(turn,pitch-p.pitch));
    const pulse=Math.floor((m.time+p.id*.037)/.3)!==Math.floor((m.time-dt+p.id*.037)/.3);
    const fire=!!target&&!low&&dist<42&&Math.abs(delta(yaw,facing))<.09&&Math.abs(up-pitch)<.08&&pulse;
    return {yaw:facing,pitch:up,fire,aim:p.weapon==='sniper',forward:low?(dist>.6&&Math.abs(delta(yaw,facing))<.5?1:0):target?(dist<4?-0.4:0):dist>.6&&Math.abs(delta(yaw,facing))<.5?.7:0,reload:p.ammo[p.weapon].clip===0||!target&&p.ammo[p.weapon].clip<WEAPONS[p.weapon].magazine*.5};
  }
  function nextKind(s           ){
    if(s.wave>=3&&s.spawned%7===5)return 'flyer';
    if(s.wave>=2&&s.spawned%5===3)return 'bomber';
    return s.wave>=4&&s.spawned%4===0?'runner':'crawler';
  }
  function tickSwarm(m      ,dt       )      {
    const s=m.swarm ;s.wave=swarmDifficulty(m.time).wave;const difficulty=swarmDifficulty(m.time);
    s.nextSpawn-=dt;if(s.nextSpawn<=0){s.nextSpawn+=difficulty.interval;for(let i=0;i<difficulty.batch&&s.enemies.filter(e=>e.hp>0&&e.kind!=='elite').length<difficulty.cap;i++)spawnBug(m,nextKind(s));}
    s.nextElite-=dt;if(s.nextElite<=0){s.nextElite=s.wave>=8?28:40;spawnBug(m,'elite');}
    for(const p of m.fighters)if(p.alive&&m.time-s.supplies[p.id] >=20&&SWARM_SUPPLIES.some(c=>Math.hypot(p.pos.x-c.x,p.pos.z-c.z)<2.8)){
      for(const [id,weapon] of Object.entries(WEAPONS))p.ammo[id                        ].reserve=weapon.reserve;
      p.hp=Math.min(100,p.hp+30);p.armor=Math.min(50,p.armor+20);p.grenades=Math.min(2,p.grenades+1);p.flashbangs=Math.min(2,p.flashbangs+1);p.smokeGrenades=1;s.supplies[p.id]=m.time;
    }
    tickWorm(m,dt,damageDefender);
    tickVenom(m,dt);
    for(const e of s.enemies){
      e.age+=dt;e.attack=Math.max(0,e.attack-dt);e.stun=Math.max(0,e.stun-dt);if(e.hp<=0){e.death+=dt;continue;}if(e.stun>0)continue;
      if(e.kind==='flyer'){fly(m,e,dt);continue;}
      const shape=bugShape(e),near=m.fighters.filter(p=>p.alive&&p.protection<=0&&Math.abs(p.pos.y-e.pos.y)<1.9&&Math.hypot(p.pos.x-e.pos.x,p.pos.z-e.pos.z)<10&&visible(m.map,{...e.pos,y:e.pos.y+.5},eye(p))&&smokeObscuration(m,e.pos,eye(p))<.65).sort((a,b)=>Math.hypot(a.pos.x-e.pos.x,a.pos.z-e.pos.z)-Math.hypot(b.pos.x-e.pos.x,b.pos.z-e.pos.z))[0];
      const path=s.paths[e.lane] ;while(e.waypoint<path.length-1&&Math.hypot(path[e.waypoint] .x-e.pos.x,path[e.waypoint] .z-e.pos.z)<.8)e.waypoint++;
      const goal=near?.pos??path[e.waypoint]??s.core.pos,dx=goal.x-e.pos.x,dz=goal.z-e.pos.z,distance=Math.hypot(dx,dz),coreDistance=Math.hypot(e.pos.x-s.core.pos.x,e.pos.z-s.core.pos.z);
      if(e.kind==='bomber'&&!near&&coreDistance<4.5){e.hp=0;continue;}
      if((near&&distance<shape.r+1&&e.kind!=='bomber')||(!near&&coreDistance<4.5)){
        if(e.attack===0){e.attack=e.kind==='elite'?1.3:1;if(near)damageDefender(m,e,near,e.kind==='elite'?32:9);else s.core.hp=Math.max(0,s.core.hp-(e.kind==='elite'?38:7));}continue;
      }
      let steerX=dx/Math.max(.001,distance),steerZ=dz/Math.max(.001,distance);for(const other of s.enemies){if(other===e||other.hp<=0||other.kind==='flyer')continue;const ox=e.pos.x-other.pos.x,oz=e.pos.z-other.pos.z,d=Math.hypot(ox,oz),space=shape.r+bugShape(other).r;if(d>.001&&d<space){const push=(space-d)/space;steerX+=ox/d*push;steerZ+=oz/d*push;}}const steering=Math.max(1,Math.hypot(steerX,steerZ));
      const yaw=Math.atan2(-dx,-dz);e.yaw+=Math.max(-dt*5,Math.min(dt*5,delta(yaw,e.yaw)));
      for(const [axis,amount] of [['x',steerX],['z',steerZ]]         ){const candidate={...e.pos};candidate[axis]+=amount/steering*shape.speed*dt;candidate.y=groundHeight(m.map,candidate,e.pos.y+.28,shape.r*.5);if(!obstructed(m.map,candidate,shape.r,shape.h))e.pos=candidate;}
    }
    s.enemies=s.enemies.filter(e=>e.hp>0||e.death<2.1);
    if(s.core.hp<=0){m.phase='finished';m.winner=1;}else if(m.remaining===0){m.phase='finished';m.winner=0;}
  }

  const clamp = (n       ,a       ,b       ) => Math.max(a,Math.min(b,n));
  const copy = (p     )      => ({...p});
  function buildNavigation(map         )         {
    const cell=.5, columns=Math.ceil(map.width/cell),rows=Math.ceil(map.depth/cell),walkable=new Uint8Array(columns*rows),heights=new Float32Array(columns*rows);
    for(let z=0;z<rows;z++) for(let x=0;x<columns;x++){
      const pos={x:-map.width/2+(x+.5)*cell,y:0,z:-map.depth/2+(z+.5)*cell};
      for(const b of map.blocks)if((b.kind==='stair'||b.kind==='platform')&&inside(pos,b))pos.y=Math.max(pos.y,b.y+b.h/2);
      const index=z*columns+x;heights[index]=pos.y;walkable[index]=obstructed(map,{...pos,y:pos.y+STEP_HEIGHT},.08,HEIGHT-STEP_HEIGHT)?0:1;
    }
    return new NavMesh({origin:[-map.width/2,-map.depth/2],cellSize:cell,columns,rows,heights,walkable,maxStepHeight:STEP_HEIGHT});
  }
  const freshAmmo = ()                 => Object.fromEntries(Object.entries(WEAPONS).map(([id,w])=>[id,{clip:w.magazine,reserve:w.reserve}]))                   ;
  function createMatch$1(mapId      ='dust-route',seed=20261129,teamSize=5)       {
    const map=MAPS$1[mapId],fighters          =[];teamSize=clamp(Math.floor(teamSize),1,5);
    for(let team=0;team<2;team++) for(let i=0;i<teamSize;i++) {
      const id=fighters.length;
      fighters.push({id,name:id===0?'YOU':`${team===0?'ALPHA':'BRAVO'} ${i+1}`,team:(mapId==='swarm-outpost'?0:team)       ,controller:id===0?'human':'ai',pos:copy(map.spawns[team       ][i] ),yaw:team===0?0:Math.PI,pitch:0,vy:0,crouch:false,
        hp:100,armor:50,alive:true,respawn:0,protection:2,kills:0,deaths:0,weapon:i===3?'sniper':i===4?'pistol':'rifle',ammo:freshAmmo(),cooldown:0,reload:0,switching:0,grenades:2,recoil:0,muzzle:0,hit:0,damageFlash:0,aiming:false,moving:false,
        flashbangs:2,smokeGrenades:1,utility:'he',flash:0,flashStrength:0,route:id%map.routes.length,think:0,path:[],target:-1,reaction:0,grenadeCooldown:id===0?0:4+id});
    }
    const m      ={mode:mapId==='swarm-outpost'?'swarm':'team',swarm:null,map,fighters,grenades:[],smokes:[],traces:[],blasts:[],events:[],feed:[],time:0,remaining:300,phase:'menu',scores:[0,0],goal:40,winner:null,seed:seed>>>0,serial:0,nav:buildNavigation(map)};
    if(m.mode==='swarm'){m.swarm=createSwarm(m);for(const p of fighters){p.name=p.id===0?'YOU':`守军 ${p.id+1}`;p.yaw=0;}}return m;
  }
  function hurt(m      ,victim        ,damage       ,actor        ,weapon                   ,headshot=false,contact                           ,blastOrigin      )      {
    if(!victim.alive||victim.team===actor.team||victim.protection>0)return;
    const absorbed=Math.min(victim.armor,damage*.35);victim.armor-=absorbed;victim.hp=Math.max(0,victim.hp-damage+absorbed);victim.damageFlash=.35;actor.hit=.15;
    if(contact)noticeSideHit(victim,contact.direction,m.time);
    else if(blastOrigin)noticeSideHit(victim,{x:victim.pos.x-blastOrigin.x,z:victim.pos.z-blastOrigin.z},m.time);
    m.events.push({kind:'hit',actor:actor.id,victim:victim.id,pos:contact?copy(contact.pos):{...victim.pos,y:victim.pos.y+1},direction:contact?.direction??direction$1(actor.yaw,actor.pitch),weapon,headshot});
    if(victim.hp>0)return;
    victim.alive=false;victim.aiming=false;victim.reload=victim.muzzle=0;victim.respawn=3;victim.deaths++;actor.kills++;m.scores[actor.team]++;
    m.events.push({kind:'kill',actor:actor.id,victim:victim.id,pos:copy(victim.pos),weapon,headshot});
    m.feed.unshift({text:`${actor.name}  ${weapon==='grenade'?'HE':WEAPONS[weapon].title}${headshot?' HEAD':''}  ${victim.name}`,team:actor.team,time:m.time,actor:actor.id,victim:victim.id,weapon,headshot});m.feed.length=Math.min(5,m.feed.length);
  }
  function shoot(m      ,p        )      {
    const weapon=WEAPONS[p.weapon],ammo=p.ammo[p.weapon];if(!p.alive||p.reload>0||p.switching>0)return;
    if(!ammo.clip){startReload(m,p);return;}
    if(p.cooldown>0)return;
    ammo.clip--;p.cooldown=weapon.interval;p.muzzle=.07;
    const from=eye(p),recoil=p.recoil;
    p.recoil=Math.min(2.5,recoil+(p.weapon==='hmg'?.59:p.weapon==='shotgun'?.85:.27));
    m.events.push({kind:'shot',actor:p.id,pos:copy(from),weapon:p.weapon});
    if(p.weapon==='shotgun'){
      const rays=pelletDirections(p.yaw,p.pitch,p.aiming,()=>random$2(m));
      // All pellets meet the same live targets, even when the first few are lethal.
      const contacts=rays.map(dir=>castShot(m,p,from,dir));
      for(const contact of contacts)applyShot(m,p,contact);
      return;
    }
    const spread=weapon.spread*(p.aiming?.35:1)*(p.moving?2.4:1)*(grounded(m.map,p)?1:3)*(1+recoil*.6);
    const dir=direction$1(p.yaw+(random$2(m)-.5)*spread*2,p.pitch+(random$2(m)-.5)*spread*2);
    if(p.weapon==='sniper')p.aiming=false;
    applyShot(m,p,castShot(m,p,from,dir));
  }

  function castShot(m      ,p        ,from     ,dir     ){
    const weapon=WEAPONS[p.weapon];
    let distance=coverDistance(m.map,from,dir,weapon.range),victim                  ,headshot=false;
    for(const enemy of m.fighters){
      if(!enemy.alive||enemy.team===p.team||enemy.protection>0)continue;
      const h=enemy.crouch?1.2:HEIGHT;
      const t=rayBox(from,dir,{x:enemy.pos.x,y:enemy.pos.y+h/2,z:enemy.pos.z,w:.6,h,d:.6,kind:'wall',solid:true},distance);
      if(t!==null&&t<distance){distance=t;victim=enemy;headshot=from.y+dir.y*t>enemy.pos.y+h-.35;}
    }
    const bug=m.swarm?raySwarm(m,from,dir,distance):null;if(bug)distance=bug.distance;
    const to={x:from.x+dir.x*distance,y:from.y+dir.y*distance,z:from.z+dir.z*distance};
    m.traces.push({id:++m.serial,actor:p.id,weapon:p.weapon,from,to,age:0,team:p.team,hit:!!victim||!!bug});
    return {from,to,dir,distance,bug,victim,headshot};
  }

  function applyShot(m      ,p        ,contact                            ){
    const {from,to,dir,distance,bug,victim,headshot}=contact,weapon=WEAPONS[p.weapon];
    const damage=weapon.damage*(p.weapon==='shotgun'?pelletFalloff(distance):Math.max(.65,1-distance/250));
    if(bug)hurtBug(m,bug.enemy,damage,p,bug.weak,to,dir);
    else if(victim)hurt(m,victim,damage*(headshot?(p.weapon==='shotgun'?1.5:3.5):1),p,p.weapon,headshot,{pos:to,direction:dir});
    else if(distance<weapon.range){
      // Derive the struck slab face, including edge/corner hits, from the same collision used by hitscan.
      const wall=m.map.blocks.find(b=>b.solid&&Math.abs((rayBox(from,dir,b,distance+.001)??Infinity)-distance)<.001);
      if(wall){
        const axes=[['x','w'],['y','h'],['z','d']]         ;
        const face=axes.filter(([axis,size])=>Math.abs(Math.abs(to[axis]-wall[axis])-wall[size]/2)<.001).sort(([a],[b])=>Math.abs(dir[b])-Math.abs(dir[a]))[0];
        if(face){const normal={x:0,y:0,z:0};normal[face[0]]=dir[face[0]]>0?-1:1;m.events.push({kind:'impact',actor:p.id,weapon:p.weapon,pos:to,direction:dir,normal});}
      }
    }
  }
  function startReload(m      ,p        )      {
    const ammo=p.ammo[p.weapon];if(!p.alive||p.reload>0||p.switching>0||ammo.clip>=WEAPONS[p.weapon].magazine||ammo.reserve<=0)return;
    p.loadingMore=false;p.reload=WEAPONS[p.weapon].reload;if(p.weapon==='sniper')p.aiming=false;m.events.push({kind:'reload',actor:p.id,pos:copy(p.pos),weapon:p.weapon});
  }
  function throwGrenade(m      ,p        )      {
    const kind=p.utility,definition=GRENADE_TYPES[kind];
    if(!p.alive||grenadeCount(p,kind)<=0||p.grenadeCooldown>0||p.switching>0||m.grenades.length>=MAX_GRENADES)return;
    p[definition.inventory]--;p.grenadeCooldown=1;const dir=direction$1(p.yaw,clamp(p.pitch+.16,-1.2,1.2)),from=eye(p);
    const offset=coverDistance(m.map,from,dir,.6);
    m.grenades.push({id:++m.serial,owner:p.id,kind,pos:{x:from.x+dir.x*offset*.8,y:from.y+dir.y*offset*.8,z:from.z+dir.z*offset*.8},vel:{x:dir.x*13,y:dir.y*13+3,z:dir.z*13},fuse:definition.fuse});
    m.events.push({kind:'grenade',actor:p.id,grenadeKind:kind,pos:copy(p.pos)});
  }
  function moveFighter(map         ,p        ,c        ,dt       )      {
    p.crouch=!!c.crouch||(p.crouch&&obstructed(map,p.pos,RADIUS,HEIGHT));p.aiming=!!c.aim&&(p.weapon!=='sniper'||(!cycling(p)&&!p.reload&&!p.switching&&p.ammo.sniper.clip>0));
    if(c.yaw!==undefined)p.yaw=Number.isFinite(c.yaw)?c.yaw:p.yaw;
    if(c.pitch!==undefined)p.pitch=clamp(Number.isFinite(c.pitch)?c.pitch:0,-1.45,1.45);
    const onGround=grounded(map,p);if(c.jump&&onGround)p.vy=6;
    let f=clamp(c.forward??0,-1,1),s=clamp(c.strafe??0,-1,1);const length=Math.hypot(f,s);if(length>1){f/=length;s/=length;}
    p.moving=length>.05;const scoped=p.aiming&&p.weapon==='sniper';
    const speed=WEAPONS[p.weapon].speed*(scoped?(p.crouch?.20:.34):p.crouch?.48:c.sprint?1.22:p.aiming?.7:1);
    const dx=(-Math.sin(p.yaw)*f+Math.cos(p.yaw)*s)*speed*dt,dz=(-Math.cos(p.yaw)*f-Math.sin(p.yaw)*s)*speed*dt;
    const height=p.crouch?1.2:HEIGHT;
    for(const [axis,delta] of [['x',dx],['z',dz]]         ){
      const candidate=copy(p.pos);candidate[axis]+=delta;
      if(!obstructed(map,candidate,RADIUS,height)){p.pos[axis]=candidate[axis];continue;}
      if(onGround&&p.vy<=0){
        const top=groundHeight(map,candidate,p.pos.y+STEP_HEIGHT,RADIUS);candidate.y=top;
        if(top>p.pos.y+.035&&!obstructed(map,candidate,RADIUS,height)){p.pos[axis]=candidate[axis];p.pos.y=top;}
      }
    }
    if(onGround&&p.vy<=0){const floor=groundHeight(map,p.pos);if(p.pos.y-floor<=STEP_HEIGHT)p.pos.y=floor;}
    p.vy-=18*dt;const oldY=p.pos.y;p.pos.y+=p.vy*dt;
    const floor=groundHeight(map,p.pos,oldY+.06);
    if(p.pos.y<=floor){p.pos.y=floor;p.vy=0;}
    // Prevent jumping through the tunnel ceiling.
    for(const b of map.blocks)if(b.solid&&inside(p.pos,b,RADIUS)&&oldY+height<=b.y-b.h/2+.001&&p.pos.y+height>b.y-b.h/2){p.pos.y=b.y-b.h/2-height;p.vy=0;}
  }
  function botCommand(m      ,p        ,dt       )         {
    if(m.swarm)return swarmCommand(m,p,dt);
    if(flashOpacity(p)>.2){p.target=-1;p.think=0;p.reaction=.35;return {crouch:true,forward:-0.15,reload:p.ammo[p.weapon].clip===0};}
    const hitYaw=turnTowardHit(p,m.time,dt);
    if(hitYaw!==undefined)return {yaw:hitYaw,pitch:p.pitch*.9,reload:p.ammo[p.weapon].clip===0};

    const sight=(enemy                  )               =>{
      if(!enemy?.alive||enemy.team===p.team||enemy.protection>0)return;
      const chest={...enemy.pos,y:enemy.pos.y+(enemy.crouch?.8:1.15)};
      if(canSeeOpponent(m,p,chest))return chest;
      const head=eye(enemy);
      return canSeeOpponent(m,p,head)?head:undefined;
    };
    const from=eye(p);
    let aim=sight(m.fighters[p.target]);
    if(!aim)p.target=-1;
    p.think-=dt;
    if(p.think<=0){
      p.think=.18+random$2(m)*.12;
      let nearest=p.target,range=aim?Math.hypot(aim.x-from.x,aim.z-from.z):Infinity;
      for(const enemy of m.fighters){
        const distance=Math.hypot(enemy.pos.x-from.x,enemy.pos.z-from.z);
        if(distance>=range)continue;
        const point=sight(enemy);
        if(point){nearest=enemy.id;range=distance;aim=point;}
      }
      if(nearest!==p.target){p.target=nearest;p.reaction=.23+random$2(m)*.22;}
    }
    p.reaction=Math.max(0,p.reaction-dt);
    if(aim){
      const dx=aim.x-from.x,dz=aim.z-from.z,dist=Math.hypot(dx,dz);
      const yaw=Math.atan2(-dx,-dz),pitch=Math.atan2(aim.y-from.y,dist),step=dt*3.8;
      const facing=p.yaw+clamp(angleDiff(yaw,p.yaw),-step,step),up=p.pitch+clamp(pitch-p.pitch,-step,step);
      const available=GRENADE_ORDER.filter(kind=>grenadeCount(p,kind)>0),toss=dist>9&&dist<24&&p.grenadeCooldown===0&&available.length>0&&random$2(m)<dt*.15;
      return {yaw:facing,pitch:up,fire:p.reaction===0&&Math.abs(angleDiff(yaw,facing))<.07&&Math.abs(pitch-up)<.08,forward:dist>28?.35:dist<6?-0.35:0,strafe:Math.sin(m.time*1.4+p.id*2)>.4?.5:-0.5,
        reload:p.ammo[p.weapon].clip===0,weapon:p.ammo[p.weapon].clip===0&&p.ammo[p.weapon].reserve===0?'pistol':p.weapon,
        grenade:toss,...(toss?{grenadeKind:available[(p.id+m.serial)%available.length]}:{}),aim:p.weapon==='sniper'};
    }
    if(p.path.length===0||Math.hypot(p.path.at(-1) .x-p.pos.x,p.path.at(-1) .z-p.pos.z)<1){
      p.route=(p.route+1+Math.floor(random$2(m)*3))%m.map.routes.length;const goal=m.map.routes[p.route] ;
      const path=m.nav.findPath([p.pos.x,p.pos.y,p.pos.z],[goal.x,goal.y,goal.z],{radius:RADIUS},new NavMeshPath());
      p.path=Array.from({length:path.pointCount},(_,i)=>({x:path.points[i*3] ,y:path.points[i*3+1] ,z:path.points[i*3+2] }));
    }
    while(p.path.length&&Math.hypot(p.path[0] .x-p.pos.x,p.path[0] .z-p.pos.z)<.55)p.path.shift();
    const waypoint=p.path[0],yaw=waypoint?Math.atan2(p.pos.x-waypoint.x,p.pos.z-waypoint.z):p.yaw;
    const difference=angleDiff(yaw,p.yaw);
    return {yaw:p.yaw+clamp(difference,-dt*4,dt*4),pitch:p.pitch*.9,forward:Math.abs(difference)<.6?1:.15,reload:p.ammo[p.weapon].clip<WEAPONS[p.weapon].magazine*.5};
  }
  function respawn(m      ,p        )      {
    delete p.hitBearing;
    // Prefer the spawn with the best distance to live opponents.
    const spawns=m.swarm?m.map.spawns.flat():m.map.spawns[p.team],ranked=spawns.map(pos=>({pos,d:Math.min(...m.fighters.filter(e=>e.alive&&e.team!==p.team).map(e=>Math.hypot(e.pos.x-pos.x,e.pos.z-pos.z)),100)})).sort((a,b)=>b.d-a.d);
    p.pos=copy(ranked[(p.id+p.deaths)%Math.min(2,ranked.length)] .pos);p.yaw=p.team===0?0:Math.PI;p.pitch=0;p.vy=0;p.alive=true;p.hp=100;p.armor=50;p.protection=2;
    p.aiming=p.moving=p.crouch=false;p.recoil=p.muzzle=0;p.ammo=freshAmmo();p.grenades=2;p.flashbangs=2;p.smokeGrenades=1;p.flash=0;p.flashStrength=0;p.utility='he';p.cooldown=0;p.reload=0;p.switching=0;p.path=[];p.target=-1;p.grenadeCooldown=2;
  }
  /** Fixed-step authoritative simulation. Every controller emits the same Command type. */
  function tick(m      ,commands                            =new Map(),dt=STEP$1)      {
    if(m.phase!=='playing')return;
    m.events=[];dt=clamp(dt,0,.05);m.time+=dt;m.remaining=Math.max(0,m.remaining-dt);
    m.traces=m.traces.filter(t=>(t.age+=dt)<.09);m.blasts=m.blasts.filter(b=>(b.age+=dt)<.6);m.feed=m.feed.filter(f=>m.time-f.time<7);
    m.smokes=m.smokes.filter(cloud=>(cloud.age+=dt)<SMOKE_SECONDS);
    for(const p of m.fighters){
      const previousCooldown=p.cooldown;
      for(const key of ['cooldown','switching','muzzle','hit','damageFlash','protection','grenadeCooldown','flash']         )p[key]=Math.max(0,p[key]-dt);
      if(p.flash===0)p.flashStrength=0;
      p.recoil=Math.max(0,p.recoil-dt*2.3);
      if(!p.alive){p.respawn-=dt;if(p.respawn<=0)respawn(m,p);continue;}
      if(p.reload>0){
        p.reload=Math.max(0,p.reload-dt);
        if(!p.reload){
          const a=p.ammo[p.weapon],space=WEAPONS[p.weapon].magazine-a.clip;
          const n=Math.min(space,a.reserve,p.weapon==='shotgun'?1:Infinity);
          a.clip+=n;a.reserve-=n;
          if(p.weapon==='shotgun'){
            startReload(m,p);
            p.loadingMore=p.reload>0;
          }
        }
      }
      const c=p.controller==='ai'?botCommand(m,p,dt):commands.get(p.id)??{};
      if(c.grenadeKind&&Object.hasOwn(GRENADE_TYPES,c.grenadeKind))p.utility=c.grenadeKind;
      if(c.weapon&&c.weapon!==p.weapon&&Object.hasOwn(WEAPONS,c.weapon)){p.weapon=c.weapon;p.reload=p.cooldown=p.muzzle=p.recoil=0;p.switching=.35;}
      moveFighter(m.map,p,c,dt);
      if(c.reload)startReload(m,p);
      if(c.grenade)throwGrenade(m,p);
      if(c.fire){
        if(p.weapon==='shotgun'&&p.ammo.shotgun.clip>0){p.reload=0;p.loadingMore=false;}
        shoot(m,p);
      }
      const boltAt=WEAPONS.sniper.interval-.36;
      if(cycling(p)&&p.ammo.sniper.clip>0&&previousCooldown>boltAt&&p.cooldown<=boltAt)
        m.events.push({kind:'chamber',actor:p.id,pos:copy(p.pos),weapon:'sniper'});
    }
    for(const g of m.grenades){
      g.fuse-=dt;g.vel.y-=13*dt;
      for(const axis of ['x','y','z']         ){
        const delta=g.vel[axis]*dt,origin=copy(g.pos),dir={x:0,y:0,z:0};dir[axis]=Math.sign(delta);
        let distance=Math.abs(delta);for(const b of m.map.blocks)if(b.solid){const t=rayBox(origin,dir,b,distance,.09);if(t!==null)distance=Math.min(distance,t);}
        g.pos[axis]+=Math.sign(delta)*Math.max(0,distance-.001);if(distance<Math.abs(delta))g.vel[axis]*=-0.48;
      }
      if(g.pos.y<.1){g.pos.y=.1;g.vel.y=Math.abs(g.vel.y)*.45;g.vel.x*=.8;g.vel.z*=.8;}
      if(g.fuse>0)continue;
      if(g.kind==='smoke'){
        m.smokes.push({id:g.id,pos:copy(g.pos),age:0});if(m.smokes.length>MAX_SMOKES)m.smokes.shift();
        m.events.push({kind:'smoke',actor:g.owner,grenadeKind:'smoke',pos:copy(g.pos)});continue;
      }
      if(g.kind==='flash'){
        for(const p of m.fighters)if(p.alive&&visible(m.map,g.pos,eye(p))){const exposure=flashExposure(p,g.pos);p.flash=Math.max(p.flash,exposure*4.5);p.flashStrength=Math.max(p.flashStrength,exposure);}
        for(const e of m.swarm?attackable(m.swarm):[]){const d=Math.hypot(e.pos.x-g.pos.x,e.pos.y+.5-g.pos.y,e.pos.z-g.pos.z);if(e.hp>0&&d<24&&visible(m.map,g.pos,{...e.pos,y:e.pos.y+.5}))e.stun=Math.max(e.stun,2.5*(1-d/24));}
        m.events.push({kind:'flashbang',actor:g.owner,grenadeKind:'flash',pos:copy(g.pos)});continue;
      }
      const owner=m.fighters[g.owner] ;m.blasts.push({pos:copy(g.pos),age:0});m.events.push({kind:'explosion',actor:g.owner,pos:copy(g.pos)});
      for(const e of m.swarm?attackable(m.swarm):[]){const point={...e.pos,y:e.pos.y+.5},d=Math.hypot(point.x-g.pos.x,point.y-g.pos.y,point.z-g.pos.z);if(e.hp>0&&d<8&&visible(m.map,g.pos,point))hurtBug(m,e,(1-d/8)*155,owner,false,point,{x:0,y:1,z:0},true);}
      for(const p of m.fighters){const d=Math.hypot(p.pos.x-g.pos.x,p.pos.y+.8-g.pos.y,p.pos.z-g.pos.z);if(d<8&&visible(m.map,g.pos,{...p.pos,y:p.pos.y+.8}))hurt(m,p,(1-d/8)*155,owner,'grenade',false,undefined,g.pos);}
    }
    m.grenades=m.grenades.filter(g=>g.fuse>0);
    if(m.swarm){tickSwarm(m,dt);return;}
    if(m.scores[0]>=m.goal||m.scores[1]>=m.goal||m.remaining===0){m.phase='finished';m.winner=m.scores[0]===m.scores[1]?'draw':m.scores[0]>m.scores[1]?0:1;}
  }

  /** Slot one is a local teammate. The existing bot owns perception, reactions and weapon timing. */
  class Support {
            repath = 0;
            role = -1;
    reset()       { this.repath = 0; this.role = -1; }
    decide(m       , style       , policy         )          {
      const p = m.fighters[1], user = m.fighters[0];
      if (!p?.alive || !user || p.controller !== 'external' || p.team !== user.team || m.phase !== 'playing') return {};
      if (m.swarm) return botCommand(m,p,STEP$1);
      const gap = Math.hypot(user.pos.x-p.pos.x,user.pos.z-p.pos.z);
      const role = user.alive ? policy?.([style === 'guard',gap > 8,p.target >= 0,p.hp < 55])
        ?? (style === 'guard' ? 0 : 1) : 1;
      if (role !== this.role) { this.role = role; this.repath = 0; p.path = []; }
      const radius = [4,Infinity,7,11][role] ;
      if (gap > radius && m.time >= this.repath && p.target < 0) {
        this.repath = m.time + .65;
        const a = p.pos, b = user.pos;
        const route = m.nav.findPath([a.x,a.y,a.z],[b.x,b.y,b.z],{radius:RADIUS},new NavMeshPath());
        if (route.pointCount) p.path = Array.from({length:route.pointCount},(_,i)=>({
          x:route.points[3*i] ,y:route.points[3*i+1] ,z:route.points[3*i+2] 
        }));
      }
      const c = botCommand(m,p,STEP$1);
      if (p.target >= 0) {
        if (role === 0) { c.forward = 0; c.strafe = (c.strafe ?? 0)*.4; }
        if (role === 2) { c.crouch = true; c.forward = -0.2; }
        if (role === 3) c.strafe = Math.sign(c.strafe ?? 0);
      } else if (role !== 1) {
        if (gap > radius) c.sprint = true;
        else if (role === 0 || role === 2) c.forward = gap < 1.8 ? -0.3 : .16;
      }
      return c;
    }
  }

  const cache = new Map                                                              ();
  /** Fixed-duration offline two-v-two scenarios with a scripted teammate. */
  function supportArena(seed        , policy         )         {
    const style = seed%2 ? 'press':'guard';
    const choose         = policy ?? (()=>style==='guard'?0:1);
    // Identical actions for every observed input imply the same deterministic trajectory.
    // Only cache training trajectories. Evaluate held-out seeds and replays from scratch.
    const training = seed % 20 < 10;
    const runs = training ? cache.get(seed) ?? [] : [];
    for (const run of runs) if ([...run.trace].every(([obs, action])=>choose(obs)===action)) return run.score;
    const trace = new Map                    (), seen = new Map               ();
    const record         = obs => {
      const key = obs.reduce((v,b)=>v*2+Number(b),0);
      const prior = seen.get(key);
      if (prior !== undefined) return prior;
      const action = choose(obs);
      trace.set(obs,action); seen.set(key,action);
      return action;
    };
    const s = createMatch$1('ice-arena', seed * 569, 2);
    s.phase = 'playing';
    const partner = s.fighters[1] , player = s.fighters[0] ;
    partner.controller = 'external';
    const pilot = new Support(), commands = new Map                ();
    let nearby = 0, moving = 0;
    for (let i=0; i<245 && s.phase==='playing'; i++) {
      commands.set(0,{forward: i < 210 ? 1 : .45, strafe: i < 100 ? (seed % 3 - 1)*.5 : 0, yaw:Math.sin(seed)*.36});
      commands.set(1,pilot.decide(s,style,record));
      tick(s,commands);
      const gap=Math.hypot(partner.pos.x-player.pos.x,partner.pos.z-player.pos.z);
      if (!Number.isFinite(gap)) throw Error('Invalid position');
      if (partner.alive && partner.moving) moving++;
      if (player.alive && partner.alive && gap >= 1.5 && gap < 8) nearby++;
    }
    if (!moving) throw Error('No companion movement');
    const score = Math.round(nearby + 200*partner.kills + 100*s.scores[0] + Math.max(0,player.hp) + Math.max(0,partner.hp));
    if (cache.size > 25) cache.clear();
    if (runs.length < 20) runs.push({trace, score});
    if (training) cache.set(seed,runs);
    return score;
  }

  const pockets = [-1,1].flatMap(sign=>[-380,0,380].map(x=>({x,y:sign*(x===0?214:210)})));
  const distance$1 = (a      ,b      )=>Math.hypot(b.x-a.x,b.y-a.y);
  function direction(a      ,b      )       {
    const d=distance$1(a,b)||1;
    return {x:(b.x-a.x)/d,y:(b.y-a.y)/d};
  }
  function clear(a      ,b      ,reds        ,target      )         {
    const dx=b.x-a.x,dy=b.y-a.y;
    return reds.every(p=>{
      if(p===target)return true;
      const t=Math.max(0,Math.min(1,((p.x-a.x)*dx+(p.y-a.y)*dy)/(dx*dx+dy*dy||1)));
      return Math.hypot(p.x-a.x-t*dx,p.y-a.y-t*dy)>=28;
    });
  }

  /** Aim the centre of the cue ball one diameter behind a red. Power is a fraction of max pull. */
  function chooseShot(cue      ,reds        ,style      ,policy        )                {
    if(!reds.length)return;
    const nearest=reds.reduce((a,b)=>distance$1(cue,a)<distance$1(cue,b)?a:b);
    const mode=policy?.([style==='guard',reds.length<=3,distance$1(cue,nearest)>200,Math.abs(cue.y)>105])
      ?? (style==='guard'?0:1);
    let best=Infinity,shot               ;
    for(const red of reds) for(const hole of pockets){
      const out=direction(red,hole),ghost={x:red.x-28*out.x,y:red.y-28*out.y};
      if(Math.abs(ghost.x)>366||Math.abs(ghost.y)>196)continue;
      const aim=direction(cue,ghost),cos=aim.x*out.x+aim.y*out.y;
      if(cos<.32||!clear(cue,ghost,reds,red)||!clear(red,hole,reds,red))continue;
      const a=distance$1(cue,ghost),b=distance$1(red,hole);
      const cost=[a,b,a+b+600*(1-cos),a*b/cos][mode] ;
      if(cost>=best)continue;
      best=cost;
      shot={...aim,power:Math.min(.86,.11+(a+b/cos)/2550)};
    }
    // Break up a closed rack or play a direct contact when no straight pocket is open.
    if(shot)return shot;
    const aim=direction(cue,nearest);
    if(aim.x===0&&aim.y===0)return {x:1,y:0,power:.28};
    const rack=reds.length===10 && reds.every(p=>distance$1(p,nearest)<125);
    return {...aim,power:rack?[.49,.68,.56,.6][mode] :.28};
  }

  /** Reproducible single-stroke tests. Trace the first collision and the red's tangent-free path.
   * No cushion rebounds here. Live strokes use the game's own rigid bodies. */
  function poolArena(maxImpulse       ) {
    return (seed       ,policy        )       =>{
      let state=seed*71,score=0;
      const random=()=>((state=(Math.imul(state,1664525)+1013904223)>>>0)/4294967296);
      for(let i=0;i<32;i++){
        const points        =[];
        for(let j=0;j<80&&points.length<3+i%6;j++){
          const p={x:random()*680-340,y:random()*356-178};
          if(points.every(q=>distance$1(p,q)>40))points.push(p);
        }
        const cue=points.shift() ;
        const shot=chooseShot(cue,points,seed%2?'press':'guard',policy) ;
        // Perturb aim in proportion to stroke strength to test tolerance of hard shots.
        const theta=Math.atan2(shot.y,shot.x)+(random()-.5)*(.01+.007*shot.power*maxImpulse);
        const x=Math.cos(theta),y=Math.sin(theta);
        let first=shot.power*maxImpulse*1100,hit                ;
        for(const red of points){
          const dx=red.x-cue.x,dy=red.y-cue.y,off=dx*y-dy*x;
          const t=dx*x+dy*y-Math.sqrt(Math.max(0,784-off*off));
          if(Math.abs(off)<28&&t>0&&t<first){first=t;hit=red;}
        }
        if(!hit)continue;
        score++;
        const axis=direction({x:cue.x+x*first,y:cue.y+y*first},hit);
        const reach=(shot.power*maxImpulse*1100-first)*(axis.x*x+axis.y*y)*.85;
        for(const h of pockets){
          const dx=h.x-hit.x,dy=h.y-hit.y,t=dx*axis.x+dy*axis.y;
          if(t>0&&t<=reach&&Math.abs(dx*axis.y-dy*axis.x)<24&&clear(hit,h,points,hit)){score+=9;break;}
        }
      }
      return score;
    };
  }

  /** Fixed-step, seeded simulation. Coordinates are logical pixels; no browser APIs. */
  const SIZE = 416;
  const TILE = 16;
  const GRID = 26;
  const STEP = 1 / 60;
                                                                                   
                                        
                                                                            
                                                                                
  const POWERUPS = ['star', 'shield', 'bomb', 'clock', 'shovel', 'life']         ;
                                                    
  const POWERUP_NAMES                              = {
    star: '火力升级', shield: '无敌护盾', bomb: '全屏爆破', clock: '时间冻结', shovel: '基地加固', life: '额外生命',
  };
  const VECTORS = [{ x: 0, y: -1 }, { x: 1, y: 0 }, { x: 0, y: 1 }, { x: -1, y: 0 }]         ;
  const ENEMY_STATS = {
    scout: { speed: 56, hp: 1, points: 100, cooldown: 110 },
    runner: { speed: 92, hp: 1, points: 200, cooldown: 125 },
    gunner: { speed: 62, hp: 2, points: 300, cooldown: 65 },
    heavy: { speed: 42, hp: 4, points: 400, cooldown: 100 },
  };
                         
                                                                                           
                                                                                  
                                               
   
                           
                                                                                                         
   
                                                                                              
                                                                                                  
                                                                                          
                              
                                                                                     
                                                                                             
                                                                                     
                                                                                            
                                                              
                                                                             
   
                                                                       
  const IDLE        = { direction: null, fire: false };
  const STAGE_NAMES = ['边境哨所', '冰封峡谷', '海岸防线', '密林伏击', '钢铁要塞'];
  // Each character is a 32-pixel block composed of four destructible 16-pixel cells.
  const MAPS = [
    ['.............', '.B.BB.BB.B.B.', '.B.B...B.B.B.', '...B.S.S.B...', '.B...F.F...B.', '.BBB.F.F.BBB.', '.....WWW.....', '.BSB.....BSB.', '.B...BBB...B.', '...F.BBB.F...', '.B.F.....F.B.', '.............', '.............'],
    ['.............', '.N.B.N.N.B.N.', '.N.B.N.N.B.N.', '...S.....S...', '.BB.NNNNN.BB.', '....N.S.N....', '.NN.N.S.N.NN.', '.BB.N...N.BB.', '....N.B.N....', '.SS...B...SS.', '.N..B...B..N.', '.............', '.............'],
    ['.............', '.BB..B.B..BB.', '..W.......W..', '..W.B.S.B.W..', '..W.B...B.W..', '.FW...B...WF.', '.FWW..B..WWF.', '......S......', '.BB.W...W.BB.', '....W.B.W....', '.FF...B...FF.', '.............', '.............'],
    ['.............', '.F.B.F.F.B.F.', '.F.B.F.F.B.F.', '...F.....F...', '.BSF.B.B.FSB.', '.F...F.F...F.', '.FBB.F.F.BBF.', '.....S.S.....', '.FFF.....FFF.', '.B...B.B...B.', '...F.....F...', '.............', '.............'],
    ['.............', '.S.B.S.S.B.S.', '.S.B.....B.S.', '...BB.S.BB...', '.S....S....S.', '.S.BW...WB.S.', '...BW.S.WB...', '.S....S....S.', '.S.B.....B.S.', '...B.F.F.B...', '.BB..F.F..BB.', '.............', '.............'],
  ]         ;
  const TERRAIN                          = { '.': 'ground', B: 'brick', S: 'steel', N: 'snow', W: 'water', F: 'forest' };
  const FORT_CELLS = Array.from({ length: GRID * GRID }, (_, i) => i).filter(i => {
    const x = i % GRID; const y = Math.floor(i / GRID);
    return (y === 23 && x >= 11 && x <= 14) || ((x === 11 || x === 14) && y >= 24);
  });
  function createMap(stage        )            {
    const layout = MAPS[Math.max(0, Math.min(MAPS.length - 1, stage - 1))] ;
    const tiles = Array.from({ length: GRID * GRID }, (_, i) =>
      TERRAIN[layout[Math.floor(i / GRID / 2)] [Math.floor((i % GRID) / 2)] ] ?? 'ground');
    for (const i of FORT_CELLS) tiles[i] = 'brick';
    // The opening stage has a second roof layer; both player exit lanes stay open.
    if (stage === 1) for (let x = 11; x <= 14; x++) tiles[22 * GRID + x] = 'brick';
    return tiles;
  }
  function random$1(state           )         {
    state.seed = (Math.imul(state.seed, 1664525) + 1013904223) >>> 0;
    return state.seed / 0x100000000;
  }
  function createTank(state           , kind          , x        , y        , player = 0, carrier = false)       {
    return { id: state.nextId++, kind, player, x, y, direction: player ? 0 : 2,
      hp: kind === 'player' ? 1 : ENEMY_STATS[kind].hp,
      level: player ? state.players[player - 1] .level : 0, carrier, shield: player ? 180 : 55,
      cooldown: player ? 0 : 40, ai: 60, slide: 0, moving: false };
  }
  function createGame(mode        = 1, seed = 1985)            {
    const state            = {
      version: 1, seed: seed >>> 0, tick: 0, stage: 1, mode, phase: 'playing', tiles: createMap(1),
      tanks: [], bullets: [], pickups: [], effects: [], players: Array.from({ length: mode }, () => ({ lives: 3, score: 0, level: 0, respawn: 0 })),
      queue: 16, spawned: 0, killed: 0, total: 16, spawnTimer: 35, nextId: 1, baseAlive: true,
      freeze: 0, fortify: 0, stageTimer: 0, message: '守住基地，清除全部敌军', messageTimer: 210, sounds: [],
    };
    for (let p = 1; p <= mode; p++) state.tanks.push(createTank(state, 'player', p === 1 ? 144 : 272, 400, p));
    return state;
  }
  function overlap(ax        , ay        , bx        , by        , distance        )          {
    return Math.abs(ax - bx) < distance && Math.abs(ay - by) < distance;
  }
  function tileAt(state           , x        , y        )          {
    return state.tiles[Math.floor(y / TILE) * GRID + Math.floor(x / TILE)] ?? 'steel';
  }
  function canMove(state           , tank      , x        , y        )          {
    const half = 12;
    if (x < half || y < half || x > SIZE - half || y > SIZE - half || overlap(x, y, 208, 400, 27)) return false;
    for (let row = Math.floor((y - half) / TILE); row <= Math.floor((y + half - 0.01) / TILE); row++) {
      for (let col = Math.floor((x - half) / TILE); col <= Math.floor((x + half - 0.01) / TILE); col++) {
        const tile = state.tiles[row * GRID + col];
        if (tile === 'brick' || tile === 'steel' || tile === 'water') return false;
      }
    }
    return !state.tanks.some(other => other.id !== tank.id && overlap(x, y, other.x, other.y, 25));
  }
  function movementOrigin(state           , tank      , direction           )                           {
    if (tank.direction % 2 !== direction % 2) {
      const x = direction % 2 ? tank.x : Math.round(tank.x / 16) * 16;
      const y = direction % 2 ? Math.round(tank.y / 16) * 16 : tank.y;
      if (Math.abs(x - tank.x) <= 6 && Math.abs(y - tank.y) <= 6 && canMove(state, tank, x, y)) return { x, y };
    }
    return { x: tank.x, y: tank.y };
  }
  function move$1(state           , tank      , direction           , speed        )          {
    const origin = movementOrigin(state, tank, direction);
    tank.x = origin.x; tank.y = origin.y;
    tank.direction = direction;
    const v = VECTORS[direction];
    const x = tank.x + v.x * speed * STEP; const y = tank.y + v.y * speed * STEP;
    if (!canMove(state, tank, x, y)) return false;
    tank.x = x; tank.y = y; return true;
  }
  function fire(state           , tank      )       {
    const limit = tank.player && tank.level >= 2 ? 2 : 1;
    if (tank.cooldown > 0 || state.bullets.filter(b => b.owner === tank.id).length >= limit) return;
    const v = VECTORS[tank.direction];
    state.bullets.push({ id: state.nextId++, owner: tank.id, player: tank.player,
      x: tank.x + v.x * 16, y: tank.y + v.y * 16, direction: tank.direction,
      power: tank.player ? tank.level : (tank.kind === 'gunner' ? 1 : 0) });
    tank.cooldown = tank.kind === 'player' ? (tank.level >= 1 ? 16 : 25) : ENEMY_STATS[tank.kind].cooldown;
    if (tank.player) state.sounds.push('shoot');
  }
  function dropPowerup(state           )       {
    const positions                                  = [];
    // Search cells reachable by tanks from either starting lane. Never place loot in water or sealed rooms.
    const visited = new Set        (); const pending = [{ x: 144, y: 400 }, { x: 272, y: 400 }];
    const probe = { id: -1 }        ;
    // Dynamic actors may leave; only static topology controls pickup reachability.
    const topology = { ...state, tanks: [] };
    for (let i = 0; i < pending.length; i++) {
      const point = pending[i] ; const key = point.y * SIZE + point.x;
      if (visited.has(key) || !canMove(topology, probe, point.x, point.y)) continue;
      visited.add(key);
      if (point.y < 368) positions.push(point);
      for (const v of VECTORS) pending.push({ x: point.x + v.x * 16, y: point.y + v.y * 16 });
    }
    const point = positions[Math.floor(random$1(state) * positions.length)] ?? { x: 144, y: 400 };
    const kind = POWERUPS[Math.floor(random$1(state) * POWERUPS.length)] ;
    state.pickups.push({ id: state.nextId++, kind, ...point, ttl: 900 });
    if (state.pickups.length > 5) state.pickups.shift();
    state.message = `发现补给 · ${POWERUP_NAMES[kind]}`; state.messageTimer = 160;
  }
  function destroy(state           , tank      , credit        )       {
    state.tanks = state.tanks.filter(t => t.id !== tank.id);
    state.effects.push({ x: tank.x, y: tank.y, ttl: 25, kind: 'blast' });
    state.sounds.push('explode');
    if (tank.player) {
      const player = state.players[tank.player - 1] ;
      player.lives--; player.level = 0; player.respawn = 90;
    } else {
      state.killed++;
      if (credit > 0) state.players[credit - 1] .score += ENEMY_STATS[tank.kind                               ].points;
      if (tank.carrier) dropPowerup(state);
    }
  }
  function applyPowerup(state           , tank      , kind             )       {
    if (!tank.player) return;
    const player = state.players[tank.player - 1] ;
    player.score += 500;
    if (kind === 'star') { tank.level = Math.min(3, tank.level + 1); player.level = tank.level; }
    if (kind === 'shield') tank.shield = 600;
    if (kind === 'life') player.lives++;
    if (kind === 'clock') { state.freeze = 600; state.bullets = state.bullets.filter(b => b.player > 0); }
    if (kind === 'shovel') { state.fortify = 1200; for (const i of FORT_CELLS) state.tiles[i] = 'steel'; }
    if (kind === 'bomb') {
      for (const enemy of [...state.tanks].filter(t => !t.player)) destroy(state, enemy, tank.player);
      state.bullets = state.bullets.filter(b => b.player > 0);
    }
    state.message = `P${tank.player} 获得 ${POWERUP_NAMES[kind]}`; state.messageTimer = 160;
    state.sounds.push('pickup');
  }
  function updateBullets(state           )       {
    const removed = new Set        ();
    for (const bullet of state.bullets) {
      if (removed.has(bullet.id)) continue;
      const v = VECTORS[bullet.direction];
      const distance = (bullet.power >= 1 ? 300 : 220) * STEP;
      // Substeps prevent tunneling through walls, tanks, or opposing projectiles.
      for (let sub = 0; sub < 3; sub++) {
        bullet.x += v.x * distance / 3; bullet.y += v.y * distance / 3;
        let hit = bullet.x < 0 || bullet.y < 0 || bullet.x >= SIZE || bullet.y >= SIZE;
        if (!hit && overlap(bullet.x, bullet.y, 208, 400, 15)) {
          state.baseAlive = false; hit = true;
          state.effects.push({ x: 208, y: 400, ttl: 40, kind: 'blast' });
        }
        const cells = new Set        ();
        for (const side of [-2, 2]) {
          const x = bullet.x + (v.x ? 0 : side); const y = bullet.y + (v.y ? 0 : side);
          if (x >= 0 && y >= 0 && x < SIZE && y < SIZE) cells.add(Math.floor(y / TILE) * GRID + Math.floor(x / TILE));
        }
        for (const cell of cells) {
          const terrain = state.tiles[cell];
          if (terrain === 'brick' || terrain === 'steel') {
            hit = true;
            if (terrain === 'brick' || (bullet.player > 0 && bullet.power >= 3)) state.tiles[cell] = 'ground';
          }
        }
        if (!hit) {
          for (const tank of state.tanks) {
            if (tank.id === bullet.owner || Boolean(tank.player) === Boolean(bullet.player)) continue;
            if (overlap(tank.x, tank.y, bullet.x, bullet.y, 14)) {
              hit = true;
              if (tank.shield <= 0 && --tank.hp <= 0) destroy(state, tank, bullet.player);
              break;
            }
          }
        }
        if (!hit) {
          const opposite = state.bullets.find(b => b.id !== bullet.id && !removed.has(b.id)
            && Boolean(b.player) !== Boolean(bullet.player) && overlap(bullet.x, bullet.y, b.x, b.y, 6));
          if (opposite) { removed.add(opposite.id); hit = true; }
        }
        if (hit) {
          removed.add(bullet.id); state.effects.push({ x: bullet.x, y: bullet.y, ttl: 8, kind: 'spark' });
          if (bullet.player) state.sounds.push('hit');
          break;
        }
      }
    }
    state.bullets = state.bullets.filter(b => !removed.has(b.id));
  }
  function chooseDirection(state           , tank      )            {
    const targets = state.tanks.filter(t => t.player);
    const target = random$1(state) < 0.48 ? { x: 208, y: 400 } : (targets[Math.floor(random$1(state) * targets.length)] ?? { x: 208, y: 400 });
    const preferred            = Math.abs(target.x - tank.x) > Math.abs(target.y - tank.y)
      ? (target.x > tank.x ? 1 : 3) : (target.y > tank.y ? 2 : 0);
    const candidates              = [preferred, 0, 1, 2, 3];
    if (random$1(state) < 0.3) candidates.unshift(Math.floor(random$1(state) * 4)             );
    const reverse = (tank.direction + 2) % 4;
    // Prefer enough room to travel a cell, and reverse only to escape a dead end.
    // Probe the same aligned origin as movement, including the intervening path.
    const ordered = [...new Set(candidates)].filter(dir => dir !== reverse);
    ordered.push(reverse             );
    for (const distance of [TILE, ENEMY_STATS[tank.kind                               ].speed * STEP + state.stage * 2 * STEP]) {
      for (const dir of ordered) {
        const origin = movementOrigin(state, tank, dir); const v = VECTORS[dir];
        let clear = true;
        for (let part = 1; part <= 4; part++) {
          if (!canMove(state, tank, origin.x + v.x * distance * part / 4, origin.y + v.y * distance * part / 4)) { clear = false; break; }
        }
        if (clear) return dir;
      }
    }
    // A surrounded tank keeps aiming/firing instead of picking a blocked heading.
    return tank.direction;
  }
  function spawnEnemy(state           )       {
    if (state.queue <= 0 || state.tanks.filter(t => !t.player).length >= (state.mode === 2 ? 6 : 4)) return;
    for (let attempt = 0; attempt < 3; attempt++) {
      const x = [16, 208, 400][(state.spawned + attempt) % 3] ;
      if (state.tanks.some(t => overlap(t.x, t.y, x, 16, 32))) continue;
      const kinds                                     = ['scout', 'runner', 'scout', 'gunner', 'heavy', 'runner'];
      const kind = kinds[(state.spawned + state.stage - 1) % kinds.length] ;
      const tank = createTank(state, kind, x, 16, 0, state.spawned % 4 === 2);
      state.tanks.push(tank); state.effects.push({ x, y: 16, kind: 'spawn', ttl: 35 });
      state.queue--; state.spawned++; state.spawnTimer = Math.max(65, 150 - state.stage * 10); return;
    }
  }
  function nextStage(state           )       {
    if (state.stage >= STAGE_NAMES.length) { state.phase = 'victory'; return; }
    state.stage++; state.tiles = createMap(state.stage); state.tanks = []; state.bullets = [];
    state.pickups = []; state.effects = []; state.freeze = 0; state.fortify = 0; state.stageTimer = 0;
    state.total = 14 + state.stage * 2; state.queue = state.total; state.killed = 0; state.spawned = 0; state.spawnTimer = 90;
    state.phase = 'playing'; state.message = `第 ${state.stage} 关 · ${STAGE_NAMES[state.stage - 1]}`; state.messageTimer = 200;
    for (let p = 1; p <= state.mode; p++) {
      const player = state.players[p - 1] ;
      // A knocked-out co-op partner rejoins at the next checkpoint.
      player.lives = Math.max(1, player.lives); player.respawn = 0;
      state.tanks.push(createTank(state, 'player', p === 1 ? 144 : 272, 400, p));
    }
  }
  function stepGame(state           , inputs                   = [])       {
    state.sounds = [];
    if (state.phase !== 'playing' && state.phase !== 'cleared') return;
    state.tick++;
    state.effects = state.effects.filter(e => --e.ttl > 0);
    state.messageTimer = Math.max(0, state.messageTimer - 1);
    if (state.phase === 'cleared') { if (--state.stageTimer <= 0) nextStage(state); return; }
    state.freeze = Math.max(0, state.freeze - 1);
    if (state.fortify > 0 && --state.fortify === 0) for (const i of FORT_CELLS) state.tiles[i] = 'brick';
    if (--state.spawnTimer <= 0 && state.freeze === 0) spawnEnemy(state);
    for (const tank of [...state.tanks]) {
      if (!state.tanks.includes(tank)) continue;
      tank.shield = Math.max(0, tank.shield - 1); tank.moving = false;
      if (!tank.player && state.freeze > 0) continue;
      tank.cooldown = Math.max(0, tank.cooldown - 1);
      if (tank.player) {
        const input = inputs[tank.player - 1] ?? IDLE;
        if (input.direction !== null) {
          tank.moving = move$1(state, tank, input.direction, 88 + tank.level * 5);
          tank.slide = tileAt(state, tank.x, tank.y) === 'snow' ? 20 : 0;
        } else if (tank.slide > 0) {
          tank.moving = move$1(state, tank, tank.direction, 88 * tank.slide-- / 20);
          if (!tank.moving || tileAt(state, tank.x, tank.y) !== 'snow') tank.slide = 0;
        }
        if (input.fire) fire(state, tank);
        for (const item of [...state.pickups]) {
          if (overlap(tank.x, tank.y, item.x, item.y, 24)) {
            state.pickups = state.pickups.filter(p => p.id !== item.id); applyPowerup(state, tank, item.kind);
          }
        }
      } else {
        let direction = tank.direction;
        if (--tank.ai <= 0) { direction = chooseDirection(state, tank); tank.ai = 60 + Math.floor(random$1(state) * 60); }
        tank.moving = move$1(state, tank, direction, ENEMY_STATS[tank.kind                               ].speed + state.stage * 2);
        // Wait up to 0.4s for traffic/brick fire before choosing another route.
        // Never reset this countdown every blocked frame or it cannot expire.
        if (!tank.moving) { tank.ai = Math.min(tank.ai, 24); fire(state, tank); }
        if (tank.cooldown <= 0 && random$1(state) < 0.08) fire(state, tank);
      }
    }
    updateBullets(state);
    state.pickups = state.pickups.filter(p => --p.ttl > 0);
    for (let p = 1; p <= state.mode; p++) {
      const player = state.players[p - 1] ;
      if (player.lives <= 0 || state.tanks.some(t => t.player === p)) continue;
      if (player.respawn > 0) { player.respawn--; continue; }
      const tank = createTank(state, 'player', p === 1 ? 144 : 272, 400, p);
      if (canMove(state, tank, tank.x, tank.y)) state.tanks.push(tank);
    }
    if (!state.baseAlive || state.players.every(p => p.lives <= 0)) {
      state.phase = 'gameover'; state.message = state.baseAlive ? '所有坦克已耗尽' : '基地被摧毁'; state.sounds.push('over');
    } else if (state.queue === 0 && !state.tanks.some(t => !t.player)) {
      state.phase = 'cleared'; state.stageTimer = 180; state.sounds.push('clear');
      state.message = state.stage === STAGE_NAMES.length ? '防线守住了！' : '区域肃清 · 即将进入下一关'; state.messageTimer = 180;
      for (const player of state.players) player.score += 1000;
    }
  }

  const dirs = [0, 1, 2, 3]         ;
  const dx = [0, 1, 0, -1]         , dy = [-1, 0, 1, 0]         ;
  const distance = (a       , b       ) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y);
  const idle = ()        => ({ direction: null, fire: false });

  // Never aim through the base or its protective ring, even if the target moves after firing.
  function safeRay(p       , d           )          {
    if (d === 0) return p.y < 344 || Math.abs(p.x - 208) > 36;
    if (d === 2) return Math.abs(p.x - 208) > 36;
    return p.y < 344 || (d === 1 ? p.x > 244 : p.x < 172);
  }
  function aim(s           , p       , t       )                   {
    const d = Math.abs(t.x - p.x) < 11 ? (t.y > p.y ? 2 : 0)
      : Math.abs(t.y - p.y) < 11 ? (t.x > p.x ? 1 : 3) : null;
    if (d === null || !safeRay(p, d)) return null;
    for (let k = 16; k < distance(t, p) - 12; k += 8) {
      const col = Math.floor((p.x + dx[d] * k) / 16), row = Math.floor((p.y + dy[d] * k) / 16);
      if (s.tiles[row * 26 + col] === 'steel') return null;
    }
    return d;
  }
  class Wingman {
            role                  ;
            target               = null;
            until = -1;
    reset()       { this.target = null; this.until = -1; }

    decide(s           , tactic        , passable                , policy         , support          )        {
      const me = s.tanks.find(t => t.player === 2);
      if (!me || s.mode !== 2 || s.phase !== 'playing') return idle();
      const base = { x: 208, y: 400 };
      // Leaves choose among defend, pursue, intercept and resupply. Safety always has priority.
      if(this.role!==support){this.reset();this.role=support;}
      const ally=s.tanks.find(t=>t.player===1);
      const custom = policy?.([tactic === 'guard', s.tanks.some(t => !t.player && t.y > 225),
        s.pickups.length > 0, me.y < 208]) ?? (tactic === 'guard' ? 0 : 1);
      const mode=support==='cover'||support==='base'?0:support==='rescue'?2:support==='lead'?1:custom;
      const rank = (t      ) => support==='rescue' && ally ? distance(t,ally)*3+distance(t,me) : distance(t, me) + distance(t, base) * (mode === 0 ? 2 : mode === 2 ? 1 : 0.3);
      const foes = s.tanks.filter(t => !t.player).sort((a, b) => rank(a) - rank(b) || a.id - b.id);
      const can = (d           ) => passable(s, me, me.x + dx[d] * 3, me.y + dy[d] * 3);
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
        const queue         = [{ ...start, steps: 0, first: null }];
        const seen = new Set([start.y * 416 + start.x]);
        const goal = foes[0] ?? { x: 272, y: mode === 0 ? 320 : 208 };
        // Cover the approach opposite the player. Keep a free corridor for 1P.
        const flank=ally && support==='cover'?{x:ally.x<208?288:128,y:304}:undefined;
        let best = Infinity;
        this.target = null;
        for (let i = 0; i < queue.length; i++) {
          const p = queue[i] ;
          const score = p.steps * 8 + distance(p, goal) * 0.55
            + (flank ? distance(p,flank)*0.95 : 0)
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
      const d            = Math.abs(x) > Math.abs(y) ? (x > 0 ? 1 : 3) : (y > 0 ? 2 : 0);
      if (!can(d)) { this.reset(); return idle(); }
      return { direction: d, fire: false };
    }
  }

  const WALL_Z = 220;
  const GOAL_X = 468;
  const PADDLE_X = 372;
  const PADDLE_HALF_WIDTH = 18;
  const PADDLE_HALF_DEPTH = 58;
  const PADDLE_LIMIT_Z = 154;
  const BALL_RADIUS = 17;
  const INITIAL_BALL_SPEED = 270;
  const MAX_BALL_SPEED = 760;

                                  
                       
                       
                        
                        
   

                                  
                                                                                                                                
                                                                                                                                                           
                                                                   

                                   
                                 
                                                   
   

  function clampPaddleZ(value        )         {
    return Math.max(-PADDLE_LIMIT_Z, Math.min(PADDLE_LIMIT_Z, value));
  }

  function serveVelocity(direction        , angle        , speed = INITIAL_BALL_SPEED)                            {
    const safeAngle = Math.max(-0.56, Math.min(0.56, angle));
    const safeSpeed = Math.max(INITIAL_BALL_SPEED, Math.min(MAX_BALL_SPEED, speed));
    return [Math.cos(safeAngle) * safeSpeed * direction, Math.sin(safeAngle) * safeSpeed];
  }

  function stepPongBall(
    state               ,
    deltaSeconds        ,
    leftPaddleZ        ,
    rightPaddleZ        ,
  )                 {
    const dt = Math.max(0, Math.min(1 / 30, deltaSeconds));
    let x = state.x + state.vx * dt;
    let z = state.z + state.vz * dt;
    let vx = state.vx;
    let vz = state.vz;
    const events                       = [];

    if (z + BALL_RADIUS >= WALL_Z && vz > 0) {
      z = WALL_Z - BALL_RADIUS;
      const speed = acceleratedSpeed(vx, vz, 1.018, 1.2);
      const directionLength = Math.hypot(vx, vz) || 1;
      vx = vx / directionLength * speed;
      vz = -Math.abs(vz / directionLength * speed);
      events.push({ type: 'wall', side: 'bottom', x, z: WALL_Z, speed });
    } else if (z - BALL_RADIUS <= -WALL_Z && vz < 0) {
      z = -WALL_Z + BALL_RADIUS;
      const speed = acceleratedSpeed(vx, vz, 1.018, 1.2);
      const directionLength = Math.hypot(vx, vz) || 1;
      vx = vx / directionLength * speed;
      vz = Math.abs(vz / directionLength * speed);
      events.push({ type: 'wall', side: 'top', x, z: -WALL_Z, speed });
    }

    if (vx < 0 && x - BALL_RADIUS <= -PADDLE_X + PADDLE_HALF_WIDTH && x > -PADDLE_X - PADDLE_HALF_WIDTH - BALL_RADIUS) {
      const collision = paddleBounce('left', z, leftPaddleZ, vx, vz);
      if (collision) {
        x = -PADDLE_X + PADDLE_HALF_WIDTH + BALL_RADIUS;
        vx = collision.vx;
        vz = collision.vz;
        events.push({ type: 'paddle', side: 'left', x: -PADDLE_X + PADDLE_HALF_WIDTH, z, speed: collision.speed, offset: collision.offset });
      }
    } else if (vx > 0 && x + BALL_RADIUS >= PADDLE_X - PADDLE_HALF_WIDTH && x < PADDLE_X + PADDLE_HALF_WIDTH + BALL_RADIUS) {
      const collision = paddleBounce('right', z, rightPaddleZ, vx, vz);
      if (collision) {
        x = PADDLE_X - PADDLE_HALF_WIDTH - BALL_RADIUS;
        vx = collision.vx;
        vz = collision.vz;
        events.push({ type: 'paddle', side: 'right', x: PADDLE_X - PADDLE_HALF_WIDTH, z, speed: collision.speed, offset: collision.offset });
      }
    }

    if (x < -GOAL_X) events.push({ type: 'goal', scorer: 'right' });
    else if (x > GOAL_X) events.push({ type: 'goal', scorer: 'left' });

    return { ball: { x, z, vx, vz }, events };
  }

  function paddleBounce(
    side                  ,
    ballZ        ,
    paddleZ        ,
    vx        ,
    vz        ,
  )                                                                   {
    const reach = PADDLE_HALF_DEPTH + BALL_RADIUS;
    const distance = ballZ - paddleZ;
    if (Math.abs(distance) > reach) return null;
    const offset = Math.max(-1, Math.min(1, distance / reach));
    const speed = acceleratedSpeed(vx, vz, 1.055, 7);
    const angle = offset * 0.78;
    const direction = side === 'left' ? 1 : -1;
    return {
      vx: Math.cos(angle) * speed * direction,
      vz: Math.sin(angle) * speed,
      speed,
      offset,
    };
  }

  function acceleratedSpeed(vx        , vz        , multiplier        , bonus        )         {
    return Math.min(MAX_BALL_SPEED, Math.hypot(vx, vz) * multiplier + bonus);
  }

                                                                      

  function movePaddle(paddle                                 , axis        , seconds        )       {
    const response = 1 - Math.exp(-seconds * 18);
    paddle.velocity += (axis * 365 - paddle.velocity) * response;
    if (axis === 0) paddle.velocity *= Math.exp(-seconds * 12);
    paddle.z = clampPaddleZ(paddle.z + paddle.velocity * seconds);
    if (Math.abs(paddle.z) >= PADDLE_LIMIT_Z - 0.01) paddle.velocity = 0;
  }

  /** Predict a reflected approach using the same limits as the human controller. */
  function paddleAxis(ball               , z        , style       , policy         )             {
    const edge = WALL_Z - BALL_RADIUS;
    const remaining = Math.max(0, PADDLE_X - PADDLE_HALF_WIDTH - BALL_RADIUS - ball.x);
    const t = ball.vx > 0 ? remaining / ball.vx : 0;
    const direct = ball.z + ball.vz * t;
    const mode = policy?.([style === 'guard', Math.abs(direct) > edge, t < 0.45, Math.abs(ball.vz) > 160])
      ?? (style === 'guard' ? 0 : 1);
    const lead = [0.48, 0.79, 1, 1][mode] ;
    let target = ball.vx > 0 ? ball.z + ball.vz * t * lead : 0;
    if (ball.vx > 0) {
      const cycle = 4 * edge;
      target = edge - Math.abs(((target + edge) % cycle + cycle) % cycle - 2 * edge);
      if (mode === 3) target -= Math.sign(target || 1) * 36;
    }
    const diff = clampPaddleZ(target) - z;
    return Math.abs(diff) < 8 ? 0 : diff > 0 ? 1 : -1;
  }

  // Standalone deterministic simulations. Imports only rules, never the game renderer.

  function tank(seed, policy) {
    const state = createGame(2, seed);
    state.stage = seed % 5 + 1;
    state.tiles = createMap(state.stage);
    const pilot = new Wingman(), style = seed % 2 ? 'press' : 'guard';
    let travel = 0;
    for (let tick = 0; tick < 1050 && state.phase === 'playing'; tick++) {
      const cmd = pilot.decide(state, style, canMove, policy);
      const me = state.tanks.find(t => t.player === 2);
      if (cmd.fire && (!me || !safeRay(me, cmd.direction ?? me.direction))) throw Error('unsafe fire');
      stepGame(state, [undefined, cmd]);
      if (me?.moving) travel++;
    }
    if (!travel) throw Error('no input');
    return state.players[1].score + (state.baseAlive ? 500 : 0) + state.players[1].lives * 20;
  }

  function pong(seed, policy) {
    let score = 0;
    for (let i = 0; i < 24; i++) {
      const [vx, vz] = serveVelocity(1, 1.12 * ((seed * 57 + i * 37) % 101 / 100 - .5), 370 + (i * 73 + seed) % 390);
      let ball = { x: -290, z: (i * 89 + seed * 47) % 391 - 195, vx, vz };
      const p = { z: (i * 29 + seed) % 301 - 150, velocity: 0 };
      for (let t = 0; t < 200; t++) {
        const axis = paddleAxis(ball, p.z, seed % 2 ? 'press' : 'guard', policy);
        if (![-1, 0, 1].includes(axis)) throw Error('invalid move');
        movePaddle(p, axis, 1 / 60);
        const result = stepPongBall(ball, 1 / 60, 0, p.z);
        ball = result.ball;
        const hit = result.events.find(e => e.type === 'paddle');
        if (hit) { score += 100 + Math.round(20 * Math.abs(hit.offset)); break; }
        if (result.events.some(e => e.type === 'goal')) break;
      }
    }
    return score;
  }

  const games = new Map([['tank-v1', tank], ['pong-v1', pong]]);
  function evolve({ game, previous = '', round = 1, native = false, rust, transfer, proposals=[] }, arenas = new Map()) {
    const simulate = games.get(game) ?? arenas.get(game);
    if (!simulate || (previous && !compilePolicy(previous)) || !Number.isSafeInteger(round) || round < 1) throw Error('invalid request');
    let seed = round * 151;
    const pick = n => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return (seed >>> 8) % n; };
    const measure = (code, seeds) => {
      const program = compilePolicy(code);
      return seeds.reduce((sum, s) => sum + simulate(s, program), 0);
    };
    // Each suite covers all five maps under both styles, with disjoint seeds.
    const train = Array.from({ length: 10 }, (_, i) => round * 20 + i);
    const holdout = train.map(n => n + 10);
    if (rust) {
      if (!compilePolicy(rust)) throw Error('Missing Rust tactic');
      const run = (code, suite) => suite.map(seed => simulate(seed, compilePolicy(code)));
      return { game, previous, round, code: rust, train: [run(previous, train), run(rust, train)],
        test: [run(previous, holdout), run(rust, holdout), run(rust, holdout)] };
    }
    const pool = new Map();
    let champion = previous || '0120011';
    const initial = measure(previous, train);
    let best = initial;
    for(const code of proposals){
      if(code===previous||!compilePolicy(code)||pool.has(code)||pool.size>=8) throw Error('Invalid tactic seed');
      const score=measure(code,train);
      pool.set(code,score);
      if(score>best){best=score;champion=code;}
    }
    if (transfer && transfer !== previous && compilePolicy(transfer)) {
      const score = measure(transfer, train);
      pool.set(transfer, score);
      if (score > best) { best = score; champion = transfer; }
    }
    for (let n = 0; n < 96 && pool.size < 20; n++) {
      // Mutate predicates and leaves of the current winner, periodically restart from scratch.
      const ops = [...(transfer && n === 1 ? transfer : champion).slice(0,7)];
      if (n % 3 === 0) for (let i = 0; i < 7; i++) ops[i] = String(pick(4));
      else for (let i = 0; i < 2; i++) ops[pick(7)] = String(pick(4));
      // G must always select an independent branch; keep the two branches distinct.
      ops[0] = '0';
      for (const k of [1, 2]) if (ops[k] === '0') ops[k] = String(1 + pick(3));
      if (ops[3] === ops[5] && ops[4] === ops[6]) continue;
      let code = ops.join('');
      if(native && n % 3 === 2){
        // Search a learned set of four board prototypes. Keep the original
        // random stream stable for the remaining tree exploration.
        const shape = Math.imul(seed ^ (n*31), 2654435761) >>> 0;
        code += 'K' + (shape % 4096).toString(8).padStart(4,'0') + (1 + shape % 3);
      }

      if (pool.has(code) || code === previous || new Set(ops.slice(3)).size < 2) continue;
      const value = measure(code, train);
      pool.set(code, value);
      if (value > best) { best = value; champion = code; }
    }
    const before = measure(previous, holdout);
    const [code, score] = [...pool].sort((a, b) => b[1] - a[1])[0];
    const after = measure(code, holdout);
    const replay = measure(code, holdout);
    return { game, previous, round, code, ...(proposals.length?{tactics:proposals}:{}), candidates: pool.size, initial, score, before, after, replay };
  }

  /** One isolated WASM instance per game/worker. No filesystem, network or WASI imports. */
  async function createScorer(bytes              )                  {
    const { instance } = await WebAssembly.instantiate(bytes, {});
    const api = instance.exports                      ;
    const data = new Int32Array(api.memory.buffer, api.input(), 128);
    const decoder = new TextDecoder();
    const catalog        = Array.from({ length: api.fan_count() - 1 }, (_, n) => {
      const id = n + 1, start = api.fan_name(id), memory = new Uint8Array(api.memory.buffer);
      let end = start; while (memory[end]) end++;
      return { id, name: decoder.decode(memory.subarray(start, end)), value: api.fan_value(id), count: 1 };
    });
    return {
      catalog,
      analyze(hand) {
        if (![1, 4, 7, 10, 13].includes(hand.length)) throw new Error('Analysis requires a hand after discarding');
        data.set(hand); const shanten = api.shanten(hand.length);
        return { shanten, effective: Array.from({ length: 34 }, (_, i) => i).filter(i => data[64 + i]) };
      },
      shanten(hand) {
        if (![1, 4, 7, 10, 13].includes(hand.length)) throw new Error('Shanten requires a hand after discarding');
        data.set(hand); return api.shanten(hand.length);
      },
      score(hand        , melds        , win      , flowers        , flags        , round        , seat        )             {
        if (hand.length + melds.length * 3 !== 13 || hand.some(t => !Number.isInteger(t) || t < 0 || t > 33) || !Number.isInteger(win) || win < 0 || win > 33) return null;
        data.set(hand);
        melds.forEach((m, i) => {
          const kind = m.kind === 'chow' ? 1 : m.kind === 'pung' ? 2 : 3;
          data.set([kind, m.tiles[m.kind === 'chow' ? 1 : 0] , m.concealed ? 0 : 1, +m.promoted], 32 + i * 4);
        });
        const total = api.score(hand.length, melds.length, win, flowers, flags, round, seat);
        if (total < 0) return null;
        const counts = new Uint16Array(api.memory.buffer, api.fans(), api.fan_count());
        const items = catalog.filter(f => counts[f.id]).map(f => ({ ...f, count: counts[f.id]  }));
        return { fan: total - flowers, flowers, total, items };
      },
    };
  }

  const TILE_NAMES = Array.from({ length: 42 }, (_, t) => t < 27 ? `${t % 9 + 1}${['万', '条', '筒'][Math.floor(t / 9)]}` : ['东', '南', '西', '北', '中', '发', '白', '春', '夏', '秋', '冬', '梅', '兰', '竹', '菊'][t - 27] );
  const seat = (n        )       => ((n + 4) % 4)        ;
  const actionKey = (a        )         => `${a.type}:${a.tile ?? ''}:${a.tiles?.join(',') ?? ''}`;

  function log(s       , type        , who      , text        , tile       , tiles         )       {
    s.events.push({ index: s.events.length, hand: s.handIndex, type, seat: who, text, ...(tile === undefined ? {} : { tile }), ...(tiles ? { tiles: [...tiles] } : {}) });
  }
  function random(s       )         { let x = s.rng; x ^= x << 13; x ^= x >>> 17; x ^= x << 5; s.rng = x >>> 0; return s.rng / 4294967296; }
  function remove(hand        , t      )       { const i = hand.indexOf(t); if (i < 0) throw new Error('Tile is absent'); hand.splice(i, 1); }
  function remaining(s       )         { return Math.max(0, s.tail - s.head + 1); }
  function draw(s       , who      , back = false, kong = false)       {
    const p = s.players[who] ; s.turn = who; s.phase = 'turn'; s.drawn = null; s.replacement = kong;
    while (remaining(s)) {
      const t = s.wall[back ? s.tail-- : s.head++] ;
      if (t >= 34) { p.flowers.push(t); log(s, 'flower', who, `补花 ${TILE_NAMES[t]}`, t); back = true; s.replacement = false; continue; }
      p.hand.push(t); p.hand.sort((a, b) => a - b); s.drawn = t;
      log(s, 'draw', who, '摸牌'); return;
    }
    finish(s, null, null, null, false);
  }
  function startHand(s       )       {
    s.dealer = seat(s.handIndex % 4); s.turn = s.dealer; s.head = 0; s.tail = 143;
    s.last = null; s.responses = {}; s.drawn = null; s.replacement = false;
    s.wall = Array.from({ length: 144 }, (_, i) => i < 136 ? Math.floor(i / 4) : i - 102);
    for (let i = s.wall.length - 1; i > 0; i--) { const j = Math.floor(random(s) * (i + 1)); [s.wall[i], s.wall[j]] = [s.wall[j] , s.wall[i] ]; }
    s.players.forEach(p => { p.hand = []; p.melds = []; p.flowers = []; p.river = []; });
    log(s, 'start', s.dealer, `第 ${s.handIndex + 1} 局开始`);
    for (let n = 0; n < 13; n++) for (let k = 0; k < 4; k++) draw(s, seat(s.dealer + k));
    draw(s, s.dealer);
  }
  function createMatch(seedValue = 20261105, names = ['玩家', '青竹 AI', '白露 AI', '玄玉 AI'])        {
    const seed = seedValue >>> 0;
    const s        = { seed, rng: seed || 0x9e3779b9, revision: 0, handIndex: 0, dealer: 0, turn: 0, phase: 'turn', wall: [], head: 0, tail: -1,
      players: Array.from({ length: 4 }, (_, i) => ({ name: names[i] ?? `AI ${i + 1}`, hand: [], melds: [], flowers: [], river: [], score: 0, fan: 0, wins: 0 })),
      drawn: null, replacement: false, last: null, responses: {}, events: [], results: [], actions: [] };
    startHand(s); return s;
  }
  function publicCopies(s       , tile      )         {
    return s.players.reduce((n, p) => n + p.river.filter(t => t === tile).length + p.melds.filter(m => !m.concealed).reduce((a, m) => a + m.tiles.filter(t => t === tile).length, 0), 0);
  }
  function evaluateWin(s       , who      , scorer        )             {
    const selfDrawn = s.phase === 'turn'; const p = s.players[who] ;
    const winTile = selfDrawn ? s.drawn : s.last?.tile;
    if (winTile === null || winTile === undefined || selfDrawn && s.turn !== who) return null;
    const hand = [...p.hand]; if (selfDrawn) remove(hand, winTile);
    const visible = publicCopies(s, winTile) - (!selfDrawn && !s.last?.robKong ? 1 : 0);
    const initial = selfDrawn && s.turn === s.dealer && s.players.every(p => !p.river.length && !p.melds.length);
    const flags = +selfDrawn | (visible === 3 ? 2 : 0) | ((selfDrawn ? s.replacement : s.last?.robKong) ? 4 : 0) | (remaining(s) === 0 ? 8 : 0) | (initial ? 16 : 0);
    const result = scorer.score(hand, p.melds, winTile, p.flowers.length, flags, Math.floor(s.handIndex / 4), seat(who - s.dealer));
    return result && result.fan >= 8 ? result : null;
  }
  function legalActions(s       , who      , scorer        )           {
    if (s.phase === 'hand-over' || s.phase === 'match-over') return [];
    const p = s.players[who] ; const count = (t      ) => p.hand.filter(v => v === t).length;
    if (s.phase === 'turn') {
      if (s.turn !== who) return [];
      const actions           = [...new Set(p.hand)].map(tile => ({ type: 'discard', tile }));
      if (evaluateWin(s, who, scorer)) actions.unshift({ type: 'hu' });
      if (remaining(s) && s.drawn !== null) {
        for (const t of new Set(p.hand)) if (count(t) === 4) actions.push({ type: 'concealed-kong', tile: t });
        for (const m of p.melds) if (m.kind === 'pung' && count(m.tiles[0] ) > 0) actions.push({ type: 'add-kong', tile: m.tiles[0]  });
      }
      return actions;
    }
    if (!s.last || who === s.last.seat || s.responses[who]) return [];
    const t = s.last.tile, actions           = [{ type: 'pass' }];
    if (evaluateWin(s, who, scorer)) actions.push({ type: 'hu' });
    if (s.last.robKong || remaining(s) === 0) return actions;
    if (count(t) >= 2) actions.push({ type: 'pung', tile: t });
    if (count(t) >= 3) actions.push({ type: 'kong', tile: t });
    if (who === seat(s.last.seat + 1) && t < 27) {
      for (let start = t - 2; start <= t; start++) {
        if (start < 0 || Math.floor(start / 9) !== Math.floor(t / 9) || start % 9 > 6) continue;
        const tiles = [start, start + 1, start + 2], need = tiles.filter(v => v !== t);
        if (need.every(v => count(v))) actions.push({ type: 'chow', tile: t, tiles });
      }
    }
    return actions;
  }
  function finish(s       , winner             , from             , win            , selfDrawn         )       {
    const deltas = [0, 0, 0, 0];
    if (winner !== null && win) {
      if (!selfDrawn && s.last) {
        if (!s.last.robKong) s.players[s.last.seat] .river.pop();
        s.players[winner] .hand.push(s.last.tile); s.players[winner] .hand.sort((a, b) => a - b);
      }
      for (let i = 0; i < 4; i++) if (i !== winner) { const pay = 8 + (selfDrawn || i === from ? win.total : 0); deltas[i] = -pay; deltas[winner]  += pay; }
      s.players[winner] .fan += win.total; s.players[winner] .wins++;
      log(s, 'hu', winner, `${selfDrawn ? '自摸' : '和牌'} ${win.fan} 番 + ${win.flowers} 花`);
    } else log(s, 'drawn-hand', s.turn, '流局');
    s.players.forEach((p, i) => { p.score += deltas[i] ; });
    s.results.push({ hand: s.handIndex, winner, from, selfDrawn, win, deltas,
      hands: s.players.map(p => [...p.hand]),
      melds: structuredClone(s.players.map(p => p.melds)) });
    s.phase = s.handIndex === 15 ? 'match-over' : 'hand-over';
  }
  function resolveResponses(s       , scorer        )       {
    const last = s.last ;
    const order = [1, 2, 3].map(n => seat(last.seat + n));
    const winner = order.find(i => s.responses[i]?.type === 'hu');
    if (winner !== undefined) {
      const win = evaluateWin(s, winner, scorer) ;
      if (last.robKong) remove(s.players[last.seat] .hand, last.tile);
      finish(s, winner, last.seat, win, false); return;
    }
    if (last.robKong) {
      const p = s.players[last.seat] , meld = p.melds.find(m => m.kind === 'pung' && m.tiles[0] === last.tile) ;
      remove(p.hand, last.tile); meld.kind = 'kong'; meld.tiles.push(last.tile); meld.promoted = true;
      log(s, 'add-kong', last.seat, `加杠 ${TILE_NAMES[last.tile]}`, last.tile); s.last = null;
      draw(s, last.seat, true, true); return;
    }
    const claimant = order.find(i => ['pung', 'kong'].includes(s.responses[i]?.type ?? '')) ?? order.find(i => s.responses[i]?.type === 'chow');
    if (claimant === undefined) { s.last = null; draw(s, seat(last.seat + 1)); return; }
    const action = s.responses[claimant] , p = s.players[claimant] ;
    const tiles = action.type === 'chow' ? action.tiles  : Array(action.type === 'kong' ? 4 : 3).fill(last.tile)          ;
    const need = [...tiles]; remove(need, last.tile); need.forEach(t => remove(p.hand, t));
    s.players[last.seat] .river.pop();
    p.melds.push({ kind: action.type                            , tiles: [...tiles], from: last.seat, concealed: false, promoted: false });
    log(s, action.type, claimant, `${action.type === 'chow' ? '吃' : action.type === 'pung' ? '碰' : '明杠'} ${TILE_NAMES[last.tile]}`, last.tile, tiles);
    s.turn = claimant; s.drawn = null; s.replacement = false; s.last = null; s.phase = 'turn';
    if (action.type === 'kong') draw(s, claimant, true, true);
  }
  /** Validates before mutation, including stale decisions and exact chow composition. */
  function applyAction(s       , who      , action        , scorer        , revision = s.revision)       {
    if (revision !== s.revision) throw new Error('Stale decision revision');
    if (!legalActions(s, who, scorer).some(a => actionKey(a) === actionKey(action))) throw new Error('Illegal action');
    s.actions.push({ hand: s.handIndex, seat: who, action: structuredClone(action), revision });
    if (s.phase === 'response') {
      s.responses[who] = structuredClone(action); s.revision++;
      if ([0, 1, 2, 3].every(i => i === s.last .seat || s.responses[i        ])) resolveResponses(s, scorer);
      return;
    }
    const p = s.players[who] ;
    if (action.type === 'hu') { finish(s, who, null, evaluateWin(s, who, scorer), true); }
    else if (action.type === 'discard') {
      remove(p.hand, action.tile ); p.river.push(action.tile );
      log(s, 'discard', who, `打出 ${TILE_NAMES[action.tile ]}`, action.tile);
      s.last = { seat: who, tile: action.tile , robKong: false }; s.responses = {}; s.phase = 'response'; s.drawn = null;
    } else if (action.type === 'concealed-kong') {
      for (let i = 0; i < 4; i++) remove(p.hand, action.tile );
      p.melds.push({ kind: 'kong', tiles: Array(4).fill(action.tile ), from: who, concealed: true, promoted: false });
      log(s, 'concealed-kong', who, '暗杠'); draw(s, who, true, true);
    } else if (action.type === 'add-kong') {
      s.last = { seat: who, tile: action.tile , robKong: true }; s.responses = {}; s.phase = 'response'; s.drawn = null;
      log(s, 'kong-offer', who, `申请加杠 ${TILE_NAMES[action.tile ]}`, action.tile);
    }
    s.revision++;
  }
  /** The only data supplied to agents: no wall order, opponents' hands or response choices. */
  function observe(s       , who      , scorer        )              {
    return structuredClone({ protocol: 'haiyue.mcr/1'         , revision: s.revision, seat: who, handIndex: s.handIndex,
      roundWind: Math.floor(s.handIndex / 4), dealer: s.dealer, turn: s.turn, phase: s.phase, wallRemaining: remaining(s),
      hand: s.players[who] .hand, drawn: s.turn === who && s.phase === 'turn' ? s.drawn : null, replacement: s.replacement,
      players: s.players.map((p, i) => ({ name: p.name, handCount: p.hand.length, flowers: p.flowers, river: p.river, score: p.score, fan: p.fan, wins: p.wins,
        melds: p.melds.map(m => ({ ...m, tiles: m.concealed && i !== who ? m.tiles.map(() => null) : m.tiles })) })),
      last: s.last, legalActions: legalActions(s, who, scorer), events: s.events.filter(e => e.hand === s.handIndex), results: s.results });
  }

  // Keep only this seat's own tiles and public discards. No match object, event log or request ID.
  function seatView(o             ) {
    return { hand: o.hand, legal: o.legalActions, rivers: o.players.map(p => p.river), remaining: o.wallRemaining };
  }
  function chooseTile(view                             , style       , policy         )         {
    const { hand, legal, rivers, remaining } = view;
    if (!legal.length) throw Error('Not our turn');
    const win = legal.find(a => a.type === 'hu');
    if (win) return win;
    const count = Array        (34).fill(0);
    for (const t of hand) count[t] = count[t]  + 1;
    const pairs = count.filter(n => n > 1).length;
    const mode = policy?.([style === 'guard', remaining < 36, pairs >= 2, hand.some(t => t >= 27)])
      ?? (style === 'guard' ? 0 : 1);
    const claim = legal.find(a => a.type.includes('kong')) ?? legal.find(a => a.type === 'pung')
      ?? (mode === 1 ? legal.find(a => a.type === 'chow') : undefined);
    const pass = legal.find(a => a.type === 'pass');
    if (claim && (mode !== 0 || !pass)) return claim;
    if (pass) return pass;
    const keep = (t        )         => {
      const near = (d        ) => t < 27 && Math.floor((t + d) / 9) === Math.floor(t / 9) ? count[t + d]  : 0;
      const adjacent = near(-1) + near(1), gap = near(-2) + near(2);
      const seen = rivers.filter(r => r.includes(t)).length;
      const group = count[t]  - 1;
      if (mode === 0) return 5 * group + 2 * adjacent + gap - seen * (remaining < 36 ? 6 : 2);
      if (mode === 1) return 3 * group + 4 * adjacent + gap;
      if (mode === 2) return 9 * group + 2 * adjacent + gap - seen;
      return 6 * group + 3 * adjacent + 2 * gap - (t >= 27 && !group ? 3 : 0) - seen;
    };
    const options = legal.filter(a => a.type === 'discard');
    return options.sort((a,b) => keep(a.tile ) - keep(b.tile ) || a.tile  - b.tile )[0] ?? legal[0] ;
  }

  /** Short, scored opening positions against three fixed opponents. The referee alone sees the match. */
  function tileArena(scorer        ) {
    return (seed        , policy         )         => {
      const s = createMatch(1000003 * seed);
      let total = 0, discards = 0;
      for (let step = 0; step < 230 && discards < 10 && !s.phase.endsWith('over'); step++) {
        const who       = s.phase === 'turn' ? s.turn
          : [1, 2, 3].map(n => seat(s.last .seat + n)).find(i => !s.responses[i]) ;
        const legal = legalActions(s, who, scorer);
        const a = legal.length === 1 ? legal[0]  : who === 0
          ? chooseTile(seatView(observe(s, who, scorer)), seed % 2 ? 'press' : 'guard', policy)
          : legal.find(a => a.type === 'hu') ?? legal.find(a => a.type === 'pass')
            ?? legal.filter(a => a.type === 'discard').at(-1) ;
        applyAction(s, who, a, scorer);
        if (who === 0 && a.type === 'discard') {
          const { shanten, effective } = scorer.analyze(s.players[0] .hand);
          total += (10 - shanten) * 20 + effective.length;
          discards++;
        }
      }
      return Math.round(total / Math.max(1, discards) * 10) + (s.results.at(-1)?.winner === 0 ? 1200 : 0);
    };
  }

  const INKS = ['black', 'white']         ;
                                        
                                          
                                                        
                           
                                                       
                                    
                                         
   
                                                                                                
                                                                                                            
  const DIFFICULTIES = { easy: { size: 6, clues: 5, label: '入墨' }, medium: { size: 8, clues: 7, label: '行笔' }, hard: { size: 10, clues: 9, label: '化境' } }         ;
  const otherInk = (ink     )      => ink === 'black' ? 'white' : 'black';
  const inkName = (ink     )         => ink === 'black' ? '墨笔' : '白笔';
  function adjacent(a        , b        , size        )          {
    return Math.abs(a % size - b % size) + Math.abs(Math.floor(a / size) - Math.floor(b / size)) === 1;
  }
  function randomSource(seed        )               {
    let state = seed >>> 0;
    return () => { state += 0x6d2b79f5; let t = state; t = Math.imul(t ^ t >>> 15, t | 1); t ^= t + Math.imul(t ^ t >>> 7, t | 61); return ((t ^ t >>> 14) >>> 0) / 4294967296; };
  }

  /** A bounded Hamiltonian backbite construction is split into two independent, unequal routes.
   * Both paths have their own clues and endpoints; their union always covers the board. */
  function createPuzzle(difficulty            , seed        )         {
    const { size, clues: count } = DIFFICULTIES[difficulty], random = randomSource(seed), total = size * size;
    let path = Array.from({ length: total }, (_, i) => {
      const row = Math.floor(i / size), col = i % size;
      return row * size + (row % 2 ? size - col - 1 : col);
    });
    for (let iteration = 0; iteration < total * 14; iteration++) {
      if (random() < .5) path.reverse();
      const end = path[path.length - 1] , choices = [end - size, end + 1, end + size, end - 1]
        .filter(cell => cell >= 0 && cell < total && adjacent(end, cell, size));
      const at = path.indexOf(choices[Math.floor(random() * choices.length)] );
      if (at < path.length - 2) path = [...path.slice(0, at + 1), ...path.slice(at + 1).reverse()];
    }
    let cut = Math.round(total * (.34 + random() * .32));
    if (cut === total / 2) cut++;
    const solution                    = { black: path.slice(0, cut), white: path.slice(cut) };
    for (const ink of INKS) if (random() < .5) solution[ink].reverse();
    const cluesFor = (route                   )         => Array.from({ length: count }, (_, i) => {
      const last = route.length - 1;
      const position = i === 0 ? 0 : i === count - 1 ? last : Math.round((i + (random() - .5) * .48) * last / (count - 1));
      return { cell: route[position] , number: i + 1 };
    });
    return { size, seed: seed >>> 0, difficulty, clues: { black: cluesFor(solution.black), white: cluesFor(solution.white) }, solution };
  }
  function newGame(puzzle        )            {
    return { puzzle, paths: { black: [puzzle.clues.black[0] .cell], white: [puzzle.clues.white[0] .cell] }, won: false };
  }
  function nextNumber(state           , ink     )         {
    return state.puzzle.clues[ink].filter(clue => state.paths[ink].includes(clue.cell)).length + 1;
  }
  function lineComplete(state           , ink     )          {
    return state.paths[ink].at(-1) === state.puzzle.clues[ink].at(-1) .cell;
  }
  function coveredCells(state           )         { return state.paths.black.length + state.paths.white.length; }
  function trimPath(state           , ink     , length        )            {
    if (!Number.isInteger(length) || length < 1 || length >= state.paths[ink].length) return state;
    return { ...state, paths: { ...state.paths, [ink]: state.paths[ink].slice(0, length) }, won: false };
  }
  function move(state           , ink     , cell        )             {
    const { puzzle, paths } = state, { size } = puzzle, path = paths[ink], other = otherInk(ink);
    const blocked = (reason        )             => ({ state, kind: 'blocked', reason });
    if (state.won) return blocked('这一卷已完成，换卷再续。');
    if (!Number.isInteger(cell) || cell < 0 || cell >= size * size) return blocked('请在棋盘内行笔。');
    if (!adjacent(path.at(-1) , cell, size)) return blocked('只能向相邻的上下左右格行笔。');
    const previous = path.indexOf(cell);
    if (previous >= 0) return { state: trimPath(state, ink, previous + 1), kind: 'backtracked' };
    if (lineComplete(state, ink)) return blocked(`${inkName(ink)}已到终点，请续另一笔，或沿原路收笔。`);
    if (paths[other].includes(cell)) return blocked('墨白不可相交，请为另一笔留路。');
    if (puzzle.clues[other].some(clue => clue.cell === cell)) return blocked(`这是${inkName(other)}的数字，请连接同色数字。`);
    const clue = puzzle.clues[ink].find(item => item.cell === cell);
    if (clue && clue.number !== nextNumber(state, ink)) return blocked(`${inkName(ink)}请先经过数字 ${nextNumber(state, ink)}。`);
    if (clue?.number === puzzle.clues[ink].length && lineComplete(state, other) && coveredCells(state) + 1 !== size * size) return blocked('两笔都到终点前，须铺满每一格；可回退调整另一条线。');
    const updated            = { ...state, paths: { ...paths, [ink]: [...path, cell] }, won: false };
    updated.won = coveredCells(updated) === size * size && INKS.every(color => lineComplete(updated, color));
    return { state: updated, kind: 'moved' };
  }

  function boardView(s           ) {
    return { size: s.puzzle.size, clues: s.puzzle.clues, paths: s.paths };
  }
                                                   
                                                          
  /** Bounded joint search, with the player's existing path fixed. Operates only on visible information. */
  function planInk(board       , style       , policy         , limit = 45000) {
    const { size, clues, paths } = board, n = size * size;
    const routes = [[...paths.black], [...paths.white]];
    const order = [clues.black.map(c => c.cell), clues.white.map(c => c.cell)];
    const distance = (a        , b        ) => Math.abs(a % size - b % size) + Math.abs(Math.floor(a / size) - Math.floor(b / size));
    const edges = Array.from({length:n}, (_, c) => [c-size,c+1,c+size,c-1].filter(x => x >= 0 && x < n && distance(x,c) === 1));
    const used = new Uint8Array(n), marked = new Uint8Array(n);
    for (const path of routes) for (const c of path) used[c] = 1;
    for (const seq of order) for (const c of seq) marked[c] = 1;
    const index = order.map((seq,i) => seq.filter(c => routes[i] .includes(c)).length);
    const goals = order.map(seq => seq.at(-1) );
    const free = (c        ) => !used[c];
    const seen = new Int32Array(n);
    const queue = new Int32Array(n);
    // With two open tips, the remaining cells form at most two connected
    // regions. Each must contain an end clue, and all pending clues of a
    // given colour must stay in that end's region.
    const region = new Uint8Array(n);
    function connected(ends        )          {
      region.fill(0);
      let groups = 0;
      for (let c=0;c<n;c++) {
        if (!free(c) || region[c]) continue;
        if (++groups > ends) return false;
        let tail = 1;
        queue[0]=c; region[c]=groups;
        for (let j=0;j<tail;j++) for (const t of edges[queue[j] ] ) {
          if (free(t) && !region[t]) { region[t]=groups;queue[tail++]=t; }
        }
      }
      if (groups === 2 && region[goals[0] ] === region[goals[1] ]) return false;
      for (let i=0;i<2;i++) {
        const seq=order[i] ;
        for (let k=index[i] ;k<seq.length;k++) {
          if (region[seq[k] ] !== region[goals[i] ]) return false;
        }
      }
      return true;
    }
    let nodes = 0;
    function search(left        )          {
      if (++nodes > limit) return false;
      const tips = routes.map(p => p.at(-1) );
      const next = order.map((seq,i) => seq[index[i] ]);
      if (!left) return next.every(x => x === undefined);
      const open = (x        ) => free(x) || (x === tips[0] && next[0] !== undefined) || (x === tips[1] && next[1] !== undefined);
      // Every unfilled non-terminal must eventually have two neighbours.
      for (let c=0;c<n;c++) if (free(c)) {
        let degree = 0;
        for (const t of edges[c] ) if (open(t)) degree++;
        if (degree < (goals.includes(c) ? 1 : 2)) return false;
      }
      if (size >= 8 && !connected(Number(next[0] !== undefined)+Number(next[1] !== undefined))) return false;
      const options             = [];
      let minimum = 0;
      for (let i=0;i<2;i++) {
        const goal = next[i], tip = tips[i] ;
        if (goal === undefined) { options.push([]); continue; }
        const viable = (c        ) => free(c) && (!marked[c] || c === goal);
        const exits = edges[tip] .filter(viable);
        if (!exits.length) return false;
        options.push(exits);
        let tail=1;
        queue[0] = tip;
        const mark = 2*nodes+i;
        seen[tip] = mark;
        for (let j=0;j<tail && seen[goal] !== mark;j++) {
          for (const t of edges[queue[j] ] ) if (seen[t] !== mark && viable(t)) {seen[t]=mark;queue[tail++]=t;}
        }
        if (seen[goal] !== mark) return false;
        let prev = tip;
        for (let j=index[i] ;j<order[i] .length;j++) {
          const c = order[i] [j] ;
          // A future segment cannot cross an occupied cell or another clue.
          if (size >= 8 && j > index[i] ) {
            const mark = -1 - (nodes*32 + 12*i+j);
            tail=1;queue[0]=prev;seen[prev]=mark;
            for (let q=0;q<tail && seen[c]!==mark;q++) {
              for (const t of edges[queue[q] ] ) {
                if (t === c) { seen[t]=mark; break; }
                if (seen[t]!==mark && free(t) && !marked[t]) {seen[t]=mark;queue[tail++]=t;}
              }
            }
            if (seen[c]!==mark) return false;
          }
          minimum += distance(prev,c); prev=c;
        }
      }
      if (minimum > left || !options.some(o => o.length)) return false;
      const mode = policy?.([style === 'guard', left < n/2, minimum + 4 >= left, options[1] .length > 1])
        ?? (style === 'guard' ? 0 : 1);
      const [a,b] = [options[0] .length,options[1] .length];
      const i = !a ? 1 : !b ? 0 : a === b ? (mode === 2 ? 0 : 1) : a  < b  ? 0 : 1;
      const cost = (c        ) => {
        const d = distance(c,next[i] );
        const degree = edges[c] .filter(free).length;
        return mode === 0 ? d : mode === 1 ? -d : mode === 2 ? degree*5+d : degree*5-d;
      };
      const path = routes[i] ;
      for (const cell of options[i] .sort((x,y) => cost(x)-cost(y))) {
        if (nodes >= limit) break;
        const reached = Number(cell === next[i]);
        path.push(cell); used[cell]=1; index[i]=index[i] +reached;
        if (search(left-1)) return true;
        index[i]=index[i] -reached; used[cell]=0; path.pop();
      }
      return false;
    }
    const solved = search(n-paths.black.length-paths.white.length);
    return { nodes, plan: solved ? {black: routes[0] , white: routes[1] } : null };
  }

  function inkArena(seed        , policy         )         {
    // Each ten-seed suite covers easy and medium twice per style, hard once per style.
    const difficulty = seed % 10 < 4 ? 'easy' : seed % 10 < 8 ? 'medium' : 'hard';
    let s = newGame(createPuzzle(difficulty,seed * 991));
    const {plan,nodes} = planInk(boardView(s),seed % 2 ? 'press' : 'guard',policy,3000);
    if (!plan) return 0;
    for (const ink of ['white','black']         ) for (const c of plan[ink].slice(1)) {
      const result = move(s,ink,c);
      if (result.kind !== 'moved') throw Error('Invalid joint move');
      s = result.state;
    }
    if (!s.won) throw Error('Incomplete board');
    // An extra completed puzzle outweighs the entire suite's search cost.
    return 40000 - nodes;
  }

  // Worker only. Each candidate is compiled once by the host, then all
  // simulations use the same instance. No dynamic JavaScript or WASM imports.
  function enablePlugins() {
    const modules = new Map();
    self.petCompile = code => {
      if (!modules.has(code)) {
        const req = new XMLHttpRequest();
        req.open('GET', 'https://arcade.localhost/solver/' + encodeURIComponent(code) + '.wasm', false);
        req.responseType = 'arraybuffer';
        req.send();
        if (req.status !== 200) throw Error('Missing plugin ' + code);
        const module = new WebAssembly.Module(req.response);
        if (WebAssembly.Module.imports(module).length) throw Error('Unexpected WASM import');
        modules.set(code, new WebAssembly.Instance(module).exports);
      }
      return modules.get(code);
    };
  }

  self.onmessage = async event => {
    try {
      if (event.data.native) enablePlugins();
      const arenas = new Map([['spider-v1', spiderArena], ['ink-v1', inkArena], ['fps-v1', supportArena],
        ['pool-v1', poolArena(3.3)], ['pool3-v1', poolArena(3.8)]]);
      if (event.data.game === 'mcr-v1') arenas.set('mcr-v1', tileArena(await createScorer(event.data.wasm)));
      const path=event.data.confirmCohort?verifiedTrial:pathTrial;
      if (event.data.game==='path-v1' && event.data.rust) {
        const t=verifiedTrial(event.data);
        const {game,previous,round,code}=t;
        self.postMessage({game,previous,round,code,train:[[t.initial],[t.score]],
          test:[[t.before],[t.after],[t.replay]],safe:confirmed(t)});
      } else self.postMessage(event.data.game==='path-v1'?path(event.data):evolve(event.data, arenas));
    } catch (error) {
      self.postMessage({ error: String(error) });
    } finally { self.close(); }
  };

})();
