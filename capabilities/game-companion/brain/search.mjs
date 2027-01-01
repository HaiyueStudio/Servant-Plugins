import { port as sudoku } from '../../../../Games/games/sudoku/rules/port.mjs';
import { port as gems } from '../../../../Games/games/match-3/rules/port.mjs';
import { port as blocks } from '../../../../Games/games/tetris/rules/port.mjs';
import { compile, randomFor } from './program.mjs';

export const games = new Map([sudoku, gems, blocks].map((api) => [api.rules.id, api]));
export const defaults = { 'sudoku-v1': 'P2La', 'gems-v1': 'P2Ga', 'blocks-v1': 'P2Ga4Mc3MSbSdS' };
export function program(code) {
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
export function solve(state, p, limit = 3200, press = false) {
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
export function exchange(state, p, press = false) {
  const ranked = gems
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
      const sample = gems.settle(entry.move, randomFor(13579 + i * 17));
      let value = gemRank(entry.move, p, press, sample);
      if (p.mode === 'B') {
        let future = -Infinity;
        for (const next of gems.actions(sample.next)) future = Math.max(future, gemRank(next, p, press));
        if (Number.isFinite(future)) value=p.combine(value,future,0.6);
      }
      total += value;
    }
    entry.value = total / count;
  }

  return finalists.sort((a, b) => b.value - a.value)[0]?.move;
}

export function skyline(edge) {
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
export function placement(state, p, press = false) {
  const rank = (edge) => p.score(skyline(edge)) + (press ? edge.score * 5 : 0);
  const options = blocks.actions(state);
  const ranked = options
    .filter((e) => !e.lost)
    .map((move) => ({ move, value: rank(move) }))
    .sort((a, b) => b.value - a.value);
  if (!ranked.length) return options[0];
  if (p.mode === 'G') return ranked[0].move;
  const beam=ranked.filter((_,i)=>p.expand(i,ranked.length,p.mode==='L'?4:ranked.length));
  for (const item of beam) {
    const next = { grid: item.move.grid, current: blocks.spawn(state.next) };
    let best = -Infinity;
    for (const e of blocks.actions(next)) best = Math.max(best, rank(e));
    item.value=p.combine(item.value,best,0.75);
  }
  return beam.sort((a, b) => b.value - a.value)[0].move;
}
export function decide({ game, state, code, style }) {
  const p = program(code || defaults[game]),
    press = style === 'press';
  if (game === sudoku.rules.id) return { moves: solve(state, p, 3200, press).moves, program: p.code };
  const edge = game === gems.rules.id ? exchange(state, p, press) : placement(state, p, press);
  return { moves: edge ? [edge.action] : [], program: p.code };
}
