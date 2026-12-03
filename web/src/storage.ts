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

export interface SavedGame {
  level: Level;
  human: Side;
  moves: number[];
}
export const savedGame = {
  get: () => read<SavedGame>('uttt.game'),
  set: (g: SavedGame | null) => write('uttt.game', g),
};

/** Seat keys for online rooms, by room code. Removed when the game ends. */
export const seats = {
  get: (code: string) => read<string>(`uttt.seat.${code}`),
  set: (code: string, token: string | null) => write(`uttt.seat.${code}`, token),
};
