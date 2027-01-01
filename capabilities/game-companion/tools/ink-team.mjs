// Run from Pet. Drive only black by normal keys, using the public clue board.
import {chromium} from '../../CharacterStudio/node_modules/playwright-core/index.mjs';
import {existsSync,readFileSync,writeFileSync} from 'node:fs';
import {resolve,sep} from 'node:path';
import {createPuzzle,dailySeed,newGame} from '../../../../Games/games/ink-twin/rules/model.ts';
import {boardView,livePlan} from '../../../../Games/games/ink-twin/rules/companion.ts';
import assert from 'node:assert/strict';
const executablePath=[process.env.CHROME_PATH,'C:/Program Files/Google/Chrome/Application/chrome.exe','C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'].find(p=>p&&existsSync(p));
const browser=await chromium.launch({headless:true,executablePath});
try {
  const date='2026-12-27', mode='easy';
  const board=boardView(newGame(createPuzzle(mode,dailySeed(date,mode))));
  const plan=livePlan(board,'guard');
  assert(plan && plan.black.length>8);
  const page=await browser.newPage({viewport:{width:1280,height:900}});
  const reports=[];
  page.on('requestfailed',r=>console.error('failed request',r.url(),r.failure()));
  page.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,200));});
  page.on('pageerror',e=>console.error(e.message));
  await page.exposeFunction('capture',raw=>reports.push(JSON.parse(raw)));
  await page.addInitScript(()=>{window.ipc={postMessage:raw=>window.capture(raw)};});
  const dir=resolve('../../../Games/games/ink-twin');
  await page.route('**/*',route=>{
    const url=new URL(route.request().url());
    if(url.origin==='http://localhost' && url.pathname==='/site/game-host.js')
      return route.fulfill({path:resolve('../../../Games/site/game-host.js')});
    const path=resolve(dir,url.pathname.slice(1));
    if(url.origin!=='http://localhost'||!path.startsWith(dir+sep)||!existsSync(path))return route.abort();
    return route.fulfill({path});
  });
  const carry=process.argv.includes('--carry');
  const profile='evidence/team-ink-profile.json';
  const prior=carry?JSON.parse(readFileSync(profile,'utf8')):undefined;
  const wire=prior?[prior.n,prior.fast,prior.slow,prior.ms,prior.recent,...prior.lanes,...prior.routes,...prior.chains,...prior.results].join(','):'';
  await page.goto('http://localhost/index.html?buddy='+(carry?'press':'guard')+'&verify=1&verifyDate='+date+'&team='+wire);
  await page.waitForFunction(()=>document.body.dataset.renderStatus==='ready',null,{timeout:10000});
  const slowDown=process.argv.includes('--slow-down');
  const step={1:'ArrowRight','-1':'ArrowLeft',[board.size]:'ArrowDown',[-board.size]:'ArrowUp'};
  await page.waitForTimeout(1000);
  for(let j=1;j<plan.black.length;j++){
    await page.keyboard.press(step[plan.black[j]-plan.black[j-1]]);
    await page.waitForTimeout(slowDown && j>=7?930:148);
  }
  console.log('manual black path',plan.black,'board',await page.innerText('#progress'));
  await page.waitForFunction(()=>document.getElementById('complete')?.hidden===false,null,{timeout:18000}).catch(async e=>{
    console.log('final',reports.at(-1),await page.innerText('body'));
    await page.screenshot({path:'evidence/team-ink-debug.png'});
    throw e;
  });
  await page.screenshot({path:slowDown?'evidence/team-ink-paced.png':'evidence/team-ink-win.png'});
  const end=reports.at(-1);
  const delays=reports.map(r=>r.scene.objective.delay);
  console.log('1P arrow keys',plan.black.length-1,'2P path',end.x,'intervals',Math.max(...delays),Math.min(...delays),'samples',end.rhythm.count,'result',end.phase,end.score);
  assert.equal(end.phase,'victory');
  assert.equal(end.score,board.size**2);
  const styles=reports.map(x=>x.style).filter((x,i)=>!i||reports[i-1].style!==x);
  console.log('tactics',styles);
  assert.deepEqual(styles,carry?['press','guard']:slowDown?['guard','press','guard']:['guard','press']);
  if(carry){
    assert.deepEqual(reports[0].rhythm.profile,prior);
    assert.equal(end.rhythm.profile.n,prior.n+end.rhythm.count);
    assert(end.rhythm.profile.recent>prior.recent+200);
    console.log('restored profile',prior.n,'->',end.rhythm.profile.n,'timing',prior.recent,'->',end.rhythm.profile.recent);
  }else if(!slowDown)writeFileSync(profile,JSON.stringify(end.rhythm.profile));
  assert.equal(end.rhythm.locked,false);
  assert(end.rhythm.count>=6 && Math.min(...delays)<Math.max(...delays));
}finally{await browser.close()}
