import {DatabaseSync} from 'node:sqlite';
import {join} from 'node:path';
import {mkdirSync} from 'node:fs';
import assert from 'node:assert/strict';

const home = process.argv[2];
const seed = process.argv[3] === 'seed';
assert.match(home, /release-qa-[a-f0-9]{32}[\\/]profile[\\/]HaiyuePet$/);
if (['future','resetVersion'].includes(process.argv[3])) {
  const db=new DatabaseSync(join(home,'memory.sqlite3'));
  try {
    db.exec(process.argv[3]==='future' ? 'PRAGMA user_version=999' : 'PRAGMA user_version=0');
  } finally { db.close(); }
}
const policies=join(home,'ArcadePolicies');
if(seed)mkdirSync(policies,{recursive:true});
const db=new DatabaseSync(join(policies,'strategies.sqlite3'));
try{
  if(seed)db.exec(`CREATE TABLE IF NOT EXISTS trials(
         game TEXT NOT NULL, rev INTEGER NOT NULL, code TEXT NOT NULL, stamp TEXT NOT NULL,
         accepted INTEGER NOT NULL, active INTEGER NOT NULL, baseline INTEGER NOT NULL, result INTEGER NOT NULL,
         PRIMARY KEY(game,rev));
         INSERT INTO trials VALUES('path-v1',1,'0112232','rejected',0,0,101,99);`);
  if(process.argv[3]==='policyFuture')db.exec('PRAGMA user_version=999');
  if(process.argv[3]==='policyReset')db.exec('PRAGMA user_version=0');
  assert.equal(db.prepare("SELECT result FROM trials WHERE game='path-v1' AND rev=1").get().result,99);
  assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check,'ok');
}finally{db.close();}
for (const [name, update, query, result] of [
  ['memory', "INSERT INTO note(scope,kind,body,stamp) VALUES('whale','偏好','fixture',unixepoch()); INSERT INTO settings VALUES('whale',1);",
   "SELECT body FROM note JOIN settings USING(scope) WHERE scope='whale' AND enabled=1", 'fixture'],
  ['activity',"UPDATE options SET quiet=1 WHERE role='whale';","SELECT quiet FROM options WHERE role='whale'",1],
  ['outfits',"UPDATE prefs SET reduce=1;","SELECT reduce FROM prefs WHERE id=1",1],
]) {
  const db=new DatabaseSync(join(home,name+'.sqlite3'),{readOnly:!seed});
  try {
    if(seed) db.exec(update);
    assert.equal(Object.values(db.prepare(query).get())[0],result);
    assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check,'ok');
  } finally { db.close(); }
}
console.log('profile=ok memory+preferences+quiet+strategies');
