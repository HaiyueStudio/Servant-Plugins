// --duel-test only. Use the same goal detection, impulse, pocket checks and IPC as live play.
(petWins => {
  if (window.__entanglementPath) {
    // Play legal, unrotated human moves on 环山 (shared) or 山河 (race).
    const v=window.__entanglementPath.versus;
    const race=v.mode==='race';
    v.newMatch(race?(petWins?1:201):(petWins?4:22),race?0:1).then(()=>{
      const timer=setInterval(()=>{
        if(v.match.winner)clearInterval(timer);
        else if(v.match.turn==='human')v.place();
      },250);
    });
    return;
  }
  if (window.__pong) {
    const match = window.__pong;
    match.restart();
    const rally = setInterval(() => {
      if (match.snapshot().phase === 'finished') {
        clearInterval(rally);
        return;
      }
      const sign = petWins ? -1 : 1;
      match.setBall({ x: sign * 467, z: 0, vx: sign * 440, vz: 0 });
    }, 85);
    return;
  }
  const g = window.__billiards || window.__billiards3d;
  g.requestNewGame();
  const prepare = () => {
    if (g.newGameRequested) return requestAnimationFrame(prepare);
    const three = !!g.cueBall.t2d;
    for (const b of g.balls.slice(2)) {
      b.active = false;
      if (three) g.removeBallEntities(b);
      else g.world.removeEntity(b.entity);
    }
    // The side pocket overlaps a rail. A short, slow legal shot keeps the
    // target in the scoring band for several physics steps before rebound.
    for (const [b,y] of [[g.cueBall,92],[g.balls[1],156]]) {
      const p = b.t2d ?? b.transform;
      g.physics.teleportBody(b.physics ?? b.body,0,y,0);
      p.x = 0;
      p.y = y;
    }
    g.potted = g.pet.total = 9;
    g.pet.points = petWins ? 5 : 4;
    g.pet.second = petWins;
    // Exercise the same physical stroke for both owners. --buddy-test
    // separately exercises autonomous aim, timing, manual takeover and pause.
    if (!g.physics.applyLinearImpulse(g.cueBall.physics ?? g.cueBall.body,0,.16)) throw Error('no cue');
    g.pet.strike();
  };
  requestAnimationFrame(prepare);
})(PET_WINS);
