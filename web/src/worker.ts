/// <reference lib="webworker" />
// Runs the computer players off the main thread.
import init, { Ai, NetAi, load_net, quick_move } from './wasm/engine.js';
import type { Level } from './game';

export interface WorkerRequest {
  id: number;
  kind: 'think';
  moves: number[];
  level: Level;
  ms: number;
  /** Hints use a throwaway search so they don't disturb Legend's kept tree. */
  hint?: boolean;
}
export interface WorkerReply {
  id: number;
  mv: number;
}

/** Legend's weights: 64 KB file, ~51 KB gzipped, fetched on first Legend move only. */
export const NET_URL = '/nets/legend-r1.i8';

const ready = init();
/** Iterations per chunk: a few ms on a desktop, short enough to stop on time. */
const CHUNK = 2000;
const NET_CHUNK = 500;

interface Search {
  run(iters: number): void;
  proven(): boolean;
  best(): number;
  advance(mv: number): boolean;
  free(): void;
}

// Legend keeps its tree between moves (tree reuse).
let kept: { moves: number[]; search: Search } | null = null;
let net: Promise<boolean> | null = null;

function loadNet(): Promise<boolean> {
  net ??= fetch(NET_URL)
    .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`HTTP ${r.status}`))))
    .then((buf) => load_net(new Uint8Array(buf)))
    .catch((e) => {
      // Legend still plays, with MCTS-Solver, if the weights can't be loaded.
      console.warn('Legend net not loaded, using MCTS-Solver:', e);
      net = null; // try again next game
      return false;
    });
  return net;
}

function seed(): number {
  return (Math.random() * 0xffffffff) >>> 0;
}

function freshSearch(moves: number[], level: Level, useNet: boolean): Search {
  const m = Uint8Array.from(moves);
  if (level === 'legend' && useNet) return new NetAi(m, seed());
  return new Ai(m, level === 'legend', seed());
}

function legendSearch(moves: number[], useNet: boolean): Search {
  if (kept && moves.length >= kept.moves.length && kept.moves.every((m, i) => m === moves[i])) {
    let ok = true;
    for (const m of moves.slice(kept.moves.length)) if (!kept.search.advance(m)) ok = false;
    if (ok) {
      kept.moves = [...moves];
      return kept.search;
    }
  }
  kept?.search.free();
  kept = { moves: [...moves], search: freshSearch(moves, 'legend', useNet) };
  return kept.search;
}

async function think(req: WorkerRequest): Promise<number> {
  const started = performance.now();
  if (req.level === 'easy' || req.level === 'medium') {
    return quick_move(Uint8Array.from(req.moves), req.level === 'easy' ? 0 : 1, seed());
  }
  const legend = req.level === 'legend' && !req.hint;
  const useNet = legend && (await loadNet());
  const search = legend ? legendSearch(req.moves, useNet) : freshSearch(req.moves, req.level, false);
  const chunk = useNet ? NET_CHUNK : CHUNK;
  while (performance.now() - started < req.ms && !search.proven()) search.run(chunk);
  const mv = search.best();
  if (legend && kept) {
    kept.search.advance(mv);
    kept.moves.push(mv);
  } else {
    search.free();
  }
  return mv;
}

self.onmessage = async (e: MessageEvent<WorkerRequest>) => {
  await ready;
  const started = performance.now();
  const mv = await think(e.data);
  // Quick levels wait a moment so the reply doesn't feel instant.
  const wait = e.data.ms - (performance.now() - started);
  if (wait > 0 && (e.data.level === 'easy' || e.data.level === 'medium')) {
    await new Promise((r) => setTimeout(r, wait));
  }
  (self as unknown as Worker).postMessage({ id: e.data.id, mv } satisfies WorkerReply);
};
