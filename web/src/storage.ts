// Everything we keep in the browser. No personal data.
import type { Level, Side } from './game';

function read<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

function write(key: string, value: unknown): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Private mode or full storage: the game still works, it just won't remember.
  }
}

export type Theme = 'light' | 'dark';
export const theme = {
  get: () => read<Theme>('uttt.theme'),
  set: (t: Theme | null) => write('uttt.theme', t),
};

export const tour = {
  seen: () => read<boolean>('uttt.tourSeen') === true,
  markSeen: () => write('uttt.tourSeen', true),
};

/** The one game "Continue your game" goes back to: whichever was played last. */
export type SavedGame =
  | { kind: 'computer'; level: Level; human: Side; moves: number[] }
  | { kind: 'local'; moves: number[] }
  | { kind: 'online'; code: string; savedAt?: number };

/** Rooms are deleted 24 h after their last move (server TTL), so an older
 * online save points at a room that is gone. */
const ONLINE_SAVE_MS = 24 * 3600 * 1000;

export const savedGame = {
  get: (): SavedGame | null => {
    const g = read<SavedGame | (Omit<SavedGame & { kind: 'computer' }, 'kind'> & { kind?: undefined })>('uttt.game');
    if (!g) return null;
    // Saves from before "kind" existed were always computer games.
    const game: SavedGame = g.kind ? (g as SavedGame) : { ...g, kind: 'computer' };
    if (game.kind === 'online' && Date.now() - (game.savedAt ?? 0) > ONLINE_SAVE_MS) return null;
    return game;
  },
  set: (g: SavedGame | null) => write('uttt.game', g),
  /** Clears the save only if it is this game, so another game's save survives. */
  clearIf: (match: (g: SavedGame) => boolean) => {
    const g = savedGame.get();
    if (g && match(g)) write('uttt.game', null);
  },
};

/** Seat keys for online rooms, by room code. Removed when the game ends. */
export const seats = {
  get: (code: string) => read<string>(`uttt.seat.${code}`),
  set: (code: string, token: string | null) => write(`uttt.seat.${code}`, token),
};
