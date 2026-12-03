// Pure game helpers. No DOM, no engine: easy to unit test.

export type Side = 'X' | 'O';
export type Owner = Side | null;
/** 'open' = still playable; 'draw' = full with no winner. */
export type BoardStatus = 'open' | Side | 'draw';
export type Outcome = 'ongoing' | Side | 'draw';
export type Level = 'easy' | 'medium' | 'hard' | 'legend';

export const LEVELS: { id: Level; name: string; blurb: string }[] = [
  { id: 'easy', name: 'Easy', blurb: 'New to the game? Start here.' },
  { id: 'medium', name: 'Medium', blurb: 'Played a few times? A fair fight.' },
  { id: 'hard', name: 'Hard', blurb: 'Punishes mistakes. Thinks for a second.' },
  { id: 'legend', name: 'Legend', blurb: 'The strongest we have. Good luck.' },
];

export const LINES = [
  [0, 1, 2], [3, 4, 5], [6, 7, 8],
  [0, 3, 6], [1, 4, 7], [2, 5, 8],
  [0, 4, 8], [2, 4, 6],
];

export interface GameState {
  valid: boolean;
  turn: Side;
  /** Board the next move must go in, or null for any open board. */
  forced: number | null;
  outcome: Outcome;
  boards: BoardStatus[];
}

const OUTCOME: Outcome[] = ['ongoing', 'X', 'O', 'draw'];
const STATUS: BoardStatus[] = ['open', 'X', 'O', 'draw'];

/** Decodes the 13 bytes from the engine's `state()`. */
export function decodeState(bytes: ArrayLike<number>): GameState {
  return {
    valid: bytes[0] === 1,
    turn: bytes[1] === 0 ? 'X' : 'O',
    forced: bytes[2] === 9 ? null : bytes[2],
    outcome: OUTCOME[bytes[3]] ?? 'ongoing',
    boards: Array.from({ length: 9 }, (_, i) => STATUS[bytes[4 + i]] ?? 'open'),
  };
}

/** Who owns each of the 81 cells. Even move indexes are X. */
export function cellsFromMoves(moves: readonly number[]): Owner[] {
  const cells: Owner[] = new Array(81).fill(null);
  moves.forEach((m, i) => (cells[m] = i % 2 === 0 ? 'X' : 'O'));
  return cells;
}

/** The three small boards that won the game, if any. */
export function winningLine(boards: readonly BoardStatus[]): number[] | null {
  for (const l of LINES) {
    const s = boards[l[0]];
    if ((s === 'X' || s === 'O') && l.every((b) => boards[b] === s)) return l;
  }
  return null;
}

/** Row and column (0-8) of a move on the full 9x9 grid. */
export function gridPos(mv: number): [number, number] {
  const b = Math.floor(mv / 9);
  const c = mv % 9;
  return [Math.floor(b / 3) * 3 + Math.floor(c / 3), (b % 3) * 3 + (c % 3)];
}

export function moveAt(row: number, col: number): number {
  const b = Math.floor(row / 3) * 3 + Math.floor(col / 3);
  const c = (row % 3) * 3 + (col % 3);
  return b * 9 + c;
}

const PLACE = ['top-left', 'top', 'top-right', 'left', 'center', 'right', 'bottom-left', 'bottom', 'bottom-right'];

export function placeName(i: number): string {
  return PLACE[i];
}

/** Screen-reader label for one cell. */
export function cellLabel(mv: number, owner: Owner, playable: boolean): string {
  const b = Math.floor(mv / 9);
  const c = mv % 9;
  const what = owner ?? 'empty';
  return `Board ${PLACE[b]}, cell ${PLACE[c]}, ${what}${playable ? ', playable' : ''}`;
}

/** 31 easy-to-read characters: no 0/O, 1/I/L. Must match the server. */
export const CODE_ALPHABET = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789';

export function normalizeCode(raw: string): string | null {
  const code = raw.trim().toUpperCase();
  if (code.length !== 6) return null;
  for (const ch of code) if (!CODE_ALPHABET.includes(ch)) return null;
  return code;
}

/** Moves to take back for undo: the player's last move and the reply to it. */
export function undoCount(moves: readonly number[], human: Side): number {
  if (moves.length === 0) return 0;
  const lastWasHuman = (moves.length % 2 === 1) === (human === 'X');
  if (lastWasHuman) return 1;
  // Last move was the computer's; also take back the human move before it, if any.
  return moves.length >= 2 ? 2 : 0;
}
