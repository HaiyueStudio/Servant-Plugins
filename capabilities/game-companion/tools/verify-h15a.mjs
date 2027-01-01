// Link the migration receipts to the original decisions and the specific release.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const receipt=name=>JSON.parse(read('evidence/'+name+'.json'));
const pins=new Map(read('src/kit-pins.txt').trim().split(/\r?\n/).map(line=>line.split(/\s+/).slice(0,2)));
const weights=notice=>JSON.parse(notice.match(/策略 (\[[^\]]+\])/)[1]);
for(const name of ['H14-arena','H14-cube','H15-arena','H15-cube','H15-paper']){
  const record=receipt('h15a/'+name);
  const original=receipt(name.toLowerCase());
  const versions=original.versions??[original.initial,original.upgrade];
  const version=versions.find(x=>x.digest===record.digest);
  assert.ok(version);
  assert.equal(version.id,record.id);
  assert.equal(record.before[1],version.version);
  assert.deepEqual(weights(record.play),version.score.program.weights);
  const ticket=record.ticket;
  if(ticket){
    assert.equal(ticket.development.kind,'runtime');
    assert.equal(ticket.prior,version.digest);
    assert.equal(ticket.development.from,record.before[0]);
    assert.notEqual(record.after[0],record.before[0]);
    assert.equal(record.after[0],pins.get(record.id));
    assert.equal(ticket.development.to,record.after[0]);
    assert.equal(record.after[1],record.before[1]);
    assert.deepEqual(ticket.score.program,version.score.program);
    assert.equal(ticket.score.tried,0);
    assert.deepEqual(weights(record.upgraded),version.score.program.weights);
    if(record.learned){
      assert.equal(record.learned[0],record.after[0]);
      assert.equal(record.learned[1],record.evidence.version);
      assert.equal(record.evidence.prior,ticket.digest);
      assert.equal(record.evidence.score.passed,true);
      assert.equal(record.evidence.development.calibration.teamVersion,2);
      assert.ok(record.evidence.score.held_after>record.evidence.score.held_before);
      assert.deepEqual(weights(record.newPlay),record.evidence.score.program.weights);
      assert.equal(record.rollback,ticket.digest);
    }else{
      assert.deepEqual(weights(record.rollback),version.score.program.weights);
    }
  }else{
    assert.equal(record.before[0],pins.get(record.id));
    const prev=versions.find(x=>x.digest===version.prior);
    assert.deepEqual(weights(record.rollback),prev.score.program.weights);
  }
  console.log('PASS',name,record.id,version.version,'→',ticket?.version??'previous strategy',record.learned?.[1]??'');
}
const journey=receipt('h15a/arena'),retained=receipt('h15a/retention');
assert.equal(retained.active,journey.upgrade.digest);
assert.equal(retained.refused.length,2);
assert.ok(retained.result.includes('3/3'));
assert.ok(retained.result.includes(pins.get('local.arena').slice(0,12)));
assert.deepEqual(weights(journey.other),journey.initial.score.program.weights);
assert.deepEqual(weights(journey.games.at(-1)),journey.upgrade.score.program.weights);
const team=journey.upgrade.development.calibration.team;
for(const seed of [2205,87400,922921,2033852]){
  const row=team.find(x=>x.before.seed===seed);
  assert.equal(row.after.seed,seed);
  assert.ok(row.after.health>0 && row.after.health>=row.before.health-12);
  console.log('PASS squad',seed,'HP',row.before.health,'→',row.after.health);
}
console.log('PASS approved strategy, separate character, retention and release pins');
