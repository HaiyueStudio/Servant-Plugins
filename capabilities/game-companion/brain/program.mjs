// A total, loop-free scoring language. No strings, callbacks, eval or model access to the worker.
export function compile(code) {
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
export function randomFor(seed) {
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

export function bestAction(api, state, program, style = 'guard') {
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
export function route(api, view, program, budget = 30000, style = 'guard') {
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
