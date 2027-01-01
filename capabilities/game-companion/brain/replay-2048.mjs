// Offline evaluation of an already validated response. No model requests.
import { readFileSync } from 'node:fs';
import { port } from '../../../../Games/games/2048/rules/port.mjs';
import { compile } from './program.mjs';
import { trial, episode, accepted } from './lab.mjs';
const proposals = JSON.parse(readFileSync(new URL('../evidence/planner/live-2048.json', import.meta.url)));
const job = { game: port.rules.id, round: 1 };
const local = trial(port, job);
const result = trial(port, { ...job, proposals });
console.log(JSON.stringify({ result, accepted: accepted(result) }));
// The extra 20 games do not affect the selection or the install decision.
for (const code of [local.code, result.code]) {
  const program = compile(code);
  const runs = Array.from({ length: 20 }, (_, i) => episode(port, program, i + 7000, undefined, 2200));
  const mean = (key) => Math.round(runs.reduce((sum, run) => sum + run[key], 0) / runs.length);
  console.log(JSON.stringify({ code, wins: runs.filter((r) => r.won).length,
    meanSteps: mean('steps'), meanPoints: mean('points'), runs }));
}
