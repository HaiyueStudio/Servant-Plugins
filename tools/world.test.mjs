import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {invent,synthesize,program,gridRust} from './forge/world.mjs';
const model=id=>JSON.parse(readFileSync('games/'+id+'/origin.json'));
test('synthesis is input-driven, deterministic and bounded',()=>{
    const linear=[[1,0,3],[2,0,6],[3,1,10],[4,2,14]];
    const square=linear.map(([x,y])=>[x,y,x*x]);
    assert.equal(invent(linear).loss,0);
    assert.equal(invent(square).loss,0);
    assert.deepEqual(invent(linear),invent(linear));
    assert.notEqual(invent(linear).expr,invent(square).expr);
    assert.throws(()=>invent([[0,0,1],[1,2,1],[1,'bad',1]]));
    assert.throws(()=>invent(Array(257).fill([1,2,3])));
});
test('program generation is isolated from the last two puzzle rooms',()=>{
    const m=model('dafeiyu');
    const pair=m.rooms.slice(-2);
    const expected=program(m);
    pair[0].h=6;pair[1].w=12;
    assert.equal(program(m),expected);
    assert.equal(synthesize(m).loss,0);
    assert.throws(()=>gridRust({...m,title:'"; panic!()'}));
    m.rooms[0].units.push([1,192]);
    assert.throws(()=>gridRust(m));
});
test('jump controller is synthesized from physics',()=>{
    const m=model('whale-maker');
    const base=program(m);
    m.physics.jump*=1.2;
    assert.notEqual(program(m),base);
    m.physics.hz=Infinity;
    assert.throws(()=>program(m));
});
