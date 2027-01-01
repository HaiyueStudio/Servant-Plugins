'use strict';
const params = new URLSearchParams(location.search);
const game = params.get('game');
const native = true, transfer=params.get('transfer')||undefined;
const round = Number(params.get('round'));
const rust=params.get("rust")||undefined;
const previous = params.get('previous');
document.getElementById('name').textContent = ({'pong-v1':'Pong','tank-v1':'铁甲前线','mcr-v1':'国标雀局','ink-v1':'墨白双生','fps-v1':'前线交锋','pool-v1':'台球','pool3-v1':'3D 台球','path-v1':'阡陌交通','spider-v1':'蜘蛛纸牌','merge-v1':'2048','crate-v1':'暖仓推箱子','sudoku-v1':'数独','gems-v1':'晶核消消乐','blocks-v1':'俄罗斯方块','mine-v1':'扫雷','globe-v1':'球面扫雷'})[game] + '　·　第 ' + round + ' 轮';
if (game === 'path-v1') {
  document.getElementById('cohorts').textContent='先用 96 个新种子分模式验收，达标后再用另外 96 个确认。';
}
const fail = e => window.ipc.postMessage('failed:' + String(e.message || e).slice(0, 200));
async function launch() {
  const evolution=['sudoku-v1','gems-v1','blocks-v1','mine-v1','globe-v1'].includes(game);
  const planner=evolution||game==='merge-v1'||game==='crate-v1';
  const proposals=params.getAll('candidate');
  if(planner){
    document.getElementById('stage').textContent=proposals.length?'正在测试 AI 编写的评分程序…':'正在组合评分程序并推演走法…';
    document.getElementById('cohorts').textContent=game==='merge-v1'?'10 局训练，另用 10 局复测，每局 136 步。':'10 关训练、另 10 关复测，再按实局预算检查这 20 关，保留原有解法。';
  }
  if(evolution){
    document.getElementById('stage').textContent='正在比较搜索方法和局面特征…';
    document.getElementById('cohorts').textContent='训练 3 轮，另取 6 局独立验收并逐局复测。';
  }
  if(game==='globe-v1')document.getElementById('cohorts').textContent='每轮使用 32 局训练，另用 6 局验收及 256 局复核通关率并逐局重放。';
  if(transfer)document.getElementById('cohorts').textContent+=' 已加入跨游戏候选，在目标游戏重新验收。';
  if(rust) {
    document.getElementById('stage').textContent='正在对测 Rust 插件与当前算法…';
    document.getElementById('cohorts').textContent='比较训练成绩、独立验收和逐局重放。关闭窗口可取消。';
  }
  const response = await fetch(planner?'planner.js':'worker.js');
  if (!response.ok) throw Error('worker load failed');
  const url = URL.createObjectURL(await response.blob());
  const worker = new Worker(url);
  worker.onerror = fail;
  worker.onmessage = e => {
    if(evolution && e.data.progress){
      const p=e.data.progress;
      document.getElementById('stage').textContent='已完成 '+p.step+'/3 轮 · 本轮最高 '+p.score+' 分'+(p.step===3?' · 正在独立验收':' · 根据失误改进');
      const bar=document.querySelector('progress');
      bar.max=4; bar.value=p.step;
      return;
    }
    URL.revokeObjectURL(url);
    if (rust) window.ipc.postMessage('rust:'+JSON.stringify(e.data));
    else if (e.data.error) fail(e.data.error);
    else window.ipc.postMessage(JSON.stringify(e.data));
    worker.terminate();
  };
  addEventListener('pagehide', () => worker.terminate(), { once: true });
  if(planner){
    const levels=game==='crate-v1'?(await (await fetch('sokoban-3d/levels.json')).json()).levels:undefined;
    worker.postMessage({rust,game,previous,round,proposals,levels,transfer,native});
  }else if (game === 'mcr-v1') {
    const r = await fetch('guobiao-mahjong/assets/mcr.wasm');
    if (!r.ok) throw Error('WASM scorer unavailable');
    const wasm = await r.arrayBuffer();
    worker.postMessage({rust,game, previous, round, wasm, transfer, native, proposals}, [wasm]);
  } else worker.postMessage({rust,game, previous, round, transfer, native, proposals, confirmCohort: game === "path-v1"});
}
launch().catch(fail);
