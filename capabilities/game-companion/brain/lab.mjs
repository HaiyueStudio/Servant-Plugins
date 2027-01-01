import { compile, randomFor, route, bestAction } from './program.mjs';

export function candidates(round, previous, proposals = []) {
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

export function episode(api, program, seed, levels, limit = 160) {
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

export function accepted(t) {
  return t.score >= t.initial && t.after > t.before && t.after === t.replay &&
    (t.game !== 'crate-v1' || (t.coverage && (t.coverage[0] & ~t.coverage[1]) === 0));
}

// Blind comparison. Holdout data is touched only after selection freezes.
export function trial(api, { game, round, previous = '', proposals = [],transfer }, levels) {
  if (game !== api.rules.id || !Number.isSafeInteger(round) || round < 1) throw Error('wrong contract');
  const pool = candidates(round, previous, proposals);
  if(transfer&&!proposals.length&&!pool.includes(transfer)&&transfer!==previous)pool[pool.length-1]=transfer;
  const run = (code, holdout) => {
    const p = compile(code || 'P1Ga');
    let sum = 0;
    for (let i = 0; i < 10; i++) {
      const seed = api.rules.random ? round * 1009 + i + (holdout ? 10 : 0) : i * 2 + Number(holdout);
      sum += episode(api, p, seed, levels, api.rules.random ? 136 : 1000).score;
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
      if (episode(api, p, i, levels, 30000).won) mask |= 1 << i;
    }
    return mask;
  });
  return { game, round, previous, code, candidates: pool.length, initial, score, before, after, replay, coverage };
}
