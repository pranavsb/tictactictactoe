import { describe, expect, test } from 'vitest';
import { cellsFromMoves, decodeState, gridPos, moveAt, normalizeCode, undoCount, winningLine } from './game';

describe('game helpers', () => {
  test('decodes engine state bytes', () => {
    const s = decodeState([1, 1, 9, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3]);
    expect(s).toEqual({
      valid: true,
      turn: 'O',
      forced: null,
      outcome: 'ongoing',
      boards: ['X', 'open', 'open', 'open', 'O', 'open', 'open', 'open', 'draw'],
    });
  });

  test('even moves are X, odd are O', () => {
    const cells = cellsFromMoves([40, 36]);
    expect(cells[40]).toBe('X');
    expect(cells[36]).toBe('O');
    expect(cells.filter(Boolean)).toHaveLength(2);
  });

  test('finds the winning line of boards', () => {
    expect(winningLine(['X', 'open', 'open', 'O', 'X', 'O', 'open', 'open', 'X'])).toEqual([0, 4, 8]);
    expect(winningLine(['X', 'X', 'draw', 'open', 'open', 'open', 'open', 'open', 'open'])).toBeNull();
  });

  test('grid position round-trips for all 81 cells', () => {
    for (let mv = 0; mv < 81; mv++) {
      const [r, c] = gridPos(mv);
      expect(moveAt(r, c)).toBe(mv);
    }
    expect(gridPos(38)).toEqual([3, 5]); // center board, top-right cell
  });

  test('room codes: case-insensitive, 6 chars, no lookalikes', () => {
    expect(normalizeCode(' k7q2xm ')).toBe('K7Q2XM');
    expect(normalizeCode('K7Q2X')).toBeNull();
    expect(normalizeCode('K7Q2X0')).toBeNull(); // zero is not in the alphabet
  });

  test('undo takes back the player move and the reply', () => {
    expect(undoCount([], 'X')).toBe(0);
    expect(undoCount([40], 'X')).toBe(1); // computer hasn't replied yet
    expect(undoCount([40, 36], 'X')).toBe(2);
    expect(undoCount([40], 'O')).toBe(0); // only the computer has moved
    expect(undoCount([40, 36], 'O')).toBe(1);
    expect(undoCount([40, 36, 4], 'O')).toBe(2);
  });
});
