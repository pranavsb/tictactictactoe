// Games on this device: against the computer, or pass and play.
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { Board } from '../components/Board';
import { HomeIcon, PlayAgainIcon } from '../components/Icons';
import { computerMove, gameState, hintMove, legalMoves } from '../engine';
import { LEVELS, undoCount, type Level, type Side } from '../game';
import { navigate } from '../router';
import { savedGame } from '../storage';

interface Props {
  mode: 'computer' | 'local';
  level: Level;
  human: Side;
  initialMoves?: number[];
}

const buzz = () => navigator.vibrate?.(15);

export function Play({ mode, level, human, initialMoves = [] }: Props) {
  const [moves, setMoves] = useState<number[]>(initialMoves);
  const [thinking, setThinking] = useState(false);
  const [hint, setHint] = useState<number | null>(null);
  const [hinting, setHinting] = useState(false);
  const [replayAt, setReplayAt] = useState<number | null>(null);
  // Bumped on undo / new game so a late computer reply is ignored.
  const gen = useRef(0);

  const gs = useMemo(() => gameState(moves), [moves]);
  const over = gs.outcome !== 'ongoing';
  const computerTurn = mode === 'computer' && !over && gs.turn !== human;

  const play = (mv: number) => {
    setHint(null);
    setMoves((m) => [...m, mv]);
    buzz();
  };

  // The computer's turn.
  useEffect(() => {
    if (!computerTurn) return;
    const g = gen.current;
    setThinking(true);
    computerMove(moves, level).then((mv) => {
      if (g !== gen.current) return;
      setThinking(false);
      if (mv >= 0) play(mv);
    });
  }, [computerTurn, moves.length]);

  // Save the game after every move so "Continue your game" can resume it (F15).
  // The latest game played wins the single save slot.
  useEffect(() => {
    if (over) return savedGame.clearIf((g) => g.kind === mode);
    // Only a game the player has really started counts: vs the computer, the
    // player must have moved (a lone computer opening doesn't count).
    const humanMoves = mode === 'computer' ? moves.filter((_, i) => (i % 2 === 0) === (human === 'X')).length : moves.length;
    if (humanMoves === 0) return; // and an untouched board doesn't replace another game's save
    savedGame.set(mode === 'computer' ? { kind: 'computer', level, human, moves } : { kind: 'local', moves });
  }, [moves, over]);

  const shown = replayAt === null ? moves : moves.slice(0, replayAt);
  const shownState = replayAt === null ? gs : gameState(shown);
  const canPlay = !over && !thinking && replayAt === null && (mode === 'local' || gs.turn === human);
  const playable = useMemo(() => new Set(canPlay ? legalMoves(moves) : []), [canPlay, moves]);

  const canUndo = mode === 'computer' && (level === 'easy' || level === 'medium') && !over && !thinking;
  const undo = () => {
    const n = undoCount(moves, human);
    if (!n) return;
    gen.current++;
    setThinking(false);
    setHint(null);
    setMoves(moves.slice(0, moves.length - n));
  };

  const askHint = async () => {
    setHinting(true);
    const mv = await hintMove(moves);
    setHinting(false);
    if (mv >= 0) setHint(mv);
  };

  const restart = () => {
    savedGame.clearIf((g) => g.kind === mode);
    gen.current++;
    setThinking(false);
    setHint(null);
    setReplayAt(null);
    setMoves([]);
  };

  const name = LEVELS.find((l) => l.id === level)?.name ?? level;
  let status: string;
  if (gs.outcome === 'draw') status = "It's a draw.";
  else if (over) {
    status = mode === 'computer' ? (gs.outcome === human ? 'You win!' : `${name} wins.`) : `${gs.outcome} wins!`;
  } else if (mode === 'local') status = `${gs.turn} to move`;
  else status = gs.turn === human ? `Your move (${human})` : `${name} is thinking…`;

  return (
    <main class="play">
      <p class={`status${over ? ' over' : ''}`} aria-live="polite">
        {status}
      </p>
      <Board moves={shown} state={shownState} playable={playable} onPlay={play} hint={hint} />
      {!over ? (
        <div class="row controls">
          {mode === 'computer' && (
            <button type="button" class="btn ghost" disabled={!canPlay || hinting} onClick={askHint}>
              {hinting ? 'Thinking…' : 'Hint'}
            </button>
          )}
          {canUndo && (
            <button type="button" class="btn ghost" disabled={undoCount(moves, human) === 0} onClick={undo}>
              Undo
            </button>
          )}
          <button type="button" class="btn ghost" onClick={restart}>
            New game
          </button>
        </div>
      ) : (
        <>
        <div class="end-actions">
          <button type="button" class="btn wide big-cta with-icon" onClick={restart} autoFocus>
            <PlayAgainIcon />
            Play again
          </button>
          <button type="button" class="btn wide ghost with-icon" onClick={() => navigate('/')}>
            <HomeIcon />
            Home
          </button>
        </div>
        <div class="replay card">
          <label for="replay">
            Replay: move {replayAt ?? moves.length} of {moves.length}
          </label>
          <div class="row">
            <button type="button" class="btn ghost" aria-label="Previous move" onClick={() => setReplayAt(Math.max(0, (replayAt ?? moves.length) - 1))}>
              ◀
            </button>
            <input
              id="replay"
              type="range"
              min={0}
              max={moves.length}
              value={replayAt ?? moves.length}
              onInput={(e) => {
                const v = Number((e.target as HTMLInputElement).value);
                setReplayAt(v === moves.length ? null : v);
              }}
            />
            <button type="button" class="btn ghost" aria-label="Next move" onClick={() => {
              const v = Math.min(moves.length, (replayAt ?? moves.length) + 1);
              setReplayAt(v === moves.length ? null : v);
            }}>
              ▶
            </button>
          </div>
        </div>
        </>
      )}
    </main>
  );
}
