import assert from 'node:assert/strict';
import { games, defaults, program, solve, decide } from './search.mjs';
import { randomFor } from './program.mjs';
import { evolve, evaluate, safe } from './evolve.mjs';
import examples from './design-fixture.json' with { type: 'json' };

assert.equal(program('P2BaQbRc1TA').score([3, 2, 4]), 4);
for (const s of ['P2BaQbRf1T', 'P1Ga', 'P2G1', 'P2La?', 'P2Gaa', 'P2BR', 'P2G' + 'a' + 'Q'.repeat(48)])
  assert.throws(() => program(s));
assert.equal(
  safe(
    [
      [1, 1, 1],
      [1, 1, 0],
    ],
    [
      [2, 2, 0],
      [2, 2, 1],
    ]
  ),
  false
);
assert.equal(safe([[1, 10, 1]], [[2, 8, 1]]), false);
assert.throws(() => evolve({ game: 'gems-v1', round: 1, proposals: ['P2La', 'P2La'] }));
assert.throws(() => evolve({ game: 'gems-v1', round: 1, proposals: ['P2La', 'P2Galert()'] }));
const accepted = (t) =>
  t.score >= t.initial &&
  t.after > t.before &&
  t.replay === t.after &&
  safe(t.evolution.old, t.evolution.new);
for (const [game, api] of games) {
  let previous = '';
  const job = { game, round: 1 };
  const first = evolve(job);
  assert.deepEqual(evolve(job), first);
  assert.ok(accepted(first));
  const seeded = evolve({ ...job, proposals: examples[game] });
  assert.ok(examples[game].includes(seeded.evolution.history[0].code));
  assert.deepEqual(seeded.evolution.new, seeded.evolution.repeat);
  for (let round = 1; round <= 3; round++) {
    const report = round === 1 ? first : evolve({ game, round, previous });
    assert.equal(report.candidates, 12);
    assert.equal(report.evolution.history.length, 3);
    assert.equal(report.score, Math.max(...report.evolution.history.map((h) => h.score)));
    assert.deepEqual(report.evolution.new, report.evolution.repeat);
    if (accepted(report)) previous = report.code;
    console.log(JSON.stringify({ game, round, active: previous, accepted: accepted(report), report }));
  }
  const fresh = Array.from({ length: 24 }, (_, i) => ({
    start: api.start(randomFor(83000 + i)),
    seed: 83000 + i,
  }));
  const copy = structuredClone(fresh);
  const runs = [];
  for (const code of new Set([defaults[game], first.code, previous])) {
    const trial = evaluate(api, fresh, code, true);
    const sum = (i) => trial.metrics.reduce((s, m) => s + m[i], 0);
    const run = { code, utility: trial.score, objective: sum(1), completed: sum(2) };
    let visits = 0,
      backtracks = 0;
    for (const { start: state } of fresh) {
      const { moves } = decide({ game, state, code, style: 'guard' });
      if (game === 'sudoku-v1') {
        const stats = solve(state, program(code));
        assert.equal(stats.solved, moves.length > 0);
        const grid = structuredClone(state.grid);
        for (const action of moves) {
          const [r, c, n] = [...action].map(Number);
          assert.ok(api.allows(grid, r, c, n));
          grid[r][c] = n;
        }
        if (stats.solved) assert.ok(grid.flat().every(Boolean));
        visits += stats.nodes;
        backtracks += stats.backs;
      } else assert.ok(api.actions(state).some((m) => m.action === moves[0]));
    }
    if (game === 'sudoku-v1') Object.assign(run, { visits, backtracks });
    runs.push(run);
  }
  assert.deepEqual(fresh, copy);
  console.log(JSON.stringify({ game, unseen: fresh.length, runs }));
}
