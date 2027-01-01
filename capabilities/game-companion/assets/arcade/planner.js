(function () {
  'use strict';

  /** Both contributors are explicit so presentation never guesses a merge from a new spawn. */
                              
                                                   
                  
                  
                  
   

                            
                
                
   

  function requiredItemAt$2   (items              , index        , label        )    {
    const value = items[index];
    if (value === undefined) throw new RangeError(`${label} index ${index} is out of bounds.`);
    return value;
  }

  function requiredNumberAt$1(items                   , index        , label        )         {
    const value = items[index];
    if (value === undefined) throw new RangeError(`${label} index ${index} is out of bounds.`);
    return value;
  }

  function createEmptyBoard(rows        , cols        )             {
    return Array.from({ length: rows }, () => Array(cols).fill(0));
  }

  function boardValue(board                     , row        , col        )         {
    return requiredNumberAt$1(requiredItemAt$2(board, row, '2048 board rows'), col, '2048 board cells');
  }

  function setBoardValue(board            , row        , col        , value        )       {
    requiredItemAt$2(board, row, '2048 board rows')[col] = value;
  }

  function boardsEqual(a                     , b                     )          {
    return a.length === b.length && a.every((row, rowIndex) => {
      const other = requiredItemAt$2(b, rowIndex, '2048 comparison board rows');
      return row.length === other.length && row.every((value, colIndex) => value === boardValue(b, rowIndex, colIndex));
    });
  }

  function calculateMove(board                     , direction               )             {
    const rows = board.length;
    const cols = rows > 0 ? requiredItemAt$2(board, 0, '2048 board rows').length : 0;
    const next = createEmptyBoard(rows, cols);
    const movements                 = [];
    const merges              = [];
    let gained = 0;

    for (const line of createMoveLines(rows, cols, direction)) {
      const values = line
        .map(coordinate => ({ ...coordinate, value: boardValue(board, coordinate.row, coordinate.col) }))
        .filter(item => item.value > 0);

      let targetIndex = 0;
      for (let index = 0; index < values.length; index++) {
        const current = requiredItemAt$2(values, index, '2048 line values');
        const nextValue = values[index + 1];
        const target = requiredItemAt$2(line, targetIndex, '2048 target line');

        if (nextValue && current.value === nextValue.value) {
          const merged = current.value * 2;
          setBoardValue(next, target.row, target.col, merged);
          gained += merged;
          merges.push({
            sources: [
              { fromRow: current.row, fromCol: current.col, toRow: target.row, toCol: target.col },
              { fromRow: nextValue.row, fromCol: nextValue.col, toRow: target.row, toCol: target.col },
            ],
            toRow: target.row, toCol: target.col, value: merged,
          });
          movements.push({
            fromRow: nextValue.row,
            fromCol: nextValue.col,
            toRow: target.row,
            toCol: target.col,
          });
          index++;
        } else {
          setBoardValue(next, target.row, target.col, current.value);
          movements.push({
            fromRow: current.row,
            fromCol: current.col,
            toRow: target.row,
            toCol: target.col,
          });
        }
        targetIndex++;
      }
    }

    return { board: next, gained, movements, merges };
  }

  function createMoveLines(rows        , cols        , direction               )                     {
    const lines                     = [];
    if (direction === 'left' || direction === 'right') {
      for (let row = 0; row < rows; row++) {
        const line                   = [];
        for (let col = 0; col < cols; col++) {
          line.push({ row, col: direction === 'left' ? col : cols - 1 - col });
        }
        lines.push(line);
      }
      return lines;
    }

    for (let col = 0; col < cols; col++) {
      const line                   = [];
      for (let row = 0; row < rows; row++) {
        line.push({ row: direction === 'up' ? row : rows - 1 - row, col });
      }
      lines.push(line);
    }
    return lines;
  }

  var rules$4 = {"id":"merge-v1","name":"2048","version":1,"random":true,"description":"6×6 方格。每步全盘向一侧滑动，相邻同值方块合并且本步不能再合并，合并值计分。无变化的操作非法。有效步后在均匀随机空格生成 2 (90%) 或 4 (10%)。合成 2048 获胜，无步可走失败。优先提高总分与最大方块。","actions":["left","up","right","down"],"observe":"grid 是行优先二维数字矩阵，0 表示空格。preview 返回移动后、随机生成前的棋盘和本步 gain。不会提供随机种子。","example":{"grid":[[0,2,4,0,0,0],[0,0,0,0,0,0],[2,0,0,0,0,0],[2,2,4,0,0,0],[8,16,0,0,0,0],[64,32,16,8,4,2]]}};

  function spawn$1(state, random) {
    const grid = state.grid.map((row) => row.slice());
    const empty = [];
    for (const [r, row] of grid.entries()) for (const [c, v] of row.entries()) if (!v) empty.push([r, c]);
    const [r, c] = empty[Math.floor(random() * empty.length)];
    grid[r][c] = random() < 0.9 ? 2 : 4;
    return { grid };
  }
  const port$4 = {
    rules: rules$4,
    spawn: spawn$1,
    start(random) {
      return spawn$1(spawn$1({ grid: createEmptyBoard(6, 6) }, random), random);
    },
    preview(state, action) {
      if (!rules$4.actions.includes(action)) return;
      const move = calculateMove(state.grid, action);
      if (boardsEqual(state.grid, move.board)) return;
      return { state: { grid: move.board }, gain: move.gained };
    },
    won: (state) => state.grid.some((row) => row.some((value) => value >= 2048)),
  };

  const pointKey = (point           )         => `${point.x},${point.y}`;

  /** A move is atomic, including the box's destination. No rendering or audio is involved. */
  function resolveMove(player           , boxes                      , walkable                     , direction           )             {
    if (!Number.isInteger(direction.x) || !Number.isInteger(direction.y) || Math.abs(direction.x) + Math.abs(direction.y) !== 1) return { kind: 'blocked' };
    const next = { x: player.x + direction.x, y: player.y + direction.y };
    if (!walkable.has(pointKey(next))) return { kind: 'blocked' };
    const index = boxes.findIndex(box => pointKey(box) === pointKey(next));
    if (index < 0) return { kind: 'walk', player: next, boxIndex: -1, box: null };
    const destination = { x: next.x + direction.x, y: next.y + direction.y };
    if (!walkable.has(pointKey(destination)) || boxes.some(box => pointKey(box) === pointKey(destination))) return { kind: 'blocked' };
    return { kind: 'push', player: next, boxIndex: index, box: destination };
  }

  /** XSB maps preserve the author's spaces and ragged rows; '_' exists only in prepared runtime maps. */
  function prepareLevelMap(raw                   )           {
    const width = Math.max(0, ...raw.map(row => row.length)), height = raw.length;
    if (width < 3 || height < 3 || raw.some(row => !/^[# .$@*+]+$/.test(row))) throw new Error('Invalid Sokoban map symbols or dimensions');
    const cells = raw.map(row => [...row.padEnd(width, ' ')]);
    const outside                     = [];
    const visit = (x        , y        ) => {
      if (x < 0 || y < 0 || x >= width || y >= height || cells[y] [x] !== ' ') return;
      cells[y] [x] = '_'; outside.push([x, y]);
    };
    for (let x = 0; x < width; x++) { visit(x, 0); visit(x, height - 1); }
    for (let y = 0; y < height; y++) { visit(0, y); visit(width - 1, y); }
    for (let i = 0; i < outside.length; i++) {
      const [x, y] = outside[i] ;
      visit(x - 1, y); visit(x + 1, y); visit(x, y - 1); visit(x, y + 1);
    }
    let players = 0, boxes = 0, targets = 0;
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const cell = cells[y] [x] ;
      if ('@+'.includes(cell)) players++;
      if ('$*'.includes(cell)) boxes++;
      if ('.*+'.includes(cell)) targets++;
      if (cell === '#' || cell === '_') continue;
      for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
        const neighbor = cells[y + dy ]?.[x + dx ];
        if (neighbor === undefined || neighbor === '_') throw new Error('Sokoban playable floor has an open boundary');
      }
    }
    if (players !== 1 || boxes === 0 || boxes !== targets) throw new Error('Invalid Sokoban player, crate or target count');
    return cells.map(row => row.join(''));
  }

  var rules$3 = {"id":"crate-v1","name":"暖仓推箱子","version":1,"random":false,"description":"逐格行走。碰到箱子只能将单箱向同方向推到空地，不能拉、不能越墙。所有箱子都占据目标格后通关，越少步越好。","actions":["left","up","right","down"],"observe":"grid 是行优先二维数字矩阵，-1 墙、0 地面、1 箱子。actor 是角色的一维格号，goals 是目标格号列表。格号从 0 开始，格号 = 行 × 宽 + 列。preview 返回合法后继状态。","example":{"grid":[[-1,-1,-1,-1,-1],[-1,0,1,0,-1],[-1,-1,-1,-1,-1]],"actor":6,"goals":[8]}};

  const vectors = [
    { x: -1, y: 0 },
    { x: 0, y: -1 },
    { x: 1, y: 0 },
    { x: 0, y: 1 },
  ];

  const port$3 = {
    rules: rules$3,
    start(map) {
      const rows = prepareLevelMap(map),
        goals = [];
      let actor;
      const grid = rows.map((row, y) =>
        Array.from(row, (c, x) => {
          const at = y * row.length + x;
          if ('+@'.includes(c)) actor = at;
          if ('+.*'.includes(c)) goals.push(at);
          return '#_'.includes(c) ? -1 : '$*'.includes(c) ? 1 : 0;
        }),
      );
      return { grid, actor, goals };
    },
    // A compiled floor is shared by every preview of this board.
    bind(state) {
      const width = state.grid[0].length;
      const point = (i) => ({ x: i % width, y: Math.floor(i / width) });
      const cells = new Set(state.grid.flat().flatMap((v, i) => (v === -1 ? [] : [pointKey(point(i))])));
      const index = (p) => p.y * width + p.x;
      const cache = new WeakMap();
      function positions(items) {
        if (!cache.has(items)) cache.set(items, items.map(point));
        return cache.get(items);
      }
      return {
        unpack: (s) => ({
          actor: s.actor,
          items: s.grid.flat().flatMap((v, i) => (v === 1 ? [i] : [])),
          goals: s.goals,
        }),
        preview(s, action) {
          const dir = vectors[rules$3.actions.indexOf(action)];
          if (!dir) return;
          const result = resolveMove(point(s.actor), positions(s.items), cells, dir);
          if (result.kind === 'blocked') return;
          let items = s.items;
          if (result.box) {
            items = items.slice();
            items[result.boxIndex] = index(result.box);
            items.sort((a, b) => a - b);
          }
          return { actor: index(result.player), items, goals: s.goals };
        },
        won: (s) => s.items.every((i) => s.goals.includes(i)),
      };
    },
  };

  // A total, loop-free scoring language. No strings, callbacks, eval or model access to the worker.
  function compile(code) {
    const full=code;
    if(typeof code!=='string'||!/^([^Z]+)(Z[1-6][2-9][0-3])?$/.test(code)) throw Error('Invalid search program');
    const [base,schedule='000']=code.split('Z');
    code=base;
    if (typeof code !== 'string' || !/^(P1[GL][a-h0-9ASMXN]{1,48}|P2[GLB][a-h0-9ASMXNQRT]{1,48})$/.test(code))
      throw Error('Bad planner version or alphabet');
    const stack = [];
    for (const op of code.slice(3)) {
      if (op >= 'a' && op <= 'h') {
        const i = op.charCodeAt(0) - 97;
        stack.push((features) => features[i]);
      } else if (op >= '0' && op <= '9') stack.push(() => Number(op));
      else if (op === 'Q') {
        if (!stack.length) throw Error('Missing operand');
        const a = stack.pop();
        stack.push((f) => Math.min(1e6, a(f) ** 2));
      } else {
        if (stack.length < 2) throw Error('Missing operand');
        const b = stack.pop(),
          a = stack.pop();
        const fn = {
          A: (x, y) => x + y,
          S: (x, y) => x - y,
          M: (x, y) => x * y,
          X: Math.max,
          N: Math.min,
          R: (x, y) => x / (1 + Math.abs(y)),
          T: (x, y) => Number(x > y),
        }[op];
        stack.push((f) => Math.max(-1e6, Math.min(1e6, fn(a(f), b(f)))));
      }
    }
    if (stack.length !== 1 || !/[a-h]/.test(code)) throw Error('Expected one feature expression');
    const module=globalThis.petCompile?.(full);
    const mode=module?String.fromCharCode(module.mode()):code[2];
    const [width,weight,branch]=Array.from(schedule,Number);
    const expand=module?.expand??((i,n,cap)=>{
      if(branch===1&&n<=3)return 1;
      if(branch===2&&i===0)return 1;
      if(branch===3&&n>8)return +(i<2);
      return +(i<(width||cap));
    });
    const combine=module?.combine??((a,b,factor)=>a+b*(weight?weight/10:factor));
    const score=module?f=>module.score(f[0],f[1],f[2],f[3],f[4],f[5],f[6],f[7]):stack[0];
    return {code:full, look:mode==='L', mode, score, expand, combine, scheduled:full!==base};
  }
  function randomFor(seed) {
    let x = seed >>> 0;
    return () => {
      x = (Math.imul(x, 1664525) + 1013904223) >>> 0;
      return x / 4294967296;
    };
  }

  // Numeric grid statistics are computed by Pet from public cells.
  function gridFeatures(grid, gain) {
    let free = 0,
      pairs = 0,
      rough = 0,
      peak = 0,
      corner = 0,
      ordered = 0,
      snake = 0;
    const h = grid.length,
      w = grid[0].length;
    for (let i = 0; i < h; i++)
      for (let j = 0; j < w; j++) {
        const n = grid[i][j],
          v = n ? Math.log2(n) : 0;
        if (!n) free++;
        peak = Math.max(peak, v);
        if ((!i || i === h - 1) && (!j || j === w - 1)) corner = Math.max(corner, v);
        snake += v * (h * w - i * w - (i % 2 ? w - 1 - j : j));
        for (const other of [i ? grid[i - 1][j] : undefined, j ? grid[i][j - 1] : undefined]) {
          if (other === undefined) continue;
          const u = other ? Math.log2(other) : 0;
          if (n && other) {
            pairs += Number(n === other);
            rough -= Math.abs(v - u);
          }
          ordered -= Math.max(0, v - u);
        }
      }
    return [Math.log2(1 + gain), free, pairs, rough, peak, corner, ordered, snake / 32];
  }

  function bestAction(api, state, program, style = 'guard') {
    let best = -Infinity,
      choice;
    for (const action of api.rules.actions) {
      const edge = api.preview(state, action);
      if (!edge) continue;
      if (api.won(edge.state)) return action;
      let score = program.score(gridFeatures(edge.state.grid, edge.gain));
      if (style === 'press') score += Math.log2(1 + edge.gain);
      if (program.look) {
        // Sample a hypothetical next board. Never use the environment RNG.
        const next = api.spawn(edge.state, randomFor(7937));
        let future = -1e6;
        let index=0;
        for (const other of api.rules.actions) {
          const e = api.preview(next, other);
          if (e && program.expand(index++,api.rules.actions.length,4)) future = Math.max(future, program.score(gridFeatures(e.state.grid, e.gain)));
        }
        score=program.combine(score,future,0.65);
      }
      if (score > best) {
        best = score;
        choice = action;
      }
    }
    return choice;
  }

  function queue() {
    const a = [];
    return {
      push(node) {
        let i = a.length;
        while (i > 0) {
          const p = (i - 1) >> 1;
          if (a[p].priority >= node.priority) break;
          a[i] = a[p];
          i = p;
        }
        a[i] = node;
      },
      pop() {
        const first = a[0],
          last = a.pop();
        if (a.length) {
          let i = 0;
          while (i * 2 + 1 < a.length) {
            let j = i * 2 + 1;
            if (j + 1 < a.length && a[j + 1].priority > a[j].priority) j++;
            if (a[j].priority <= last.priority) break;
            a[i] = a[j];
            i = j;
          }
          a[i] = last;
        }
        return first;
      },
    };
  }

  // Deterministic placement puzzles. The interpreter has no knowledge of
  // level names, solutions, or which directions are legal in a particular game.
  function route(api, view, program, budget = 30000, style = 'guard') {
    const model = api.bind(view),
      start = model.unpack(view);
    const w = view.grid[0].length,
      floor = view.grid.flat();
    const distance = (a, b) => Math.abs((a % w) - (b % w)) + Math.abs(Math.floor(a / w) - Math.floor(b / w));
    // Ordinary walks reuse the same piece array. Score it once, not once
    // per reachable player cell (some boards have over 100 pieces).
    const goals = new Set(start.goals);
    const placement = new WeakMap();
    function summary(s) {
      if (placement.has(s.items)) return placement.get(s.items);
      let filled = 0,
        forward = 0,
        reverse = 0,
        walls = 0,
        blocked = false;
      for (const i of s.items) {
        if (goals.has(i)) {
          filled++;
          continue;
        }
        const vertical = floor[i - w] === -1 || floor[i + w] === -1;
        const horizontal = floor[i - 1] === -1 || floor[i + 1] === -1;
        if (vertical && horizontal) {
          blocked = true;
          break;
        }
        walls += Number(vertical) + Number(horizontal);
        let min = Infinity;
        for (const j of s.goals) min = Math.min(min, distance(i, j));
        forward += min;
      }
      if (!blocked && program.code.includes('d')) {
        for (const j of s.goals) {
          let min = Infinity;
          for (const i of s.items) min = Math.min(min, distance(i, j));
          reverse += min;
        }
      }
      const result = { filled, forward, reverse, walls, blocked, key: s.items.join(',') };
      placement.set(s.items, result);
      return result;
    }
    const key = (s) => s.actor + ':' + summary(s).key;
    const visited = new Set([key(start)]),
      q = queue();
    const root = { s: start, depth: 0, priority: 0 };
    q.push(root);
    let best = 0,
      expanded = 0;
    for (let node; (node = q.pop()) && expanded < budget;) {
      expanded++;
      if (model.won(node.s)) {
        const moves = [];
        for (let n = node; n.parent; n = n.parent) moves.push(n.action);
        return { moves: moves.reverse(), expanded, progress: node.s.items.length };
      }
      for (const action of api.rules.actions) {
        const s = model.preview(node.s, action);
        if (!s) continue;
        const id = key(s);
        if (visited.has(id)) continue;
        visited.add(id);
        const { filled, forward, reverse, walls, blocked } = summary(s);
        if (blocked) continue;
        let nearest = Infinity;
        if (program.code.includes('f')) {
          for (const i of s.items) if (!goals.has(i)) nearest = Math.min(nearest, distance(s.actor, i));
        }
        best = Math.max(best, filled);
        const depth = node.depth + 1;
        const features = [
          0,
          filled,
          -forward,
          -reverse,
          -walls,
          -(Number.isFinite(nearest) ? nearest : 0),
          -depth,
          Number(s.items !== node.s.items),
        ];
        const priority =
          program.combine(program.score(features) * (style === 'press' ? 2 : 1), -depth, program.look ? 0.08 : 1);
        q.push({ s, action, depth, parent: node, priority });
      }
    }
    return { moves: [], expanded, progress: best };
  }

  function candidates(round, previous, proposals = []) {
    const rand = randomFor(9871 * round);
    const pick = (s) => s[Math.floor(rand() * s.length)];
    const leaf = () => pick('abcdefgh');
    const tree = (depth) => {
      if (!depth || rand() < 0.2) return leaf();
      if (rand() < 0.36) return tree(depth - 1) + pick('23456789') + 'M';
      return tree(depth - 1) + tree(depth - 1) + pick('AAASMXN');
    };
    const pool = new Set();
    for (const code of proposals) {
      compile(code);
      if (code !== previous) pool.add(code);
    }
    if (proposals.length) {
      if (pool.size < 2 || pool.size > 8) throw Error('need 2–8 new AI programs');
      return [...pool];
    }
    for (let i = 0; i < 128 && pool.size < 12; i++) {
      const expr =
        previous && i % 3 === 0 && previous.length < 40 ? previous.split('Z')[0].slice(3) + tree(1) + pick('ASX') : tree(3);
      let code = 'P1' + pick('GGGL') + expr;
      if(globalThis.petCompile&&pool.size>=10)code='P1L'+expr+'Z'+(i%6+1)+(2+(i+round)%8)+(i%4);
      if (code !== previous) pool.add(code);
    }
    if (pool.size !== 12) throw Error('invalid pool');
    return [...pool];
  }

  function episode$1(api, program, seed, levels, limit = 160) {
    if (!api.rules.random) {
      const view = api.start(levels[seed].map);
      const result = route(api, view, program, limit);
      const steps = result.moves.length;
      return {
        steps,
        won: !!steps,
        score: steps
          ? 10000 - Math.min(steps, 500) * 4 - Math.floor(result.expanded / 10)
          : result.progress * 100,
      };
    }
    const random = randomFor(seed);
    let state = api.start(random),
      points = 0,
      steps = 0;
    while (steps < limit && !api.won(state)) {
      const action = bestAction(api, state, program);
      if (!action) break;
      const { state: next, gain } = api.preview(state, action);
      state = api.spawn(next, random);
      points += gain;
      steps++;
    }
    const peak = Math.max(...state.grid.flat());
    return { steps, points, peak, won: api.won(state), score: points + peak * 3 };
  }

  function accepted(t) {
    return t.score >= t.initial && t.after > t.before && t.after === t.replay &&
      (t.game !== 'crate-v1' || (t.coverage && (t.coverage[0] & ~t.coverage[1]) === 0));
  }

  // Blind comparison. Holdout data is touched only after selection freezes.
  function trial(api, { game, round, previous = '', proposals = [],transfer }, levels) {
    if (game !== api.rules.id || !Number.isSafeInteger(round) || round < 1) throw Error('wrong contract');
    const pool = candidates(round, previous, proposals);
    if(transfer&&!proposals.length&&!pool.includes(transfer)&&transfer!==previous)pool[pool.length-1]=transfer;
    const run = (code, holdout) => {
      const p = compile(code || 'P1Ga');
      let sum = 0;
      for (let i = 0; i < 10; i++) {
        const seed = api.rules.random ? round * 1009 + i + (holdout ? 10 : 0) : i * 2 + Number(holdout);
        sum += episode$1(api, p, seed, levels, api.rules.random ? 136 : 1000).score;
      }
      return sum;
    };
    // In an AI design session compare to the same temporary strategy that a
    // fresh game would actually use, not just an empty profile's naive bot.
    let baseline = previous;
    if (!baseline && (proposals.length || round > 1)) {
      const preview = trial(api, { game, round: 1 }, levels);
      if (accepted(preview))
        baseline = preview.code;
    }
    const initial = run(baseline, false);
    let score = -1,
      code;
    for (const candidate of pool) {
      const value = run(candidate, false);
      if (value > score) {
        score = value;
        code = candidate;
      }
    }
    const before = run(baseline, true),
      after = run(code, true),
      replay = run(code, true);
    // Short runs can overvalue aggressive searches that lose solvable levels.
    // Retest the same twenty maps at the live node limit, one bit per level.
    const coverage = api.rules.random ? undefined : [baseline || 'P1Ga', code].map((text) => {
      const p = compile(text);
      let mask = 0;
      for (let i = 0; i < 20; i++) {
        if (episode$1(api, p, i, levels, 30000).won) mask |= 1 << i;
      }
      return mask;
    });
    return { game, round, previous, code, candidates: pool.length, initial, score, before, after, replay, coverage };
  }

  const SUDOKU_SIZE = 9;
  const SUDOKU_BOX_SIZE = 3;

  const DIFFICULTY_HOLES                                   = {
    easy: 36,
    normal: 46,
    hard: 56,
  };

  function requiredItemAt$1   (items              , index        , label        )    {
    const value = items[index];
    if (value === undefined) throw new RangeError(`${label} index ${index} is out of bounds.`);
    return value;
  }

  function requiredNumberAt(items                   , index        , label        )         {
    const value = items[index];
    if (value === undefined) throw new RangeError(`${label} index ${index} is out of bounds.`);
    return value;
  }

  function emptySudokuBoard()              {
    return Array.from({ length: SUDOKU_SIZE }, () => Array(SUDOKU_SIZE).fill(0));
  }

  function cloneSudokuBoard(board             )              {
    return board.map(row => row.slice());
  }

  function sudokuBoardValue(board             , row        , col        )         {
    return requiredNumberAt(requiredItemAt$1(board, row, 'Sudoku board rows'), col, 'Sudoku board cells');
  }

  function setSudokuBoardValue(
    board             ,
    row        ,
    col        ,
    value        ,
  )       {
    requiredItemAt$1(board, row, 'Sudoku board rows')[col] = value;
  }

  function isSudokuValueAllowed(
    board             ,
    row        ,
    col        ,
    value        ,
  )          {
    for (let index = 0; index < SUDOKU_SIZE; index++) {
      if (sudokuBoardValue(board, row, index) === value || sudokuBoardValue(board, index, col) === value) {
        return false;
      }
    }
    const boxRow = Math.floor(row / SUDOKU_BOX_SIZE) * SUDOKU_BOX_SIZE;
    const boxCol = Math.floor(col / SUDOKU_BOX_SIZE) * SUDOKU_BOX_SIZE;
    for (let currentRow = boxRow; currentRow < boxRow + SUDOKU_BOX_SIZE; currentRow++) {
      for (let currentCol = boxCol; currentCol < boxCol + SUDOKU_BOX_SIZE; currentCol++) {
        if (sudokuBoardValue(board, currentRow, currentCol) === value) return false;
      }
    }
    return true;
  }

  function generateSudokuPuzzle(
    difficulty                  ,
    random               = Math.random,
  )                                                 {
    const solution = emptySudokuBoard();
    fillBoard(solution, random);
    const puzzle = cloneSudokuBoard(solution);
    const cells = shuffle$1(Array.from({ length: SUDOKU_SIZE * SUDOKU_SIZE }, (_, index) => index), random);
    let removed = 0;

    for (const index of cells) {
      if (removed >= DIFFICULTY_HOLES[difficulty]) break;
      const row = Math.floor(index / SUDOKU_SIZE);
      const col = index % SUDOKU_SIZE;
      const backup = sudokuBoardValue(puzzle, row, col);
      setSudokuBoardValue(puzzle, row, col, 0);
      if (countSolutions(puzzle) === 1) removed++;
      else setSudokuBoardValue(puzzle, row, col, backup);
    }

    return { puzzle, solution };
  }

  function shuffle$1   (items              , random              )      {
    const output = items.slice();
    for (let index = output.length - 1; index > 0; index--) {
      const target = Math.floor(random() * (index + 1));
      const current = requiredItemAt$1(output, index, 'Sudoku shuffle items');
      output[index] = requiredItemAt$1(output, target, 'Sudoku shuffle items');
      output[target] = current;
    }
    return output;
  }

  function fillBoard(board             , random              )          {
    let bestRow = -1;
    let bestCol = -1;
    let bestCandidates           = [];

    for (let row = 0; row < SUDOKU_SIZE; row++) {
      for (let col = 0; col < SUDOKU_SIZE; col++) {
        if (sudokuBoardValue(board, row, col) !== 0) continue;
        const candidates = shuffle$1([1, 2, 3, 4, 5, 6, 7, 8, 9], random)
          .filter(value => isSudokuValueAllowed(board, row, col, value));
        if (bestRow === -1 || candidates.length < bestCandidates.length) {
          bestRow = row;
          bestCol = col;
          bestCandidates = candidates;
        }
      }
    }

    if (bestRow === -1) return true;
    for (const value of bestCandidates) {
      setSudokuBoardValue(board, bestRow, bestCol, value);
      if (fillBoard(board, random)) return true;
      setSudokuBoardValue(board, bestRow, bestCol, 0);
    }
    return false;
  }

  function countSolutions(board             , limit = 2)         {
    let count = 0;
    const work = cloneSudokuBoard(board);

    const solve = ()          => {
      let bestRow = -1;
      let bestCol = -1;
      let bestCandidates           = [];
      for (let row = 0; row < SUDOKU_SIZE; row++) {
        for (let col = 0; col < SUDOKU_SIZE; col++) {
          if (sudokuBoardValue(work, row, col) !== 0) continue;
          const candidates = [1, 2, 3, 4, 5, 6, 7, 8, 9]
            .filter(value => isSudokuValueAllowed(work, row, col, value));
          if (candidates.length === 0) return false;
          if (bestRow === -1 || candidates.length < bestCandidates.length) {
            bestRow = row;
            bestCol = col;
            bestCandidates = candidates;
          }
        }
      }

      if (bestRow === -1) {
        count++;
        return count >= limit;
      }
      for (const value of bestCandidates) {
        setSudokuBoardValue(work, bestRow, bestCol, value);
        if (solve()) return true;
        setSudokuBoardValue(work, bestRow, bestCol, 0);
      }
      return false;
    };

    solve();
    return count;
  }

  var rules$2 = {"name":"数独","id":"sudoku-v1","version":1,"description":"9×9 整数矩阵 grid，0 是空格。每行每列每个 3×3 宫各含 1 到 9。动作是空格行、列(从0起)、合法数字。没有答案。最大化成功并减少尝试。","search":["单路贪心","深度优先回溯","强制填数传播与回溯"],"features":["候选数负值","空白同伴数","同值受影响同伴数","隐性唯一标记","同值冲突风险数","宫内余格数","候选数字","同值可迫使单选数"],"failures":["错误分支","搜索耗尽","同伴冲突","重复扫描"],"example":{"cell":[3,5],"candidates":[1,6]}};

  const port$2 = {
    rules: rules$2,
    start(random, difficulty = 'hard') {
      return { grid: generateSudokuPuzzle(difficulty, random).puzzle };
    },
    allows(grid, r, c, n) {
      return sudokuBoardValue(grid, r, c) === 0 && isSudokuValueAllowed(grid, r, c, n);
    },
  };

  const MATCH3_ROWS = 8;
  const MATCH3_COLUMNS = 8;
  const MATCH3_KIND_COUNT = 6;

                                              
                                                     

                                 
                         
                            
   

  const INITIAL_BOARD_ATTEMPTS = 128;

  /** Creates a match-free board with at least one legal adjacent swap. */
  function createPlayableGemGrid(random               = Math.random)          {
    for (let attempt = 0; attempt < INITIAL_BOARD_ATTEMPTS; attempt++) {
      const grid = emptyGemGrid();
      for (let row = 0; row < MATCH3_ROWS; row++) {
        for (let column = 0; column < MATCH3_COLUMNS; column++) {
          setGem(grid, row, column, chooseInitialKind(grid, row, column, random));
        }
      }
      if (hasLegalGemSwap(grid)) return grid;
    }
    throw new Error('Unable to generate a playable match-3 board.');
  }

  function findGemMatches(grid         )              {
    const matches = new Set        ();

    for (let row = 0; row < MATCH3_ROWS; row++) {
      let column = 0;
      while (column < MATCH3_COLUMNS) {
        const kind = getGem(grid, row, column);
        if (kind === null) {
          column++;
          continue;
        }
        let end = column + 1;
        while (end < MATCH3_COLUMNS && getGem(grid, row, end) === kind) end++;
        if (end - column >= 3) {
          for (let matchedColumn = column; matchedColumn < end; matchedColumn++) {
            matches.add(gridIndex$1(row, matchedColumn));
          }
        }
        column = end;
      }
    }

    for (let column = 0; column < MATCH3_COLUMNS; column++) {
      let row = 0;
      while (row < MATCH3_ROWS) {
        const kind = getGem(grid, row, column);
        if (kind === null) {
          row++;
          continue;
        }
        let end = row + 1;
        while (end < MATCH3_ROWS && getGem(grid, end, column) === kind) end++;
        if (end - row >= 3) {
          for (let matchedRow = row; matchedRow < end; matchedRow++) {
            matches.add(gridIndex$1(matchedRow, column));
          }
        }
        row = end;
      }
    }

    return matches;
  }

  function hasLegalGemSwap(grid         )          {
    return findLegalGemSwap(grid) !== null;
  }

  function findLegalGemSwap(
    grid         ,
  )                                               {
    if (findGemMatches(grid).size > 0) return null;
    for (let row = 0; row < MATCH3_ROWS; row++) {
      for (let column = 0; column < MATCH3_COLUMNS; column++) {
        if (column + 1 < MATCH3_COLUMNS && swapCreatesMatch(grid, row, column, row, column + 1)) {
          return [{ row, column }, { row, column: column + 1 }];
        }
        if (row + 1 < MATCH3_ROWS && swapCreatesMatch(grid, row, column, row + 1, column)) {
          return [{ row, column }, { row: row + 1, column }];
        }
      }
    }
    return null;
  }

  function gridIndex$1(row        , column        )         {
    return row * MATCH3_COLUMNS + column;
  }

  function getGem(grid         , row        , column        )                 {
    return grid[row]?.[column] ?? null;
  }

  function setGem(
    grid         ,
    row        ,
    column        ,
    kind                ,
  )       {
    const line = grid[row];
    if (!line || column < 0 || column >= MATCH3_COLUMNS) {
      throw new RangeError(`Invalid match-3 cell (${row}, ${column}).`);
    }
    line[column] = kind;
  }

  function emptyGemGrid()          {
    return Array.from(
      { length: MATCH3_ROWS },
      () => Array                (MATCH3_COLUMNS).fill(null),
    );
  }

  function chooseInitialKind(
    grid         ,
    row        ,
    column        ,
    random              ,
  )          {
    const candidates = Array.from({ length: MATCH3_KIND_COUNT }, (_, kind) => kind           );
    shuffle(candidates, random);
    for (const candidate of candidates) {
      const horizontalMatch = column >= 2
        && getGem(grid, row, column - 1) === candidate
        && getGem(grid, row, column - 2) === candidate;
      const verticalMatch = row >= 2
        && getGem(grid, row - 1, column) === candidate
        && getGem(grid, row - 2, column) === candidate;
      if (!horizontalMatch && !verticalMatch) return candidate;
    }
    return 0;
  }

  function swapCreatesMatch(
    grid         ,
    firstRow        ,
    firstColumn        ,
    secondRow        ,
    secondColumn        ,
  )          {
    const first = getGem(grid, firstRow, firstColumn);
    const second = getGem(grid, secondRow, secondColumn);
    if (first === null || second === null || first === second) return false;
    setGem(grid, firstRow, firstColumn, second);
    setGem(grid, secondRow, secondColumn, first);
    const createsMatch = findGemMatches(grid).size > 0;
    setGem(grid, firstRow, firstColumn, first);
    setGem(grid, secondRow, secondColumn, second);
    return createsMatch;
  }

  function shuffle   (values     , random              )       {
    for (let index = values.length - 1; index > 0; index--) {
      const swapIndex = Math.min(index, Math.floor(random() * (index + 1)));
      const value = values[index];
      values[index] = values[swapIndex] ;
      values[swapIndex] = value ;
    }
  }

  const ROWS = 8;
  const COLUMNS = 8;

  /** Plans normal matches and the special tile retained by each match group. */
  function planMatchedClear(
    grid             ,
    preferredSpawns                          = [],
  )                 {
    const groups = groupRuns(findMatchRuns(grid));
    const clear = new Set        ();
    const spawns                 = [];
    let matchedCellCount = 0;

    for (const group of groups) {
      matchedCellCount += group.cells.size;
      for (const index of group.cells) clear.add(index);
      const spawnSpecial = specialForGroup(group);
      if (!spawnSpecial) continue;
      const spawnIndex = chooseSpawnIndex(grid, group, preferredSpawns);
      if (spawnIndex === null) continue;
      clear.delete(spawnIndex);
      spawns.push({
        position: decodeIndex(spawnIndex),
        special: spawnSpecial,
        color: spawnSpecial === 'rainbow' ? null : group.color,
        matchedCellCount: group.cells.size,
      });
    }

    return { matchedCellCount, clear, spawns };
  }

  /** Expands a clear set through bomb and super-bomb chain reactions.
   * Rainbow tiles are blast-proof and are only consumed by a swap that activates them.
   */
  function expandTriggeredSpecials(grid             , initialClear                     )              {
    const clear = new Set        ();
    const queue           = [];
    for (const index of initialClear) addClearIndex(grid, clear, queue, index);

    for (let cursor = 0; cursor < queue.length; cursor++) {
      const index = requiredItem(queue, cursor, 'special clear queue');
      const cell = cellAtIndex(grid, index);
      if (!cell) continue;
      const radius = cell.special === 'bomb' ? 1 : cell.special === 'super-bomb' ? 2 : 0;
      if (radius === 0) continue;
      const center = decodeIndex(index);
      addRadius(grid, clear, queue, center, radius);
    }
    return clear;
  }

  /** Handles every swap whose behavior is defined by a rainbow tile. */
  function planSpecialSwap(
    grid             ,
    first              ,
    second              ,
  )                         {
    const firstCell = getCell(grid, first.row, first.column);
    const secondCell = getCell(grid, second.row, second.column);
    if (!firstCell || !secondCell) return null;
    const firstRainbow = firstCell.special === 'rainbow';
    const secondRainbow = secondCell.special === 'rainbow';
    if (!firstRainbow && !secondRainbow) return null;

    const rainbowPosition = firstRainbow ? first : second;
    const otherCell = firstRainbow ? secondCell : firstCell;
    const rainbowIndex = gridIndex(rainbowPosition.row, rainbowPosition.column);

    if (firstRainbow && secondRainbow) {
      const clear = new Set        ();
      const activatedRainbows = new Set([gridIndex(first.row, first.column), gridIndex(second.row, second.column)]);
      forEachCell(grid, (cell, index) => {
        if (cell.special !== 'rainbow' || activatedRainbows.has(index)) clear.add(index);
      });
      return {
        kind: 'rainbow-rainbow',
        clear,
        conversion: null,
        targetColor: null,
        activatedRainbows: [first, second],
      };
    }

    if (otherCell.color === null) return null;
    const colorTargets = indexesForColor(grid, otherCell.color);
    const clear = new Set        ([rainbowIndex]);

    if (otherCell.special === 'bomb' || otherCell.special === 'super-bomb') {
      const convertedSpecial = otherCell.special;
      const blastRadius = convertedSpecial === 'super-bomb' ? 2 : 1;
      const conversionIndexes = new Set        ();
      for (const index of colorTargets) {
        conversionIndexes.add(index);
        const position = decodeIndex(index);
        addRadius(grid, clear, [], position, blastRadius);
      }
      return {
        kind: convertedSpecial === 'super-bomb' ? 'rainbow-super-bomb' : 'rainbow-bomb',
        clear: includeActivatedRainbow(expandTriggeredSpecials(grid, clear), rainbowIndex),
        conversion: { indexes: conversionIndexes, special: convertedSpecial },
        targetColor: otherCell.color,
        activatedRainbows: [rainbowPosition],
      };
    }

    for (const index of colorTargets) clear.add(index);
    return {
      kind: 'rainbow-color',
      clear: includeActivatedRainbow(expandTriggeredSpecials(grid, clear), rainbowIndex),
      conversion: null,
      targetColor: otherCell.color,
      activatedRainbows: [rainbowPosition],
    };
  }

  function findRainbowSwap(grid             )                                               {
    for (let row = 0; row < ROWS; row++) {
      for (let column = 0; column < COLUMNS; column++) {
        if (getCell(grid, row, column)?.special !== 'rainbow') continue;
        const neighbor = column + 1 < COLUMNS
          ? { row, column: column + 1 }
          : column > 0
            ? { row, column: column - 1 }
            : row + 1 < ROWS
              ? { row: row + 1, column }
              : row > 0
                ? { row: row - 1, column }
                : null;
        if (neighbor && getCell(grid, neighbor.row, neighbor.column)) return [{ row, column }, neighbor];
      }
    }
    return null;
  }

  function findMatchRuns(grid             )             {
    const runs             = [];
    for (let row = 0; row < ROWS; row++) {
      let column = 0;
      while (column < COLUMNS) {
        const color = matchColor(getCell(grid, row, column));
        if (color === null) {
          column++;
          continue;
        }
        let end = column + 1;
        while (end < COLUMNS && matchColor(getCell(grid, row, end)) === color) end++;
        if (end - column >= 3) {
          runs.push({
            color,
            orientation: 'horizontal',
            cells: Array.from({ length: end - column }, (_, offset) => gridIndex(row, column + offset)),
          });
        }
        column = end;
      }
    }

    for (let column = 0; column < COLUMNS; column++) {
      let row = 0;
      while (row < ROWS) {
        const color = matchColor(getCell(grid, row, column));
        if (color === null) {
          row++;
          continue;
        }
        let end = row + 1;
        while (end < ROWS && matchColor(getCell(grid, end, column)) === color) end++;
        if (end - row >= 3) {
          runs.push({
            color,
            orientation: 'vertical',
            cells: Array.from({ length: end - row }, (_, offset) => gridIndex(row + offset, column)),
          });
        }
        row = end;
      }
    }
    return runs;
  }

  function groupRuns(runs                     )               {
    const parents = runs.map((_, index) => index);
    const ownerByCell = new Map                ();
    for (let runIndex = 0; runIndex < runs.length; runIndex++) {
      const run = requiredItem(runs, runIndex, 'match runs');
      for (const cell of run.cells) {
        const owner = ownerByCell.get(cell);
        if (owner === undefined) ownerByCell.set(cell, runIndex);
        else union(parents, runIndex, owner);
      }
    }

    const grouped = new Map                    ();
    for (let runIndex = 0; runIndex < runs.length; runIndex++) {
      const root = findRoot(parents, runIndex);
      const group = grouped.get(root) ?? [];
      group.push(requiredItem(runs, runIndex, 'match runs'));
      grouped.set(root, group);
    }

    return [...grouped.values()].map(groupRuns => ({
      color: requiredItem(groupRuns, 0, 'grouped match runs').color,
      runs: groupRuns,
      cells: new Set(groupRuns.flatMap(run => run.cells)),
    }));
  }

  function specialForGroup(group            )                                 {
    const orientations = new Set(group.runs.map(run => run.orientation));
    if (orientations.size > 1 && group.cells.size >= 5) return 'super-bomb';
    const longestRun = Math.max(...group.runs.map(run => run.cells.length));
    if (longestRun >= 5) return 'rainbow';
    if (longestRun >= 4) return 'bomb';
    return null;
  }

  function chooseSpawnIndex(
    grid             ,
    group            ,
    preferred                         ,
  )                {
    for (const position of preferred) {
      const index = gridIndex(position.row, position.column);
      if (group.cells.has(index) && cellAtIndex(grid, index)?.special === 'normal') return index;
    }

    if (new Set(group.runs.map(run => run.orientation)).size > 1) {
      const horizontal = group.runs.filter(run => run.orientation === 'horizontal');
      const verticalCells = new Set(group.runs
        .filter(run => run.orientation === 'vertical')
        .flatMap(run => run.cells));
      for (const run of horizontal) {
        const intersection = run.cells.find(index => verticalCells.has(index)
          && cellAtIndex(grid, index)?.special === 'normal');
        if (intersection !== undefined) return intersection;
      }
    }

    const longest = [...group.runs].sort((a, b) => b.cells.length - a.cells.length)[0];
    if (!longest) throw new Error('Cannot choose a special spawn without a match run.');
    const normalCells = longest.cells.filter(index => cellAtIndex(grid, index)?.special === 'normal');
    if (normalCells.length === 0) return null;
    return requiredItem(normalCells, Math.floor((normalCells.length - 1) / 2), 'special spawn run');
  }

  function indexesForColor(grid             , color         )           {
    const indexes           = [];
    forEachCell(grid, (cell, index) => {
      if (cell.color === color) indexes.push(index);
    });
    return indexes;
  }

  function addRadius(
    grid             ,
    clear             ,
    queue          ,
    center              ,
    radius        ,
  )       {
    for (let row = center.row - radius; row <= center.row + radius; row++) {
      for (let column = center.column - radius; column <= center.column + radius; column++) {
        if (row < 0 || row >= ROWS || column < 0 || column >= COLUMNS) continue;
        addClearIndex(grid, clear, queue, gridIndex(row, column));
      }
    }
  }

  function addClearIndex(grid             , clear             , queue          , index        )       {
    const cell = cellAtIndex(grid, index);
    if (!cell || cell.special === 'rainbow' || clear.has(index)) return;
    clear.add(index);
    queue.push(index);
  }

  function includeActivatedRainbow(clear             , rainbowIndex        )              {
    clear.add(rainbowIndex);
    return clear;
  }

  function forEachCell(grid             , visit                                            )       {
    for (let row = 0; row < ROWS; row++) {
      for (let column = 0; column < COLUMNS; column++) {
        const cell = getCell(grid, row, column);
        if (cell) visit(cell, gridIndex(row, column));
      }
    }
  }

  function matchColor(cell                    )                 {
    return cell?.special === 'rainbow' ? null : cell?.color ?? null;
  }

  function getCell(grid             , row        , column        )                     {
    return grid[row]?.[column] ?? null;
  }

  function cellAtIndex(grid             , index        )                     {
    const position = decodeIndex(index);
    return getCell(grid, position.row, position.column);
  }

  function gridIndex(row        , column        )         {
    return row * COLUMNS + column;
  }

  function decodeIndex(index        )               {
    return { row: Math.floor(index / COLUMNS), column: index % COLUMNS };
  }

  function findRoot(parents          , index        )         {
    const parent = requiredItem(parents, index, 'match group parents');
    if (parent === index) return index;
    const root = findRoot(parents, parent);
    parents[index] = root;
    return root;
  }

  function union(parents          , first        , second        )       {
    const firstRoot = findRoot(parents, first);
    const secondRoot = findRoot(parents, second);
    if (firstRoot !== secondRoot) parents[secondRoot] = firstRoot;
  }

  function requiredItem   (values              , index        , label        )    {
    const value = values[index];
    if (value === undefined) throw new RangeError(`${label} is missing index ${index}.`);
    return value;
  }

  var rules$1 = {"name":"晶核消消乐","id":"gems-v1","version":1,"description":"8×8 grid，每格有 color 和 special。相邻交换成三连或触发彩虹，四连等可留特殊块，连锁倍数递增，补充随机六色。动作是起点和终点行列。最大化分数。","search":["单步评分","三次补色采样","两步束搜索"],"features":["首轮匹配数","生成特殊块数","彩虹交换","交换行号和","连锁层数","模拟分数除10","触发特殊块数","首轮涉及列数"],"failures":["单次消除为主","缺少特殊块","特殊块未触发","连锁收益不足"],"example":{"swap":[[1,2],[1,3]],"special":"bomb"}};

  function start(random) {
    return {
      grid: createPlayableGemGrid(random).map((row) => row.map((color) => ({ color, special: 'normal' }))),
    };
  }
  // The caller receives immutable cell values. Only row arrays are copied.
  function preview({ grid }, action) {
    if (!/^[0-7]{4}$/.test(action)) return;
    const [r, c, y, x] = [...action].map(Number);
    if (Math.abs(r - y) + Math.abs(c - x) !== 1) return;
    const g = grid.map((row) => row.slice());
    [g[r][c], g[y][x]] = [g[y][x], g[r][c]];
    const a = { row: y, column: x },
      b = { row: r, column: c };
    const special = planSpecialSwap(g, a, b);
    const plan = special ?? planMatchedClear(g, [a, b]);
    if (!special && !plan.matchedCellCount) return;
    return { action, grid: g, plan, special: !!special };
  }
  function actions$1(state) {
    const result = [];
    for (let r = 0; r < 8; r++)
      for (let c = 0; c < 8; c++) {
        for (const [y, x] of [
          [r + 1, c],
          [r, c + 1],
        ]) {
          if (y > 7 || x > 7) continue;
          const action = '' + r + c + y + x;
          const p = preview(state, action);
          if (p) result.push(p);
        }
      }
    return result;
  }
  // Refill uses an injected environment RNG. The search supplies independent samples.
  function settle(edge, random) {
    const grid = edge.grid.map((row) => row.slice());
    let plan = edge.plan,
      score = 0,
      cascades = 0,
      spawned = 0,
      blasts = 0;
    do {
      const clear = plan.spawns ? expandTriggeredSpecials(grid, plan.clear) : plan.clear;
      for (const {
        position: { row, column },
        color,
        special,
      } of plan.spawns ?? []) {
        clear.delete(row * 8 + column);
        grid[row][column] = { color, special };
        spawned++;
      }
      for (const i of clear) {
        if (grid[i >> 3][i % 8].special !== 'normal') blasts++;
        grid[i >> 3][i % 8] = null;
      }
      score += (clear.size + (plan.spawns?.length ?? 0)) * 10 * ++cascades;
      for (let c = 0; c < 8; c++) {
        let w = 7;
        for (let r = 7; r >= 0; r--) if (grid[r][c]) grid[w--][c] = grid[r][c];
        while (w >= 0) grid[w--][c] = { color: Math.floor(random() * MATCH3_KIND_COUNT), special: 'normal' };
      }
      plan = planMatchedClear(grid);
      if (cascades >= 64) throw Error('cascade budget');
    } while (plan.matchedCellCount);
    const next =
      findRainbowSwap(grid) || findLegalGemSwap(grid.map((row) => row.map((cell) => cell.color)))
        ? { grid }
        : start(random);
    return { next, score, cascades, spawned, blasts };
  }
  const port$1 = { rules: rules$1, start, preview, actions: actions$1, settle };

  const TETRIS_SCORE_BY_LINES = [0, 1, 4, 12, 32]         ;

  const TETRIS_SHAPES                                   = {
    I: [{ row: 1, col: 0 }, { row: 1, col: 1 }, { row: 1, col: 2 }, { row: 1, col: 3 }],
    J: [{ row: 0, col: 0 }, { row: 1, col: 0 }, { row: 1, col: 1 }, { row: 1, col: 2 }],
    L: [{ row: 0, col: 2 }, { row: 1, col: 0 }, { row: 1, col: 1 }, { row: 1, col: 2 }],
    O: [{ row: 0, col: 1 }, { row: 0, col: 2 }, { row: 1, col: 1 }, { row: 1, col: 2 }],
    S: [{ row: 0, col: 1 }, { row: 0, col: 2 }, { row: 1, col: 0 }, { row: 1, col: 1 }],
    T: [{ row: 0, col: 1 }, { row: 1, col: 0 }, { row: 1, col: 1 }, { row: 1, col: 2 }],
    Z: [{ row: 0, col: 0 }, { row: 0, col: 1 }, { row: 1, col: 1 }, { row: 1, col: 2 }],
  };

  const TETRIS_KINDS = Object.keys(TETRIS_SHAPES)               ;
  new Set        (TETRIS_KINDS);

  function requiredItemAt   (items              , index        , label        )    {
    const value = items[index];
    if (value === undefined) throw new RangeError(`${label} index ${index} is out of bounds.`);
    return value;
  }

  function createEmptyTetrisBoard(rows        , cols        )                                 {
    return Array.from({ length: rows }, () => Array(cols).fill(null));
  }

  function rotateTetrisPoint(
    point             ,
    rotation        ,
    kind           ,
  )              {
    if (kind === 'O') return point;
    let row = point.row;
    let col = point.col;
    for (let index = 0; index < rotation % 4; index++) [row, col] = [col, 3 - row];
    return { row, col };
  }

  function randomTetrisKind(random = Math.random)            {
    return requiredItemAt(
      TETRIS_KINDS,
      Math.floor(random() * TETRIS_KINDS.length),
      'Tetris piece kinds',
    );
  }

  var rules = {"name":"俄罗斯方块","id":"blocks-v1","version":1,"description":"20×10 grid 含 null 或方块类型，current 为当前块，next 为可见预告。动作是顺时针旋转次数、左右平移后硬降。消1到4行分别得1/4/12/32分。避免堵顶并消行。","search":["单层落点评分","前四落点束搜索","双层穷举"],"features":["消行数","总高度","空洞数","相邻高度差总和","最高列","深井总深","落点行号","消行得分"],"failures":["堵顶","留下空洞","堆叠过高","表面崎岖"],"example":{"current":{"kind":"T","row":0,"col":3,"rotation":0},"next":"I"}};

  const spawn = (kind) => ({ kind, row: 0, col: 3, rotation: 0 });
  const shapes = Object.fromEntries(
    Object.entries(TETRIS_SHAPES).map(([kind, points]) => [
      kind,
      Array.from({ length: 4 }, (_, r) => points.map((p) => rotateTetrisPoint(p, r, kind))),
    ])
  );
  function valid(grid, shape, r, c) {
    for (const p of shape) if (grid[r + p.row]?.[c + p.col] !== null) return false;
    return true;
  }
  // Rotate with the same ordered wall kicks as the live input, walk horizontally,
  // then hard-drop. Never teleport through an obstructed column.
  function actions({ grid, current, next }) {
    const { kind, row } = current;
    let col = current.col;
    const result = [];
    for (let turns = 0; turns < (kind === 'O' ? 1 : 4); turns++) {
      const shape = shapes[kind][(current.rotation + turns) % 4];
      const kick = (turns ? [0, -1, 1, -2, 2] : [0]).find((k) => valid(grid, shape, row, col + k));
      if (kick === undefined) break;
      col += kick;
      for (const dir of [-1, 1]) {
        for (let x = dir < 0 ? col : col + 1; valid(grid, shape, row, x); x += dir) {
          let y = row;
          while (valid(grid, shape, y + 1, x)) y++;
          const g = grid.slice();
          for (const p of shape) {
            const i = p.row + y;
            if (g[i] === grid[i]) g[i] = g[i].slice();
            g[i][p.col + x] = kind;
          }
          const board = g.filter((line) => line.includes(null)),
            lines = 20 - board.length;
          for (let i = 0; i < lines; i++) board.unshift(Array(10).fill(null));
          const action = String(turns) + (dir < 0 ? 'L' : 'R').repeat(Math.abs(col - x));
          result.push({
            action,
            grid: board,
            lines,
            score: TETRIS_SCORE_BY_LINES[lines],
            landing: y,
            lost: !!next && !valid(board, shapes[next][0], 0, 3),
          });
        }
      }
    }
    return result;
  }
  const port = {
    rules,
    actions,
    spawn,
    start: (random) => ({
      grid: createEmptyTetrisBoard(20, 10),
      current: spawn(randomTetrisKind(random)),
      next: randomTetrisKind(random),
    }),
    advance: (state, edge, random) => ({
      grid: edge.grid,
      current: spawn(state.next),
      next: randomTetrisKind(random),
    }),
  };

  const games = new Map([port$2, port$1, port].map((api) => [api.rules.id, api]));
  const defaults = { 'sudoku-v1': 'P2La', 'gems-v1': 'P2Ga', 'blocks-v1': 'P2Ga4Mc3MSbSdS' };
  function program(code) {
    if (!code.startsWith('P2')) throw Error('strategy version');
    return compile(code);
  }

  const cells = Array.from({ length: 81 }, (_, i) => ({
    r: Math.floor(i / 9),
    c: i % 9,
    box: Math.floor(i / 27) * 3 + Math.floor((i % 9) / 3),
    i,
  }));
  const units = cells.map((p) =>
    ['r', 'c', 'box'].map((k) => cells.filter((q) => p !== q && p[k] === q[k]).map((q) => q.i))
  );
  const peers = units.map((u) => [...new Set(u.flat())]);
  const digits = Array.from({ length: 512 }, (_, mask) =>
    [1, 2, 3, 4, 5, 6, 7, 8, 9].filter((n) => mask & (1 << (n - 1)))
  );
  // Only the public 81 values enter the solver. Propagate constraints by
  // bit masks, and restore every affected peer when a branch fails.
  function solve(state, p, limit = 3200, press = false) {
    const grid = state.grid.flat(),
      masks = grid.map((v, i) =>
        v ? 0 : peers[i].reduce((mask, j) => (grid[j] ? mask & ~(1 << (grid[j] - 1)) : mask), 511)
      );
    const moves = [];
    let nodes = 0,
      backs = 0,
      scans = 0,
      conflicts = 0;
    function visit() {
      if (++nodes > limit) return false;
      let selected = -1,
        best = -Infinity,
        order;
      for (const { i } of cells) {
        if (grid[i]) continue;
        const mask = masks[i];
        if (!mask) {
          conflicts++;
          return false;
        }
        const options = digits[mask];
        scans++;
        if (p.mode === 'B' && options.length === 1) {
          selected = i;
          order = options;
          break;
        }
        let empty = 0;
        for (const j of peers[i]) if (masks[j]) empty++;
        const scores = [];
        for (const n of options) {
          const bit = 1 << (n - 1);
          let impact = 0,
            risk = 0,
            forced = 0;
          for (const j of peers[i]) {
            if (!(masks[j] & bit)) continue;
            impact++;
            if (masks[j] === bit) risk++;
            if (digits[masks[j]].length === 2) forced++;
          }
          const hidden = Number(units[i].some((group) => group.every((j) => !(masks[j] & bit))));
          const box = units[i][2].reduce((s, j) => s + Number(!!masks[j]), 0);
          const score =
            p.combine(p.score([-options.length, empty, impact, hidden, risk, box, n, forced]),
              p.scheduled&&p.expand(options.length-1,empty,3)?forced-risk:0,0) +
            (press ? 0.15 * forced : 0);
          scores.push({ n, score });
        }
        scores.sort((a, b) => b.score - a.score);
        if (scores[0].score > best) {
          best = scores[0].score;
          selected = i;
          order = scores.map((o) => o.n);
        }
      }
      if (selected < 0) return true;
      const { r, c } = cells[selected],
        old = masks[selected];
      for (const n of order) {
        const bit = 1 << (n - 1),
          touched = [];
        grid[selected] = n;
        masks[selected] = 0;
        for (const j of peers[selected])
          if (masks[j] & bit) {
            masks[j] ^= bit;
            touched.push(j);
          }
        moves.push('' + r + c + n);
        if (visit()) return true;
        moves.pop();
        for (const j of touched) masks[j] |= bit;
        masks[selected] = old;
        grid[selected] = 0;
        backs++;
        if (p.mode === 'G' || nodes >= limit) break;
      }
      return false;
    }
    const valid = grid.length === 81 && grid.every((n, i) => !n || !peers[i].some((j) => grid[j] === n));
    const solved = valid && visit();
    return { moves, solved, nodes, backs, scans, conflicts };
  }

  function gemRank(move, p, press, sample) {
    const spawns = move.plan.spawns?.length ?? 0;
    const count = move.plan.clear.size + spawns;
    const columns = new Set([...move.plan.clear].map((i) => i % 8)).size;
    const depth = Number(move.action[0]) + Number(move.action[2]);
    const features = [
      count,
      spawns,
      Number(move.special),
      depth,
      sample?.cascades ?? 1,
      (sample?.score ?? count * 10) / 10,
      sample?.blasts ?? Number(move.special),
      columns,
    ];
    return p.score(features) + (press ? count : 0);
  }
  function exchange(state, p, press = false) {
    const ranked = port$1
      .actions(state)
      .map((move) => ({ move, value: gemRank(move, p, press) }))
      .sort((a, b) => b.value - a.value);
    if (p.mode === 'G') return ranked[0]?.move;
    // Common random numbers make candidate comparisons fair. No draws from
    // the game's actual refill generator, even in the training simulator.
    const finalists=ranked.filter((_,i)=>p.expand(i,ranked.length,p.mode==='B'?3:ranked.length));
    for (const entry of finalists) {
      let total = 0;
      const count = p.mode === 'L' ? 3 : 1;
      for (let i = 0; i < count; i++) {
        const sample = port$1.settle(entry.move, randomFor(13579 + i * 17));
        let value = gemRank(entry.move, p, press, sample);
        if (p.mode === 'B') {
          let future = -Infinity;
          for (const next of port$1.actions(sample.next)) future = Math.max(future, gemRank(next, p, press));
          if (Number.isFinite(future)) value=p.combine(value,future,0.6);
        }
        total += value;
      }
      entry.value = total / count;
    }

    return finalists.sort((a, b) => b.value - a.value)[0]?.move;
  }

  function skyline(edge) {
    const heights = Array(10).fill(0);
    let holes = 0,
      rough = 0,
      peak = 0,
      sum = 0,
      wells = 0;
    for (let c = 0; c < 10; c++) {
      let h = 0;
      for (let r = 0; r < 20; r++) {
        if (edge.grid[r][c]) {
          if (!h) h = 20 - r;
        } else if (h) holes++;
      }
      heights[c] = h;
      sum += h;
      peak = Math.max(peak, h);
      if (c) rough += Math.abs(heights[c - 1] - h);
    }
    for (let c = 0; c < 10; c++)
      wells += Math.max(0, Math.min(heights[c - 1] ?? 20, heights[c + 1] ?? 20) - heights[c] - 1);
    return [edge.lines, sum, holes, rough, peak, wells, edge.landing, edge.score];
  }
  function placement(state, p, press = false) {
    const rank = (edge) => p.score(skyline(edge)) + (press ? edge.score * 5 : 0);
    const options = port.actions(state);
    const ranked = options
      .filter((e) => !e.lost)
      .map((move) => ({ move, value: rank(move) }))
      .sort((a, b) => b.value - a.value);
    if (!ranked.length) return options[0];
    if (p.mode === 'G') return ranked[0].move;
    const beam=ranked.filter((_,i)=>p.expand(i,ranked.length,p.mode==='L'?4:ranked.length));
    for (const item of beam) {
      const next = { grid: item.move.grid, current: port.spawn(state.next) };
      let best = -Infinity;
      for (const e of port.actions(next)) best = Math.max(best, rank(e));
      item.value=p.combine(item.value,best,0.75);
    }
    return beam.sort((a, b) => b.value - a.value)[0].move;
  }
  function decide$1({ game, state, code, style }) {
    const p = program(code || defaults[game]),
      press = style === 'press';
    if (game === port$2.rules.id) return { moves: solve(state, p, 3200, press).moves, program: p.code };
    const edge = game === port$1.rules.id ? exchange(state, p, press) : placement(state, p, press);
    return { moves: edge ? [edge.action] : [], program: p.code };
  }

  // A bounded offline experiment. Training feedback never reads validation seeds.

  function sample(api, seed) {
    const random = randomFor(seed);
    return { start: api.start(random), seed };
  }
  function play(api, sample, p, full = false) {
    const { id } = api.rules;
    const faults = [0, 0, 0, 0];
    let state = sample.start;
    const random = randomFor(sample.seed ^ 0x36f31);
    if (id === 'sudoku-v1') {
      const r = solve(state, p, full ? 3200 : 500);
      const cost = Math.min(19000, r.backs * 55 + r.scans);
      return {
        metrics: [r.solved ? 20000 - cost : 0, Number(r.solved), Number(r.solved)],
        faults: [r.backs, Number(!r.solved) * 10000, r.conflicts * 3, Math.ceil(r.scans / 100)],
      };
    }
    if (id === 'gems-v1') {
      let points = 0;
      const n = full ? 24 : 8;
      for (let i = 0; i < n; i++) {
        const edge = p.pick ? p.pick(state) : exchange(state, p);
        if (!edge) return { metrics: [points, points, 0], faults };
        const v = api.settle(edge, random);
        points += v.score;
        faults[0] += Number(v.cascades === 1);
        faults[1] += Number(!v.spawned);
        faults[2] += Number(state.grid.some((row) => row.some((c) => c.special !== 'normal')) && !v.blasts);
        faults[3] += Number(v.score < 60);
        state = v.next;
      }
      return { metrics: [points, points, 1], faults };
    }
    let lines = 0,
      points = 0,
      holes = 0,
      peak = 0,
      steps = 0;
    const n = full ? 70 : 24;
    for (; steps < n; steps++) {
      const m = p.pick ? p.pick(state) : placement(state, p);
      if (!m) break;
      const k = skyline(m);
      holes = k[2];
      peak = k[4];
      faults[1] += Number(holes > 0);
      faults[2] += Number(peak > 11) * 2;
      faults[3] += Number(k[3] > 12);
      lines += m.lines;
      points += m.score;
      if (m.lost) break;
      state = api.advance(state, m, random);
    }
    if (steps < n) faults[0] = 2 * n;
    return {
      metrics: [
        Math.max(0, steps * 40 + lines * 300 + points * 30 - peak * 8 - holes * 25),
        lines,
        Number(steps === n),
      ],
      faults,
    };
  }
  const total = (rows) => rows.reduce((s, r) => s + r[0], 0);
  function evaluate(api, samples, code, full = false) {
    const p = program(code);
    const results = samples.map((s) => play(api, s, p, full));
    const faults = [0, 1, 2, 3].map((i) => results.reduce((s, r) => s + r.faults[i], 0));
    const metrics = results.map((r) => r.metrics);
    const amount = Math.max(...faults),
      cause = faults.indexOf(amount);
    return { code, score: total(metrics), metrics, cause, amount };
  }
  // Mechanisms and raw attributes are provided by the planner. Each weakness
  // suggests ingredients, not a solution. Evolve cross-terms, thresholds,
  // ratios and nonlinear penalties against the best surviving expression.
  const ingredients = {
    'sudoku-v1': [
      ['d', 'a', 'h'],
      ['a', 'd', 'h'],
      ['e', 'c', 'a'],
      ['d', 'a', 'b'],
    ],
    'gems-v1': [
      ['e', 'f', 'h'],
      ['b', 'h', 'a'],
      ['g', 'c', 'b'],
      ['f', 'a', 'e'],
    ],
    'blocks-v1': [
      ['e', 'c', 'b'],
      ['c', 'e', 'b'],
      ['e', 'b', 'f'],
      ['d', 'f', 'c'],
    ],
  };
  const roots = {
    'sudoku-v1': ['a', 'a9Md8MAeS', 'a4MhAeS', 'a9Md9MAbA'],
    'gems-v1': ['a', 'ab5MA', 'feA', 'ab6MAg4MA'],
    'blocks-v1': ['a4Mc6MSbSdS', 'a5Mc8MSd2MSeS', 'a9Mc9MSbSdS', 'a7Mc9MSbSd2MS'],
  };
  function breed(game, parent, gen, random, seen) {
    const pick = (a) => a[Math.floor(random() * a.length)];
    const pool = [];
    const terms = ingredients[game][parent.cause];
    for (let i = 0; pool.length < 4 && i < 100; i++) {
      const j = pool.length;
      const mode = j < 3 ? 'GLB'[j] : parent.code[2];
      let expr = gen === 0 && i < 4 ? roots[game][i] : parent.code.split('Z')[0].slice(3);
      if (gen > 0 || i >= 4 || j === 3) {
        if (expr.length > 35) expr = pick(roots[game]);
        const a = pick(terms),
          b = pick(terms),
          weight = pick('23456789');
        const feature = pick([a + 'Q', a + b + 'R', a + b + 'M', a + weight + 'T', a + b + 'X', a + b + 'N']);
        const penalty = game === 'blocks-v1' || (game === 'sudoku-v1' && a === 'e');
        expr += feature + pick('12345') + 'M' + (penalty ? 'S' : 'A');
      }
      let code = 'P2' + mode + expr;
      if(globalThis.petCompile&&((j===3&&mode!=='G')||(gen>0&&j===2))){
        // Adapt breadth to failures; search the cutoff and backup operators too.
        const width=1+((i+gen+parent.cause)%6);
        code+='Z'+width+(2+(parent.amount+i)%8)+((gen+i+parent.cause)%4);
      }
      if (!seen.has(code)) {
        seen.add(code);
        pool.push(code);
      }
    }
    if (pool.length !== 4) throw Error('candidate budget');
    return pool;
  }
  function safe(old, next) {
    return old.every((r, i) => next[i][2] >= r[2]) && next.reduce((s, r, i) => s + r[1] - old[i][1], 0) >= 0;
  }
  function evolve({ game, round, previous = '', proposals = [],transfer }, progress = () => {}) {
    const api = games.get(game);
    if (!api || !Number.isSafeInteger(round) || round < 1) throw Error('invalid trial');
    const base = previous || defaults[game];
    const seen = new Set([base]),
      random = randomFor(round * 6521);
    if (proposals.length) {
      if (proposals.length < 2 || proposals.length > 8) throw Error('candidate count');
      for (const code of proposals) {
        program(code);
        if (seen.has(code)) throw Error('duplicate seed');
        seen.add(code);
      }
    }
    const samples = (n, start) => Array.from({ length: n }, (_, i) => sample(api, round * 1009 + start + i));
    const training = samples(4, 0);
    const control = evaluate(api, training, base);
    let best,
      parent = control;
    const history = [];
    for (let i = 0; i < 3; i++) {
      const codes = i === 0 && proposals.length ? proposals : breed(game, parent, i, random, seen);
      if(i===0 && transfer && !proposals.length && transfer!==base && !seen.has(transfer)){
        seen.delete(codes[3]); codes[3]=transfer; seen.add(transfer);
      }
      const winner = codes.map((code) => evaluate(api, training, code)).sort((a, b) => b.score - a.score)[0];
      if (!best || winner.score > best.score) best = winner;
      const record = { cause: parent.cause, amount: parent.amount, code: winner.code, score: winner.score };
      history.push(record);
      progress({ step: i + 1, ...record });
      if (best.score >= parent.score) parent = best;
    }
    // Freeze the program before generating independent full-length boards.
    const validation = samples(6, 30);
    const baseline = evaluate(api, validation, base, true);
    const candidate = evaluate(api, validation, best.code, true);
    const again = evaluate(api, samples(6, 30), best.code, true);
    const evolution = {
      history,
      seeds: proposals,
      old: baseline.metrics,
      new: candidate.metrics,
      repeat: again.metrics,
    };
    return {
      game,
      round,
      previous,
      code: best.code,
      candidates: seen.size - 1,
      initial: control.score,
      score: best.score,
      before: baseline.score,
      after: candidate.score,
      replay: again.score,
      evolution,
    };
  }

  var sphere = [[42,44,52,59,66],[55,57,60,78,107],[95,97,125,127,130],[112,114,122,129,136],[88,90,118,120,123],[48,50,53,79,85],[102,104,132,134,137],[62,64,67,100,106],[109,111,139,141,143],[81,83,115,117,146],[69,71,73,93,99],[45,47,76,86,92],[43,42,47,46,72,75],[46,45,50,49,84,87],[44,43,49,48,51,54],[54,53,57,56,77,80],[52,51,56,55,58,61],[61,60,64,63,105,108],[59,58,63,62,65,68],[68,67,71,70,98,101],[66,65,70,69,72,74],[74,73,76,75,91,94],[80,79,83,82,148,149],[78,77,82,81,159,161],[87,86,90,89,151,152],[85,84,89,88,147,149],[94,93,97,96,154,155],[92,91,96,95,150,152],[101,100,104,103,157,158],[99,98,103,102,153,155],[108,107,111,110,160,161],[106,105,110,109,156,158],[113,112,117,116,142,145],[116,115,120,119,147,148],[114,113,119,118,121,124],[124,123,127,126,150,151],[122,121,126,125,128,131],[131,130,134,133,153,154],[129,128,133,132,135,138],[138,137,141,140,156,157],[136,135,140,139,142,144],[144,143,146,145,159,160],[0,44,43,12,66,72],[12,42,44,14,46,49],[42,0,14,43,52,51],[11,47,46,13,86,87],[13,45,47,12,43,49],[45,11,12,46,76,75],[5,50,49,14,53,54],[14,48,50,13,46,43],[48,5,13,49,85,84],[14,44,52,16,54,56],[44,0,16,51,59,58],[5,48,54,15,79,80],[15,53,48,14,51,56],[1,57,56,16,60,61],[16,55,57,15,54,51],[55,1,15,56,78,77],[16,52,59,18,61,63],[52,0,18,58,66,65],[1,55,61,17,107,108],[17,60,55,16,58,63],[7,64,63,18,67,68],[18,62,64,17,61,58],[62,7,17,63,106,105],[18,59,66,20,68,70],[59,0,20,65,42,72],[7,62,68,19,100,101],[19,67,62,18,65,70],[10,71,70,20,73,74],[20,69,71,19,68,65],[69,10,19,70,99,98],[20,66,42,12,74,75],[10,69,74,21,93,94],[21,73,69,20,72,75],[12,47,76,21,74,72],[47,11,21,75,92,91],[15,57,78,23,80,82],[57,1,23,77,107,161],[5,53,80,22,85,149],[22,79,53,15,77,82],[9,83,82,23,146,159],[23,81,83,22,80,77],[81,9,22,82,115,148],[13,50,85,25,87,89],[50,5,25,84,79,149],[11,45,87,24,92,152],[24,86,45,13,84,89],[4,90,89,25,120,147],[25,88,90,24,87,84],[88,4,24,89,123,151],[21,76,92,27,94,96],[76,11,27,91,86,152],[10,73,94,26,99,155],[26,93,73,21,91,96],[2,97,96,27,127,150],[27,95,97,26,94,91],[95,2,26,96,130,154],[19,71,99,29,101,103],[71,10,29,98,93,155],[7,67,101,28,106,158],[28,100,67,19,98,103],[6,104,103,29,134,153],[29,102,104,28,101,98],[102,6,28,103,137,157],[17,64,106,31,108,110],[64,7,31,105,100,158],[1,60,108,30,78,161],[30,107,60,17,105,110],[8,111,110,31,141,156],[31,109,111,30,108,105],[109,8,30,110,143,160],[3,114,113,32,136,142],[32,112,114,34,116,119],[112,3,34,113,122,121],[9,117,116,33,83,148],[33,115,117,32,113,119],[115,9,32,116,146,145],[4,120,119,34,123,124],[34,118,120,33,116,113],[118,4,33,119,88,147],[34,114,122,36,124,126],[114,3,36,121,129,128],[4,118,124,35,90,151],[35,123,118,34,121,126],[2,127,126,36,130,131],[36,125,127,35,124,121],[125,2,35,126,95,150],[36,122,129,38,131,133],[122,3,38,128,136,135],[2,125,131,37,97,154],[37,130,125,36,128,133],[6,134,133,38,137,138],[38,132,134,37,131,128],[132,6,37,133,102,153],[38,129,136,40,138,140],[129,3,40,135,112,142],[6,132,138,39,104,157],[39,137,132,38,135,140],[8,141,140,40,143,144],[40,139,141,39,138,135],[139,8,39,140,109,156],[40,136,112,32,144,145],[8,139,144,41,111,160],[41,143,139,40,142,145],[32,117,146,41,144,142],[117,9,41,145,81,159],[33,120,88,25,148,149],[22,83,115,33,147,149],[25,85,79,22,148,147],[35,127,95,27,151,152],[24,90,123,35,150,152],[27,92,86,24,151,150],[37,134,102,29,154,155],[26,97,130,37,153,155],[29,99,93,26,154,153],[39,141,109,31,157,158],[28,104,137,39,156,158],[31,106,100,28,157,156],[41,146,81,23,160,161],[30,111,143,41,159,161],[23,78,107,30,160,159]];

  // Exact counting on connected public clue components. Work is bounded per
  // decision. Never normalize a partial enumeration after the budget runs out.
  const binomial = (n,k) => {
    if(k<0||k>n) return 0;
    let r=1;
    for(let i=1;i<=Math.min(k,n-k);i++) r=r*(n-i+1)/i;
    return r;
  };
  function convolve(a,b){
    const out=Array(a.length+b.length-1).fill(0);
    for(let i=0;i<a.length;i++) if(a[i])
      for(let j=0;j<b.length;j++) out[i+j]+=a[i]*b[j];
    return out;
  }

  function posterior(cells,links,left,budget=75000){
    const groups=[],adj=cells.map(()=>[]), off=[];
    for(let i=0;i<cells.length;i++){
      if(cells[i]<0) continue;
      const ids=links[i].filter(k=>cells[k]===-1);
      const need=cells[i]-links[i].filter(k=>cells[k]===-2).length;
      if(need<0||need>ids.length) return null;
      if(!ids.length) continue;
      const row={ids,need,count:ids.length};
      for(const k of ids) adj[k].push(row);
    }
    const seen=new Set(), values=new Int8Array(cells.length).fill(-1);
    for(let start=0;start<cells.length;start++){
      if(cells[start]!==-1||seen.has(start)) continue;
      if(!adj[start].length){off.push(start);continue}
      const queue=[start], rows=new Set();
      seen.add(start);
      for(const id of queue) for(const row of adj[id]) if(!rows.has(row)){
        rows.add(row);
        for(const k of row.ids) if(!seen.has(k)){seen.add(k);queue.push(k);}
      }
      const total=Array(queue.length+1).fill(0), hits=queue.map(()=>total.slice());
      function visit(depth,mines){
        if(--budget<0||mines>left) return;
        if(depth===queue.length){
          total[mines]++;
          for(let i=0;i<queue.length;i++) hits[i][mines]+=values[queue[i]];
          return;
        }
        let chosen,priority=Infinity;
        for(const row of rows){
          if(!row.count) continue;
          const cost=(!row.need||row.need===row.count)?0:row.count;
          if(cost<priority){chosen=row;priority=cost;if(!cost) break}
        }
        let id=-1;
        for(const k of chosen.ids) if(values[k]<0&&(id<0||adj[k].length>adj[id].length)) id=k;
        for(let v=0;v<=1;v++){
          let valid=true;
          for(const r of adj[id]){
            r.need-=v;r.count--;
            if(r.need<0||r.need>r.count) valid=false;
          }
          values[id]=v;
          if(valid) visit(depth+1,mines+v);
          values[id]=-1;
          for(const r of adj[id]){r.need+=v;r.count++;}
          if(budget<0) break;
        }
      }
      visit(0,0);
      if(budget<0) return undefined;
      groups.push({queue,total,hits});
    }
    // Every assignment gets exactly as many completions as can be placed on
    // the remaining components and off-frontier unknown cells.
    const prefix=[[1]], suffix=[[1]];
    for(const g of groups)prefix.push(convolve(prefix.at(-1),g.total));
    for(const g of groups.slice().reverse())suffix.push(convolve(suffix.at(-1),g.total));
    const all=prefix.at(-1), p=new Float64Array(cells.length);
    const mass=all.reduce((s,n,k)=>s+n*binomial(off.length,left-k),0);
    if(!mass) return null;
    if(off.length){
      const risk=all.reduce((s,n,k)=>s+n*binomial(off.length-1,left-k-1),0)/mass;
      for(const id of off) p[id]=risk;
    }
    for(let j=0;j<groups.length;j++){
      const {queue,hits,total}=groups[j];
      const others=convolve(prefix[j],suffix[groups.length-1-j]);
      const weights=total.map((_,n)=>others.reduce((sum,w,k)=>sum+w*binomial(off.length,left-n-k),0));
      for(let i=0;i<queue.length;i++)p[queue[i]]=hits[i].reduce((sum,w,k)=>sum+w*weights[k],0)/mass;
    }
    return p;
  }

  const flat = Array.from({length:81},(_,i)=>Array.from({length:81},(_,k)=>k).filter(k=>
    k!==i && Math.abs(k%9-i%9)<=1 && Math.abs(Math.floor(k/9)-Math.floor(i/9))<=1));
  const baseline='W1D0000';
  const cache=new Map();
  async function solver(code,load){
    if(!/^W1D[HSC]{0,4}\d{4}$/.test(code)) throw Error('Invalid solver');
    if(!cache.has(code)) cache.set(code,await load(code));
    return cache.get(code).exports;
  }

  // Encode only publicly observable constraints. A flag is a claim by the player.
  function decide({memory,choose},{cells,links,mines},exact=true){
    const n=cells.length;
    if(!n||n>256||links.length!==n) throw Error('Invalid graph');
    const buf=new Int32Array(memory.buffer);
    buf.fill(0);
    let rows=0, unknown=0, flags=0, forced=false;
    for(let i=0;i<n;i++){
      const v=cells[i];
      if(v===-1){unknown++;continue;}
      if(v===-2){flags++;buf[i]=1;continue;}
      buf[i]=2;
      const ids=links[i].filter(k=>cells[k]===-1);
      const need=v-links[i].filter(k=>cells[k]===-2).length;
      if(need<0||need>ids.length||ids.length>8) return;
      if(!ids.length) continue;
      if(!need||need===ids.length)forced=true;
      buf.set([need,ids.length,...ids],256+10*rows++);
      const risk=Math.floor(1000*need/ids.length);
      for(const id of ids){
        const j=4096+4*id;
        buf[j+2]=buf[j]?Math.min(buf[j+2],risk):risk;
        buf[j+3]=Math.max(buf[j+3],risk);
        buf[j]++;buf[j+1]+=risk;
      }
    }
    if(!unknown||flags>mines||mines-flags>unknown) return;
    if(unknown===n) return n===81?'o40':'o0';
    if(exact&&n===162&&!forced){
      const risks=posterior(cells,links,mines-flags);
      if(risks===null) return;
      if(risks){
        for(let i=0;i<n;i++) if(cells[i]===-1){
          if(risks[i]===0) return 'o'+i;
          // Prefer tiles with a chance of opening space. A first-click mine
          // can be relocated to the first unprotected tile by the public rules.
          const danger=links[i].reduce((s,k)=>s+(cells[k]===-2?1:risks[k]),0);
          const cost=risks[i]+(i===1&&cells[0]>=0?0.12:0)-0.025*Math.exp(-danger);
          // Keep the probability in permille so synthesized degree weights
          // can break near-ties. Expose optimistic/pessimistic estimates of
          // the value of information to the generated risk aggregator.
          const risk=Math.round((cost+0.1)*1000);
          const j=4096+4*i, support=buf[j]||1;
          const spread=Math.round(45*Math.exp(-danger));
          buf.set([support,support*risk,risk-spread,risk+spread],j);
        }
      }
    }
    const out=choose(n,rows,Math.floor(1000*(mines-flags)/unknown));
    if(out>0&&cells[(out-1)%256]===-1) return (out>256?'f':'o')+((out-1)%256);
  }

  // Private board stays in the evaluator. Never pass it to a candidate.
  function episode(globe,seed,program,exact=true){
    const random=randomFor(seed), links=globe?sphere:flat, n=links.length, mines=globe?42:10;
    const cells=Array(n).fill(-1), start=globe?0:40;
    const ids=cells.map((_,i)=>i).filter(i=>globe||(i!==start&&!links[start].includes(i)));
    for(let i=ids.length-1;i>0;--i){
      const k=Math.floor(random()*(i+1));
      [ids[k],ids[i]]=[ids[i],ids[k]];
    }
    const bombs=new Set(ids.slice(0,mines));
    if(bombs.has(start)){
      bombs.add(cells.findIndex((_,i)=>!bombs.has(i)&&!links[start].includes(i)));
      bombs.delete(start);
    }
    let safe=0, cause=3;
    for(let turn=0;turn<n && safe<n-mines;turn++){
      const action=typeof program==='function'?program({links,cells,mines}):decide(program,{links,cells,mines},exact);
      if(!action) break;
      const id=+action.slice(1);
      if(action[0]==='f'){
        if(!bombs.has(id)){cause=2;break}
        cells[id]=-2;
      }else if(bombs.has(id)){
        cause=safe<(n-mines)/3?0:1;break;
      }else {
        const q=[id];
        while(q.length){
          const i=q.pop();
          if(cells[i]!==-1) continue;
          cells[i]=links[i].filter(k=>bombs.has(k)).length;
          safe++;
          if(!cells[i]) q.push(...links[i]);
        }
      }
    }
    const won=Number(safe===n-mines);
    return {row:[safe+won*n,safe,won],cause,loss:won?0:n-mines-safe};
  }
  const sum=rows=>rows.reduce((s,r)=>s+r[0],0);

  // Rewrite the search tree, including conditional branches, using the dominant
  // failure of the preceding generation. Never read the validation set here.
  function mutate(parent,cause,random){
    const roll=n=>Math.floor(random()*n);
    const ops=parent.slice(3,-4).split(''), args=parent.slice(-4).split('').map(Number);
    const branch=cause===2?'H':cause===3?'S':roll(2)?'HS':'SH';
    if(ops.length&&roll(3)===0) ops.splice(roll(ops.length),1);
    ops.splice(roll(ops.length+1),0,...(roll(4)?branch:'C'+branch));
    if(cause<2) args[1]=roll(10);
    else args[0]=Math.min(9,args[0]+2);
    args[roll(4)]=roll(10);
    return 'W1D'+ops.slice(0,4).join('').replace(/C+$/,'')+args.join('');
  }
  async function mineWorker(data,load,progress=()=>{}){
    const {game,token,state,round,previous='',proposals=[],transfer}=data;
    if(!round){
      const program=data.code||baseline;
      const move=decide(await solver(program,load),state);
      return {token,program,moves:move?[move]:[]};
    }
    const globe=game==='globe-v1', seed=round*1009+(globe?19000013:10007);
    const random=randomFor(seed);
    const train=async code=>{
      const p=await solver(code,load), failures=[0,0,0,0];
      let score=0;
      for(let i=0;i<(globe?32:12);i++){
        const e=episode(globe,seed+i,p);
        score+=e.row[0]+(globe?4000*e.row[2]:0); failures[e.cause]+=e.loss;
      }
      const amount=Math.max(...failures);
      return {code,score,cause:failures.indexOf(amount),amount};
    };
    const original=previous||baseline;
    const initial=await train(original), history=[], seen=new Set([original]);
    const donor=transfer&&transfer!==original&&!proposals.length?transfer:undefined;
    let champion;
    for(let step=1;step<=3;step++){
      const batch=step===1?(proposals.length?[...proposals]:donor?[donor]:[]):[];
      batch.forEach(c=>seen.add(c));
      const parent=champion||initial;
      for(let tries=0;!(step===1&&proposals.length)&&batch.length<4;tries++){
        if(tries>500) throw Error('Search grammar exhausted');
        const code=mutate(step===1&&donor&&batch.length<3?donor:parent.code,parent.cause,random);
        if(!seen.has(code)){batch.push(code);seen.add(code);}
      }
      let best;
      for(const code of batch){
        const r=await train(code);
        if(!best||r.score>best.score) best=r;
      }
      history.push(best);
      if(!champion||best.score>champion.score) champion=best;
      progress({step,score:best.score});
    }
    const validate=async code=>{
      const p=await solver(code,load);
      return Array.from({length:6},(_,i)=>episode(globe,seed+101+i,p).row);
    };
    const {code,score}=champion;
    const old=await validate(original), next=await validate(code), repeat=await validate(code);
    // Compact paired holdout. Freeze the winner before any of these games.
    // Keep every win bit for replay checks, not just the final totals.
    const audit=async code=>{
      const p=await solver(code,load), words=Array(8).fill(0);
      for(let i=0;i<256;i++){
        const win=episode(true,seed+300+i,p).row[2];
        words[i>>5]=(words[i>>5]|(win<<(i&31)))>>>0;
      }
      return words;
    };
    const cohort=globe?[await audit(original),await audit(code),await audit(code)]:undefined;
    return {game,round,previous,code,score,initial:initial.score,candidates:(proposals.length||4)+8,
      before:sum(old),after:sum(next),replay:sum(repeat),
      evolution:{history,cohort,seeds:proposals,old,new:next,repeat,...(donor?{transfer:donor}:{})}};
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

  // This adapter owns legality, random draws and scoring. No JS, seeds or
  // hidden board data cross the interface. Lab and live share the same calls.

  function call(code,input) {
    const r = new XMLHttpRequest();
    r.open('POST','https://arcade.localhost/rust/'+code,false);
    r.send(JSON.stringify(input));
    if(r.status!==200) throw Error('Rust runtime unavailable');
    const out=JSON.parse(r.responseText);
    if(!Array.isArray(out)) throw Error(out.error);
    return out;
  }
  function one(code,input,n) {
    const out=call(code,input);
    if(out.length!==1||out[0]<0||out[0]>=n)
      throw Error('Expected one index in [0,'+n+'), got '+out.slice(0,4));
    return out[0];
  }
  function clearMine(code,{cells,links,mines}) {
    const n=cells.length;
    if(!cells.includes(-1)) return;
    if(cells.every(x=>x===-1)) return n===81?'o40':'o0';
    const input=[n,mines,...cells];
    for(const near of links)input.push(near.length,...near);
    const k=one(code,input,2*n);
    if(cells[k%n]!==-1)throw Error('Mine move targets a known cell '+k%n);
    return (k>=n?'f':'o')+k%n;
  }
  function puzzle(api,code,{grid}) {
    const board=grid.map(r=>r.slice());
    const result=call(code,board.flat());
    const moves=[];
    for(const k of result) {
      const i=Math.floor(k/10),r=Math.floor(i/9),c=i%9,d=k%10;
      if(i<0||i>=81||!d||!api.allows(board,r,c,d))throw Error('Illegal Sudoku move '+k+' after '+moves.length+' moves');
      board[r][c]=d;
      moves.push(''+r+c+d);
    }
    if(board.flat().some(x=>!x))throw Error('Incomplete Sudoku, empty cells '+board.flat().filter(x=>!x).length);
    return moves;
  }
  function pick(api,code,state) {
    const options=api.actions(state);
    if(!options.length)return;
    const input=[options.length];
    if(api.rules.id==='gems-v1'){
      for(const c of state.grid.flat())input.push(c.color??-1,['normal','bomb','rainbow','super-bomb'].indexOf(c.special));
      for(const e of options)input.push(...Array.from(e.action,Number),e.plan.clear.size,e.plan.spawns?.length??0,+e.special);
    }else {
      input.push('IJLOSTZ'.indexOf(state.current.kind),'IJLOSTZ'.indexOf(state.next));
      for(const e of options)input.push(e.lines,e.score,+e.lost,e.landing,...e.grid.flat().map(x=>+(x!==null)));
    }
    return options[one(code,input,options.length)];
  }
  function slide(api,code,state) {
    const moves=api.rules.actions.filter(a=>api.preview(state,a));
    if(!moves.length)return;
    const input=[state.grid[0].length,state.grid.length,...state.grid.flat(),...api.rules.actions.map(a=>+moves.includes(a))];
    const index=one(code,input,4), action=api.rules.actions[index];
    if(!moves.includes(action))throw Error('Illegal direction '+index+' on '+input.join(','));
    return action;
  }
  function push(api,code,state) {
    const model=api.bind(state);
    let p=model.unpack(state);
    const result=call(code,[state.grid[0].length,state.grid.length,state.actor,...state.grid.flat(),...state.goals]);
    const moves=[];
    for(const k of result){
      const action=api.rules.actions[k];
      p=model.preview(p,action);
      if(!p)throw Error('Blocked push at step '+moves.length);
      moves.push(action);
      if(model.won(p))return moves;
    }
    // An unsolved level has zero utility; don't enqueue an endless partial path.
    return [];
  }
  function rustMove({game,state,token,code},api){
    let moves;
    if(game==='merge-v1') moves=[slide(api,code,state)];
    else if(game==='crate-v1')moves=push(api,code,state);
    else if(game==='sudoku-v1')moves=puzzle(games.get(game),code,state);
    else if(games.has(game))moves=[pick(games.get(game),code,state)?.action];
    else moves=[clearMine(code,state)];
    return {token,program:code,moves:moves.filter(Boolean)};
  }

  function compare2048(api,seed,code){
    const random=randomFor(seed), p=code.startsWith('R')?null:compile(code);
    let state=api.start(random),points=0,steps=0;
    for(;steps<136&&!api.won(state);steps++){
      const a=p?bestAction(api,state,p):slide(api,code,state);
      if(!a)break;
      const edge=api.preview(state,a);
      state=api.spawn(edge.state,random);
      points+=edge.gain;
    }
    const peak=Math.max(...state.grid.flat());
    return {metrics:[points+peak*3,peak,+api.won(state)],faults:[136-steps,peak,points,0]};
  }
  function rustTrial({game,previous='',round,rust,levels},port){
    const api=port||games.get(game),globe=game==='globe-v1';
    let base=previous||defaults[game]||'W1D0000';
    if(!previous&&port){
      const preview=trial(api,{game,round:1},levels);
      base=accepted(preview)?preview.code:'P1Ga';
    }
    function run(code,i,validation){
      const isRust=code.startsWith('R'), seed=round*1009+i+(validation?101:0);
      if(game==='merge-v1') return compare2048(api,seed,code);
      if(game==='crate-v1'){
        const state=api.start(levels[2*i+Number(validation)].map);
        const moves=isRust?push(api,code,state):route(api,state,compile(code),30000).moves;
        const won=Number(moves.length>0);
        return {metrics:[won?10000-moves.length:0,won,won],faults:[1-won,moves.length,0,0]};
      }
      if(game==='sudoku-v1'){
        const state=api.start(randomFor(seed));
        const won=Number(isRust?puzzle(api,code,state).length>0:solve(state,program(code),3200).solved);
        return {metrics:[won,won,won],faults:[1-won,0,0,0]};
      }
      if(api){
        const p=isRust?{pick:state=>pick(api,code,state)}:program(code);
        return play(api,{start:api.start(randomFor(seed)),seed},p,true);
      }
      const p=isRust?s=>clearMine(code,s):self.petCompile(code);
      const e=episode(globe,seed+(globe?19000013:10007),p);
      return {metrics:e.row,faults:[0,1,2,3].map(k=>k===e.cause?e.loss:0)};
    }
    const batch=(code,n,validation)=>Array.from({length:n},(_,i)=>run(code,i,validation));
    const trainN=globe?32:10, testN=globe?262:10;
    const train=[base,rust].map(c=>batch(c,trainN,false));
    const test=[base,rust,rust].map(c=>batch(c,testN,true).map(r=>r.metrics));
    const preserved=(a,b)=>game==='merge-v1'?a.every((r,i)=>r[2]<=b[i][2]):safe(a,b);
    const wins=rows=>rows.reduce((n,r)=>n+r[2],0);
    const n=globe?6:10;
    const targets=test.map(rows=>rows.slice(0,n));
    const primary=rows=>rows.reduce((s,r)=>s+r[1],0);
    const audit=globe?test.map(rows=>wins(rows.slice(6))):undefined;
    const retained=preserved(targets[0],targets[1]);
    const reason=JSON.stringify(test[1])!==JSON.stringify(test[2])?'重放指标不一致'
      :targets[0].some((r,i)=>r[2]>targets[1][i][2])?'丢失原有胜局或提前结束'
      :!retained?'关键指标下降 '+primary(targets[0])+' → '+primary(targets[1])
      :globe&&audit[1]<=audit[0]?'256局复核通过数未提高 '+audit[0]+' → '+audit[1]
      :game==='crate-v1'&&!preserved(...train.map(rows=>rows.map(r=>r.metrics)))?'丢失已解关卡':'';
    const good=!reason;
    const faults=train[1].reduce((a,r)=>a.map((x,i)=>x+r.faults[i]),[0,0,0,0]);
    return {game,previous,round,code:rust,safe:good,reason,faults,audit,
      train:train.map(rows=>rows.map(r=>r.metrics[0]+(globe?4000*r.metrics[2]:0))),
      test:test.map(rows=>rows.map(r=>r[0]))};
  }

  const catalog = new Map([port$4, port$3].map((api) => [api.rules.id, api]));
  let sessionCode;
  self.onmessage = async ({ data }) => {
    try {
      if (data.rust) {
        enablePlugins();
        return self.postMessage(rustTrial(data, catalog.get(data.game)));
      }
      if (data.code?.startsWith('R'))
        return self.postMessage(rustMove(data, catalog.get(data.game)));
      if (['mine-v1','globe-v1'].includes(data.game)) {
        const load = async code => {
          const r = await fetch('https://arcade.localhost/solver/' + code + '.wasm');
          if (!r.ok) throw Error('Missing solver');
          return (await WebAssembly.instantiate(await r.arrayBuffer())).instance;
        };
        return self.postMessage(await mineWorker(data, load, progress => self.postMessage({progress})));
      }
      if((data.native||data.code)&&!self.petCompile) enablePlugins();
      if (games.has(data.game)) {
        if (data.round) return self.postMessage(evolve(data, (progress) => self.postMessage({ progress })));
        return self.postMessage({ token: data.token, ...decide$1(data) });
      }
      const api = catalog.get(data.game);
      if (!api) throw Error('unknown rules');
      if (data.round) return self.postMessage(trial(api, data, data.levels));
      const { state, token, style, code } = data;
      if (!code && !sessionCode) {
        const t = trial(api, { game: data.game, round: 1 }, data.levels);
        sessionCode = accepted(t) ? t.code : 'P1Ga';
      }
      const program = compile(code || sessionCode);
      const moves = api.rules.random
        ? [bestAction(api, state, program, style)].filter(Boolean)
        : route(api, state, program, 30000, style).moves;
      self.postMessage({ token, moves, program: program.code });
    } catch (e) {
      self.postMessage({ token: data.token, error: String(e) });
    }
  };

})();
