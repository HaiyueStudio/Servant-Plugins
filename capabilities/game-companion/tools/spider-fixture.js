// Isolated test after a full seeded win. Give the pilot four different,
// stockless positions with all ten columns blocked by kings and aces.
setTimeout(()=>{
  const game=window.spider;
  const start=game.newGame.bind(game);
  let deals=0;
  game.newGame=(...args)=>{
    start(...args);
    const cards=game.columns.flat().concat(game.stock);
    const caps=cards.filter(c=>c.rank===1||c.rank===13).slice(0,10);
    const hidden=cards.filter(c=>!caps.includes(c));
    hidden.forEach(c=>c.faceUp=false);
    game.columns=caps.map((c,i)=>{
      c.faceUp=true;
      return [...hidden.filter((_,j)=>j%10===i),c];
    });
    game.stock=[];game.render();
    document.body.dataset.testDeals=String(++deals);
  };
  game.newGame();
},3100);
