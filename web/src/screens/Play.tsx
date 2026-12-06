// Games on this device: against the computer, or pass and play.
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { Board } from '../components/Board';
import { BulbIcon, HomeIcon, NewGameIcon, PauseIcon, PlayAgainIcon, PlayIcon, ReplayIcon, UndoIcon } from '../components/Icons';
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

/**
 * Animated replay speed. 600 ms per move: long enough to see each mark land and
 * which board it sends the opponent to; a typical 50-move game replays in 30 s.
 */
const REPLAY_STEP_MS = 600;

const buzz = () => navigator.vibrate?.(15);

export function Play({ mode, level, human, initialMoves = [] }: Props) {
  const [moves, setMoves] = useState<number[]>(initialMoves);
  const [thinking, setThinking] = useState(false);
  const [hint, setHint] = useState<number | null>(null);
  const [hinting, setHinting] = useState(false);
  const [replayAt, setReplayAt] = useState<number | null>(null);
  /** Animated replay: idle (at the end), playing, or paused part way. */
  const [auto, setAuto] = useState<'idle' | 'playing' | 'paused'>('idle');
  // Bumped on undo / new game so a late computer reply is ignored.
  const gen = useRef(0);
  /** One undo at a time: used up until the player makes a new move. */
  const [undoUsed, setUndoUsed] = useState(false);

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

  // Animated replay: one move per step until the end.
  useEffect(() => {
    if (auto !== 'playing') return;
    const t = setTimeout(() => {
      const next = (replayAt ?? moves.length) + 1;
      if (next >= moves.length) {
        setReplayAt(null);
        setAuto('idle');
      } else setReplayAt(next);
    }, REPLAY_STEP_MS);
    return () => clearTimeout(t);
  }, [auto, replayAt]);

  const toggleAuto = () => {
    if (auto === 'playing') return setAuto('paused');
    // From the end (or idle), start over from an empty board.
    if (auto === 'idle' || replayAt === null) setReplayAt(0);
    setAuto('playing');
  };
  /** Stepping by hand stops the animation where it is. */
  const stepTo = (v: number) => {
    if (auto === 'playing') setAuto('paused');
    setReplayAt(v >= moves.length ? null : v);
    if (v >= moves.length) setAuto('idle');
  };

  const shown = replayAt === null ? moves : moves.slice(0, replayAt);
  const shownState = replayAt === null ? gs : gameState(shown);
  const canPlay = !over && !thinking && replayAt === null && (mode === 'local' || gs.turn === human);
  const playable = useMemo(() => new Set(canPlay ? legalMoves(moves) : []), [canPlay, moves]);

  /** A move by the player (taps on the board); it makes Undo available again. */
  const humanPlay = (mv: number) => {
    setUndoUsed(false);
    play(mv);
  };

  // Every computer level, one move back at a time. Not online: the server owns those games.
  const canUndo = mode === 'computer' && !over;
  const undo = () => {
    const n = undoCount(moves, human);
    if (!n || undoUsed) return;
    setUndoUsed(true);
    gen.current++;
    setThinking(false);
    setHint(null);
    setMoves(moves.slice(0, moves.length - n));
  };

  const askHint = async () => {
    setHinting(true);
    const mv = await hintMove(moves, level);
    setHinting(false);
    if (mv >= 0) setHint(mv);
  };

  const restart = () => {
    savedGame.clearIf((g) => g.kind === mode);
    gen.current++;
    setThinking(false);
    setHint(null);
    setReplayAt(null);
    setAuto('idle');
    setUndoUsed(false);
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
      <Board moves={shown} state={shownState} playable={playable} onPlay={humanPlay} hint={hint} />
      {!over ? (
        <div class="row controls">
          {mode === 'computer' && (
            <button type="button" class="btn ghost with-icon" disabled={!canPlay || hinting} onClick={askHint}>
              <BulbIcon />
              {hinting ? 'Thinking…' : 'Hint'}
            </button>
          )}
          {canUndo && (
            <button
              type="button"
              class="btn ghost with-icon"
              disabled={undoUsed || undoCount(moves, human) === 0}
              onClick={undo}
            >
              <UndoIcon />
              Undo
            </button>
          )}
          <button type="button" class="btn ghost with-icon" onClick={restart}>
            <NewGameIcon />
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
          <div class="row replay-row">
            <button
              type="button"
              class="btn ghost with-icon replay-auto"
              aria-label={auto === 'playing' ? 'Pause replay' : auto === 'paused' ? 'Resume replay' : 'Replay from the start'}
              onClick={toggleAuto}
            >
              {auto === 'playing' ? <PauseIcon /> : auto === 'paused' ? <PlayIcon /> : <ReplayIcon />}
              {auto === 'playing' ? 'Pause' : auto === 'paused' ? 'Play' : 'Replay'}
            </button>
            <button type="button" class="btn ghost" aria-label="Previous move" onClick={() => stepTo(Math.max(0, (replayAt ?? moves.length) - 1))}>
              ◀
            </button>
            <input
              id="replay"
              type="range"
              min={0}
              max={moves.length}
              value={replayAt ?? moves.length}
              onInput={(e) => stepTo(Number((e.target as HTMLInputElement).value))}
            />
            <button type="button" class="btn ghost" aria-label="Next move" onClick={() => stepTo(Math.min(moves.length, (replayAt ?? moves.length) + 1))}>
              ▶
            </button>
          </div>
        </div>
        </>
      )}
    </main>
  );
}
