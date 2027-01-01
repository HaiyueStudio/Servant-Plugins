// Isolated WebView QA board. Opening cell 0 reveals two adjacent mines.
// With no deterministic move, the baseline picks the first unrelated tile.
(() => {
  const graph = __GRAPH__;
  const bombs = new Set([1, ...graph[0].slice(0,2)]);
  for(let i=2;bombs.size<42;i++) if(!graph[0].includes(i)) bombs.add(i);
  window.petCheckpoint={phase:'playing',opened:0,flags:0,cells:graph.map((row,i)=>({
    state:'hidden',mine:bombs.has(i),count:row.filter(k=>bombs.has(k)).length
  }))};
})();
