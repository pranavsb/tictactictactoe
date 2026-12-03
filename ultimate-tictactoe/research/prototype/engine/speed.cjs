for (const dir of ['./pkg-node', './pkg-node-fast']) {
  const m = require(dir + '/uttt_engine_proto.js');
  m.wasm_random_games(2000); m.wasm_mcts_first_move(5000); // warm up
  let t = performance.now(); m.wasm_random_games(100000);
  const rg = 100000 / ((performance.now() - t) / 1000);
  t = performance.now(); m.wasm_mcts_first_move(100000);
  const it = 100000 / ((performance.now() - t) / 1000);
  console.log(dir, 'random games/s', rg.toFixed(0), 'mcts iters/s', it.toFixed(0));
}
