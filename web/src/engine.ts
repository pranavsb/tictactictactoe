// Rules run on the main thread (fast, synchronous). Search runs in a worker
// so the page never freezes. Both load the same small WASM engine.
import init, { legal, state } from './wasm/engine.js';
import { decodeState, type GameState, type Level } from './game';
import type { WorkerReply, WorkerRequest } from './worker';

let worker: Worker | null = null;
let nextId = 1;
const pending = new Map<number, (mv: number) => void>();

export async function loadEngine(): Promise<void> {
  await init();
}

export function gameState(moves: readonly number[]): GameState {
  return decodeState(state(Uint8Array.from(moves)));
}

export function legalMoves(moves: readonly number[]): number[] {
  return Array.from(legal(Uint8Array.from(moves)));
}

function getWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = (e: MessageEvent<WorkerReply>) => {
      const done = pending.get(e.data.id);
      pending.delete(e.data.id);
      done?.(e.data.mv);
    };
  }
  return worker;
}

function ask(req: Omit<WorkerRequest, 'id'>): Promise<number> {
  const id = nextId++;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    getWorker().postMessage({ ...req, id } satisfies WorkerRequest);
  });
}

/**
 * Search time per level, in ms. Easy and Medium don't search, so they reply at once.
 * Hard and Legend are tuned on desktop; see docs.
 */
export const THINK_MS: Record<Level, number> = { easy: 0, medium: 0, hard: 1000, legend: 3000 };

/** The computer's move. Resolves to -1 if the game is over. */
export function computerMove(moves: readonly number[], level: Level): Promise<number> {
  return ask({ kind: 'think', moves: [...moves], level, ms: THINK_MS[level] });
}

/**
 * A hint. Against Hard and Legend it comes from Legend's search, so the hint
 * is at least as strong as the computer you face. Against Easy and Medium the
 * Hard search is plenty, and it answers in 1 s instead of 3 s.
 */
export function hintMove(moves: readonly number[], vs: Level): Promise<number> {
  const level: Level = vs === 'hard' || vs === 'legend' ? 'legend' : 'hard';
  return ask({ kind: 'think', moves: [...moves], level, ms: THINK_MS[level], hint: true });
}
