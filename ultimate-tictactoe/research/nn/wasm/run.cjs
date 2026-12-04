// Node driver for the bare WASM module.
//   node run.cjs bench <net file> [simd|nosimd]
//   node run.cjs match <net file> <openings> <ms> <workers> [cpuct fpu ptemp [openings file]]
// The optional openings file holds one 'm1 m2' pair per line; the first <openings> are used.
// Match: each opening (2 random plies, distinct) is played twice with colors
// swapped; net search (WASM) vs MCTS-Solver (WASM), one game per worker thread.
const fs = require('fs');
const path = require('path');
const { Worker, isMainThread, parentPort, workerData } = require('worker_threads');

function wasmPath(kind) {
  return path.join(__dirname, `target-${kind}/wasm32-unknown-unknown/release/uttt_nn_wasm.wasm`);
}

function instantiate(kind, netFile) {
  const mod = new WebAssembly.Module(fs.readFileSync(wasmPath(kind)));
  const inst = new WebAssembly.Instance(mod, { env: { now_ms: () => performance.now() } });
  const e = inst.exports;
  const w = fs.readFileSync(netFile);
  const p = e.alloc(w.length);
  new Uint8Array(e.memory.buffer, p, w.length).set(w);
  e.load_net(p, w.length);
  return e;
}

function openings(n, seed) {
  // xorshift32; legal moves: first move anywhere, second in board = first cell
  let s = seed >>> 0 || 1;
  const rnd = (k) => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s % k; };
  const out = [], seen = new Set();
  while (out.length < n) {
    const m1 = rnd(81);
    const b = m1 % 9; // forced board for the reply
    let cells = [...Array(9).keys()].filter((c) => !(b === Math.floor(m1 / 9) && c === m1 % 9));
    const m2 = b * 9 + cells[rnd(cells.length)];
    const key = m1 * 81 + m2;
    if (!seen.has(key)) { seen.add(key); out.push([m1, m2]); }
  }
  return out;
}

if (isMainThread) {
  const [mode, netFile, ...rest] = process.argv.slice(2);
  if (mode === 'bench') {
    for (const kind of rest.length ? rest : ['simd', 'nosimd']) {
      const e = instantiate(kind, netFile);
      e.bench_eval(20000, 20);
      for (const plies of [10, 20, 40]) {
        const n = 300000;
        const t = performance.now();
        e.bench_eval(n, plies);
        const dt = (performance.now() - t) / 1000;
        console.log(`${kind} eval: ${(n / dt).toFixed(0)} evals/s (${(1e6 * dt / n).toFixed(2)} us/eval) at ply ${plies}`);
      }
      for (const [k, name] of [[0, 'MCTS-Solver'], [1, 'net search']]) {
        e.game_new(1, 1.5, 0.2, 1.0);
        e.game_play(40); e.game_play(36);
        e.game_search(k, 3000);
        console.log(`${kind} ${name}: ${(e.last_iters() / 3).toFixed(0)} iterations/s (3 s search after 2 plies)`);
      }
    }
  } else if (mode === 'match') {
    const nOpen = +rest[0], ms = +rest[1], workers = +rest[2];
    const cfg = rest.length >= 6 ? rest.slice(3, 6).map(Number) : [1.5, 0.2, 1.0];
    const ops = rest.length >= 7
      ? fs.readFileSync(rest[6], 'utf8').trim().split('\n').slice(0, nOpen).map((l) => l.trim().split(/\s+/).map(Number))
      : openings(nOpen, 2026);
    if (ops.length < nOpen) throw new Error('not enough openings');
    const jobs = [];
    ops.forEach((o, i) => { jobs.push({ i: 2 * i, o, netIsX: true }); jobs.push({ i: 2 * i + 1, o, netIsX: false }); });
    let next = 0, done = 0, workersLeft = workers;
    const res = [];
    const t0 = performance.now();
    console.error(`wasm match: net vs MCTS-Solver (${process.env.WASM_KIND || 'simd'}), ${jobs.length} games, ${ms} ms/move, ${workers} workers, cfg ${cfg}`);
    for (let w = 0; w < workers; w++) {
      const wk = new Worker(__filename, { workerData: { netFile, ms, cfg } });
      const feed = () => { if (next < jobs.length) wk.postMessage(jobs[next++]); else wk.postMessage(null); };
      wk.on('message', (r) => {
        res.push(r); done++;
        console.log(JSON.stringify(r));
        if (done % 10 === 0) {
          const W = res.filter((x) => x.score === 1).length, L = res.filter((x) => x.score === 0).length;
          console.error(`[${((performance.now() - t0) / 1000).toFixed(0)}s] ${done}/${jobs.length}: net ${W}W ${L}L ${done - W - L}D`);
        }
        feed();
      });
      wk.on('exit', () => {
        if (--workersLeft === 0) summary();
      });
      feed();
    }
    function summary() {
      const n = res.length;
      const W = res.filter((x) => x.score === 1).length, L = res.filter((x) => x.score === 0).length, D = n - W - L;
      const mean = res.reduce((a, x) => a + x.score, 0) / n;
      const v = res.reduce((a, x) => a + (x.score - mean) ** 2, 0) / (n - 1);
      const ni = res.reduce((a, x) => a + x.netIters, 0) / n, si = res.reduce((a, x) => a + x.solverIters, 0) / n;
      console.log(`SUMMARY wasm net vs solver ms=${ms} games=${n} net wins ${W} losses ${L} draws ${D} score ${(100 * mean).toFixed(2)}% se ${(100 * Math.sqrt(v / n)).toFixed(2)}% | net iters/move ${ni.toFixed(0)} solver iters/move ${si.toFixed(0)} | ${((performance.now() - t0) / 1000).toFixed(0)}s`);
    }
  }
} else {
  const { netFile, ms, cfg } = workerData;
  const e = instantiate(process.env.WASM_KIND || 'simd', netFile);
  parentPort.on('message', (job) => {
    if (job === null) { process.exit(0); }
    e.game_new(job.i + 1, cfg[0], cfg[1], cfg[2]);
    e.game_play(job.o[0]); e.game_play(job.o[1]);
    let netIters = 0, solverIters = 0, nm = 0, sm = 0, plies = 2;
    while (e.game_result() === 0) {
      const netTurn = (e.game_turn() === 0) === job.netIsX;
      e.game_search(netTurn ? 1 : 0, ms);
      if (netTurn) { netIters += e.last_iters(); nm++; } else { solverIters += e.last_iters(); sm++; }
      plies++;
    }
    const r = e.game_result();
    const netWon = (r === 1 && job.netIsX) || (r === 2 && !job.netIsX);
    const score = r === 3 ? 0.5 : netWon ? 1 : 0;
    parentPort.postMessage({ i: job.i, o: job.o, netIsX: job.netIsX, result: r, score, plies, netIters: netIters / Math.max(nm, 1), solverIters: solverIters / Math.max(sm, 1) });
  });
}
