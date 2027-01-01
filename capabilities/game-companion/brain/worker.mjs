import { port as merge } from '../../../../Games/games/2048/rules/port.mjs';
import { port as crate } from '../../../../Games/games/sokoban-3d/rules/port.mjs';
import { compile, route, bestAction } from './program.mjs';
import { trial, accepted } from './lab.mjs';
import { games, decide } from './search.mjs';
import { evolve } from './evolve.mjs';
const catalog = new Map([merge, crate].map((api) => [api.rules.id, api]));

import { mineWorker } from './mines.mjs';
import {enablePlugins} from '../../../../Games/games/shared/companion/native.mjs';
import { rustMove, rustTrial } from './rust.mjs';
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
      return self.postMessage({ token: data.token, ...decide(data) });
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
