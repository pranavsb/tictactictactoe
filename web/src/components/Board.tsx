import { useRef, useState } from 'preact/hooks';
import {
  cellLabel,
  cellsFromMoves,
  gridPos,
  moveAt,
  winningLine,
  type GameState,
} from '../game';

interface Props {
  moves: readonly number[];
  state: GameState;
  /** Moves the player may make now. Empty = board is read-only. */
  playable: ReadonlySet<number>;
  onPlay: (mv: number) => void;
  /** A suggested move to highlight. */
  hint?: number | null;
}

const LINE_ENDS: Record<string, [number, number, number, number]> = {};
// Centers of the 9 small boards on a 0-90 grid, for the winning-line SVG.
const center = (b: number): [number, number] => [(b % 3) * 30 + 15, Math.floor(b / 3) * 30 + 15];

function lineCoords(line: number[]): [number, number, number, number] {
  const key = line.join();
  if (!LINE_ENDS[key]) {
    const [x1, y1] = center(line[0]);
    const [x2, y2] = center(line[2]);
    LINE_ENDS[key] = [x1, y1, x2, y2];
  }
  return LINE_ENDS[key];
}

export function Board({ moves, state, playable, onPlay, hint }: Props) {
  const cells = cellsFromMoves(moves);
  const last = moves.length ? moves[moves.length - 1] : -1;
  const line = state.outcome === 'X' || state.outcome === 'O' ? winningLine(state.boards) : null;
  const [focus, setFocus] = useState(() => (last >= 0 ? last : 40));
  const root = useRef<HTMLDivElement>(null);

  const moveFocus = (mv: number) => {
    setFocus(mv);
    root.current?.querySelector<HTMLButtonElement>(`[data-mv="${mv}"]`)?.focus();
  };

  const onKey = (e: KeyboardEvent) => {
    const [r, c] = gridPos(focus);
    const step: Record<string, [number, number]> = {
      ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1],
    };
    const d = step[e.key];
    if (!d) return;
    e.preventDefault();
    moveFocus(moveAt((r + d[0] + 9) % 9, (c + d[1] + 9) % 9));
  };

  return (
    <div class="board" ref={root} role="grid" aria-label="Game board" onKeyDown={onKey}>
      {state.boards.map((status, b) => {
        const glow = state.outcome === 'ongoing' && playable.size > 0 && (state.forced === null ? status === 'open' : state.forced === b);
        return (
          <div
            key={b}
            class={`small${glow ? ' glow' : ''}${status === 'draw' ? ' drawn' : ''}${status === 'X' || status === 'O' ? ' won' : ''}`}
            role="rowgroup"
          >
            {Array.from({ length: 9 }, (_, c) => {
              const mv = b * 9 + c;
              const owner = cells[mv];
              const can = playable.has(mv);
              return (
                <button
                  key={c}
                  type="button"
                  role="gridcell"
                  data-mv={mv}
                  class={`cell${owner ? ` mark-${owner}` : ''}${mv === last ? ' last' : ''}${mv === hint ? ' hint' : ''}`}
                  tabIndex={mv === focus ? 0 : -1}
                  aria-label={cellLabel(mv, owner, can)}
                  aria-disabled={!can}
                  onClick={() => can && onPlay(mv)}
                  onKeyDown={(e) => {
                    if ((e.key === 'Enter' || e.key === ' ') && can) {
                      e.preventDefault();
                      onPlay(mv);
                    }
                  }}
                  onFocus={() => setFocus(mv)}
                >
                  {owner ?? ''}
                </button>
              );
            })}
            {(status === 'X' || status === 'O') && (
              <span class={`big mark-${status}`} aria-hidden="true">
                {status}
              </span>
            )}
          </div>
        );
      })}
      {line && (
        <svg class="winline" viewBox="0 0 90 90" aria-hidden="true">
          {(() => {
            const [x1, y1, x2, y2] = lineCoords(line);
            return <line x1={x1} y1={y1} x2={x2} y2={y2} class={`stroke-${state.outcome}`} pathLength={1} />;
          })()}
        </svg>
      )}
    </div>
  );
}
