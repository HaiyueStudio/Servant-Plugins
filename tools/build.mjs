import {spawnSync} from 'node:child_process';
import {resolve} from 'node:path';
function run(command,args) {
  const r = spawnSync(command,args,{stdio:'inherit'});
  if (r.status !== 0) process.exit(r.status ?? 1);
}
// Build pinned native targets once before parallel packaging.
run('pwsh',['-NoProfile','-File','capabilities/game-companion/tools/build.ps1']);
process.env.SERVANT_PREBUILT = '1';
run(process.execPath,[resolve('node_modules/lerna/dist/cli.js'),'run','build']);
