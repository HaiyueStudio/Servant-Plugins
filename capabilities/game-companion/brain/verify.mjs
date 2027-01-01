import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { port as merge } from '../../../../Games/games/2048/rules/port.mjs';
import { port as crate } from '../../../../Games/games/sokoban-3d/rules/port.mjs';
import { trial, episode, accepted } from './lab.mjs';
import designs from './design-fixture.json' with { type: 'json' };
import { compile, route, bestAction } from './program.mjs';

const levels = JSON.parse(
  readFileSync(new URL('../../../../Games/games/sokoban-3d/levels.json', import.meta.url)),
).levels;
for (const text of ['P1L', 'P1Gaa', 'P1G0', 'P1Xb', 'P1GaA', 'P1Lalert(1)', 'P1G' + 'abA'.repeat(30)])
  assert.throws(() => compile(text));
assert.equal(compile('P1Gab2MA').score([1, 4]), 9);
assert.equal(
  bestAction(
    merge,
    {
      grid: [
        [2, 2],
        [8, 16],
      ],
    },
    compile('P1Ga'),
  ),
  'left',
);
const example = structuredClone(crate.rules.example);
assert.deepEqual(route(crate, example, compile('P1Ga')).moves, ['right']);
assert.deepEqual(example, crate.rules.example);
assert.deepEqual(route(crate, example, compile('P1Ga'), 0).moves, []);
for (const api of [merge, crate]) {
  const job = { game: api.rules.id, round: 1, previous: '' };
  const t = trial(api, job, levels);
  assert.equal(t.candidates, 12);
  assert.equal(t.after, t.replay);
  assert.ok(accepted(t));
  const proposals = designs[job.game];
  const mock = trial(api, { ...job, proposals }, levels);
  assert.ok(proposals.includes(mock.code));
  assert.equal(mock.candidates, proposals.length);
  assert.equal(accepted(mock), false);
  if (api === crate) {
    assert.ok(mock.after > mock.before);
    assert.equal(mock.coverage[0] & ~mock.coverage[1], 1 << 4);
  }
  assert.throws(() => trial(api, { ...job, proposals: ['P1Gfoo()'] }, levels));
  console.log(JSON.stringify({ trial: t, offlineFixture: mock }));
  for (const code of ['P1Ga', t.code, mock.code]) {
    const p = compile(code);
    const runs = [];
    if (api.rules.random) {
      for (let seed = 7000; seed < 7020; seed++) runs.push(episode(api, p, seed, levels, 2200));
      const mean = (k) => Math.round(runs.reduce((s, r) => s + r[k], 0) / runs.length);
      console.log(
        JSON.stringify({
          game: job.game,
          code,
          count: runs.length,
          wins: runs.filter((r) => r.won).length,
          meanPoints: mean('points'),
          meanSteps: mean('steps'),
          meanPeak: mean('peak'),
        }),
      );
    } else {
      for (let i = 0; i < levels.length; i++) {
        const view = api.start(levels[i].map);
        const model = api.bind(view);
        const before = structuredClone(view);
        const solution = route(api, view, p, 30000);
        assert.deepEqual(view, before);
        let state = model.unpack(view);
        for (const a of solution.moves) {
          state = model.preview(state, a);
          assert.ok(state);
        }
        if (solution.moves.length) assert.ok(model.won(state));
        runs.push(solution.moves.length);
      }
      console.log(
        JSON.stringify({
          game: job.game,
          code,
          count: runs.length,
          solved: runs.filter(Boolean).length,
          freshSolved: runs.slice(20).filter(Boolean).length,
          steps: runs,
        }),
      );
    }
  }
}
