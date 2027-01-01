// Compile a data-only provider plus optional child bindings without repacking legacy art.
import {readFileSync,writeFileSync,mkdirSync,readdirSync} from 'node:fs';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
import {validate} from '../../tools/validate.mjs';
const here=dirname(fileURLToPath(import.meta.url));
const read=f=>JSON.parse(readFileSync(f));
const provider=read(join(here,'provider.json'));
const pkg=read(join(here,'package.json'));
const avatars=resolve(here,'../../avatars');
const dist=resolve(here,'../../dist/appearance');
const output=new Map();
assert.equal(pkg.version,provider.version);
assert.equal(provider.api,1);
assert.equal(provider.id,'servant.hya');
function rates(r,clips){
    for(const [key,value] of Object.entries(r)){
        assert(Object.hasOwn(clips,key)&&!['idle','wave'].includes(key),key);
        assert(Number.isFinite(value)&&value>=.6&&value<=1.5);
    }
}
output.set('provider-'+provider.id+'.json',provider);
for(const folder of readdirSync(avatars)){
    const base=join(avatars,folder);
    const spec=read(join(base,'package.json')).servant;
    if(!spec.appearance||spec.appearance.provider!==provider.id)continue;
    const {id,version}=validate(base);
    const {profile,clips}=read(join(base,'content/avatar.json'));
    const {api,rates:overrides}=spec.appearance;
    assert(api===provider.api&&profile===provider.profile);
    rates(provider.rates,clips);
    rates(overrides,clips);
    output.set('pack-'+id+'.json',{asset:id,version,provider:provider.id,api,rates:overrides});
}
for(const id of ['haiyue.whale','haiyue.maple'])assert(output.has('pack-'+id+'.json'));
if(!process.argv.includes('--check')){
    mkdirSync(dist,{recursive:true});
    for(const [key,value] of output)writeFileSync(join(dist,key),JSON.stringify(value,null,2)+'\n');
}
console.log('PASS',provider.id,provider.version,...output.keys());
