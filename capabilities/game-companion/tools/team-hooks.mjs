// Reviewed augmentation of the range rules. Refuse changed or ambiguous call sites.
function once(code,match,patch){
  if(code.split(match).length!==2)throw Error('team binding mismatch: '+match);
  return code.replace(match,()=>patch);
}
export function teamRules(code){
  const start=code.indexOf('updateEnemy(enemy, dt) {'),end=code.indexOf('restart() {',start);
  if(start<0||end<0)throw Error('missing enemy update');
  const method=code.slice(start,end);
  if(!method.includes('this.canSee(enemy, this.player, ENEMY_FOV)'))throw Error('enemy vision');
  code=once(code,method,method.replaceAll('this.player','focus').replace('{',`{
    const mate=this.petMate, distanceTo=o=>Math.hypot(enemy.x-o.x,enemy.z-o.z);
    const focus=mate?.health>0&&this.canSee(enemy,mate,ENEMY_FOV)&&
      (!this.canSee(enemy,this.player,ENEMY_FOV)||distanceTo(mate)<distanceTo(this.player))?mate:this.player;`));
  code=once(code,'this.time += dt;','this.time += dt; this.petBrain?.(this,dt);');
  code=once(code,'const t = bodyEntry(b, next, this.player);',`
    if(this.petMate?.health>0){
      const entry=bodyEntry(b,next,this.petMate);
      if(entry<first){first=entry;hit='ally'}
    }
    const t = bodyEntry(b, next, this.player);`);
  code=once(code,"if (hit === 'player')",`if(hit==='ally'){
    const m=this.petMate;
    m.health=Math.max(0,m.health-12);
    if(!m.health){m.deathAge=0;m.moving=false;m.flash=0}
  }else if (hit === 'player')`);
  for(const stat of ['hits','kills'])code=once(code,'this.'+stat+'++;','if(b.pet)this.petMate.'+stat+'++;else this.'+stat+'++;');
  return once(code,'restart() {','restart() { this.petReset?.();');
}
export function teamView(code){
  code=once(code,'if (this.enemyPool.length < visibleEnemies.length + 1',`
    const ally=this.rules.petMate;
    if(ally)visibleEnemies.unshift(ally);
    if (this.enemyPool.length < visibleEnemies.length + 1`);
  return once(code,'view.id = enemy.id;',`
    if(enemy===ally){
      if(view.id!==-1){
        const tint=e=>{
          const m=e.getComponent(Mesh3D)?.material;
          if(m instanceof PbrMaterial)m.baseColor=[.1,1,.72,1];
          for(const child of e.children)tint(child);
        };
        tint(view.character.root);
      }
      ally.rendered++;
    }
    view.id = enemy.id;`);
}
