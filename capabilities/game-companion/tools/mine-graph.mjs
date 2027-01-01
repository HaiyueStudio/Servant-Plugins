import {execFileSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'
import {writeFileSync} from 'node:fs'
const result=execFileSync(process.execPath,[fileURLToPath(new URL('../../../../Games/scripts/mine-graph.mjs',import.meta.url))],{encoding:'utf8'})
writeFileSync(new URL('../brain/globe.json',import.meta.url),JSON.stringify(JSON.parse(result))+'\n')
