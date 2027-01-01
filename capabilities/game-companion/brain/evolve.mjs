// A bounded offline experiment. Training feedback never reads validation seeds.
import { randomFor } from './program.mjs';
import { games, defaults, program, solve, exchange, placement, skyline } from './search.mjs';

function sample(api, seed) {
  const random = randomFor(seed);
  return { start: api.start(random), seed };
}
export function play(api, sample, p, full = false) {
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
export function evaluate(api, samples, code, full = false) {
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
export function safe(old, next) {
  return old.every((r, i) => next[i][2] >= r[2]) && next.reduce((s, r, i) => s + r[1] - old[i][1], 0) >= 0;
}
export function evolve({ game, round, previous = '', proposals = [],transfer }, progress = () => {}) {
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
