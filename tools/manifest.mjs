import {manifest} from '../packages/plugin-sdk/index.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
const json = p => JSON.parse(readFileSync(p,'utf8'));
const [, , input, out] = process.argv;
writeFileSync(out, JSON.stringify(manifest(json('package.json'),json(input)), null, 2)+'\n');
