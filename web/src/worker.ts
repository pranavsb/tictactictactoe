/// <reference lib="webworker" />
// Runs the computer players off the main thread.
import init, { Ai, quick_move } from './wasm/engine.js';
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

const ready = init();
/** Iterations per chunk: ~8 ms on a desktop, short enough to stop on time. */
const CHUNK = 2000;

// Legend keeps its tree between moves (tree reuse).
let kept: { moves: number[]; ai: Ai } | null = null;

function seed(): number {
  return (Math.random() * 0xffffffff) >>> 0;
}

function searchFor(moves: number[], legend: boolean, reuse: boolean): Ai {
  if (reuse && kept && moves.length >= kept.moves.length && kept.moves.every((m, i) => m === moves[i])) {
    for (const m of moves.slice(kept.moves.length)) {
      if (!kept.ai.advance(m)) {
        kept = null;
        break;
      }
    }
    if (kept) {
      kept.moves = [...moves];
      return kept.ai;
    }
  }
  const ai = new Ai(Uint8Array.from(moves), legend, seed());
  if (reuse) {
    kept?.ai.free();
    kept = { moves: [...moves], ai };
  }
  return ai;
}

function think(req: WorkerRequest): number {
  const started = performance.now();
  if (req.level === 'easy' || req.level === 'medium') {
    return quick_move(Uint8Array.from(req.moves), req.level === 'easy' ? 0 : 1, seed());
  }
  const legend = req.level === 'legend';
  const reuse = legend && !req.hint;
  const ai = searchFor(req.moves, legend, reuse);
  while (performance.now() - started < req.ms && !ai.proven()) ai.run(CHUNK);
  const mv = ai.best();
  if (reuse && kept) {
    kept.ai.advance(mv);
    kept.moves.push(mv);
  } else if (!reuse) {
    ai.free();
  }
  return mv;
}

self.onmessage = async (e: MessageEvent<WorkerRequest>) => {
  await ready;
  const started = performance.now();
  const mv = think(e.data);
  // Quick levels wait a moment so the reply doesn't feel instant.
  const wait = e.data.ms - (performance.now() - started);
  if (wait > 0 && (e.data.level === 'easy' || e.data.level === 'medium')) {
    await new Promise((r) => setTimeout(r, wait));
  }
  (self as unknown as Worker).postMessage({ id: e.data.id, mv } satisfies WorkerReply);
};
