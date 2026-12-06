// Online games: lobby, play, rejoin countdown, rematch.
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { Board } from '../components/Board';
import { CheckIcon, HomeIcon, RematchIcon, ShareIcon, TrophyIcon } from '../components/Icons';
import { gameState, legalMoves } from '../engine';
import type { Side } from '../game';
import { ERROR_TEXT, RoomSocket, type ServerMsg } from '../online';
import { navigate } from '../router';
import { savedGame, seats } from '../storage';

/** Seconds a dropped player has to come back (F8). Must match the server. */
const REJOIN_SECS = 300;

interface View {
  conn: 'connecting' | 'open' | 'retrying';
  code: string | null;
  you: Side | null;
  moves: number[];
  version: number;
  ended: string | null;
  opponentGoneAt: number | null;
  rematchYou: boolean;
  rematchThem: boolean;
  error: string | null;
}

export function Room({ initialCode }: { initialCode: string }) {
  const [v, setV] = useState<View>({
    conn: 'connecting',
    code: initialCode === 'new' ? null : initialCode,
    you: null,
    moves: [],
    version: 0,
    ended: null,
    opponentGoneAt: null,
    rematchYou: false,
    rematchThem: false,
    error: null,
  });
  const [now, setNow] = useState(() => Date.now() / 1000);
  const [copied, setCopied] = useState(false);
  const sock = useRef<RoomSocket | null>(null);
  const codeRef = useRef(v.code);

  useEffect(() => {
    const onMsg = (m: ServerMsg) => {
      switch (m.type) {
        case 'roomCreated':
          codeRef.current = m.code;
          setV((s) => ({ ...s, code: m.code, error: null }));
          navigate(`/r/${m.code}`, true);
          break;
        case 'joined':
          setV((s) => ({ ...s, error: null }));
          break;
        case 'gameStart':
          setV((s) => ({ ...s, you: m.you, moves: [], ended: null, error: null }));
          break;
        case 'state': {
          const ended = m.outcome === 'ongoing' ? null : m.outcome;
          // The seat key stays (rooms expire in 24 h) so a refresh can still rematch.
          // Saved once both players are seated; Home asks the server if it's still on.
          if (ended) savedGame.clearIf((g) => g.kind === 'online' && g.code === m.code);
          else if (m.you) savedGame.set({ kind: 'online', code: m.code });
          setV((s) => ({
            ...s,
            you: m.you ?? s.you,
            moves: m.moves,
            version: m.version,
            ended,
            opponentGoneAt: m.opponentConnected ? null : (m.disconnectedAt ?? null),
            rematchYou: m.rematchYou,
            rematchThem: m.rematchThem,
            error: null,
          }));
          if (m.moves.length) navigator.vibrate?.(15);
          break;
        }
        case 'error':
          setV((s) => ({ ...s, error: ERROR_TEXT[m.code] ?? m.message }));
          break;
      }
    };
    const onOpen = () => {
      const code = codeRef.current;
      const seat = code ? seats.get(code) : null;
      if (code && seat) sock.current?.send({ action: 'rejoin', code, seatToken: seat });
      else if (code) sock.current?.send({ action: 'joinRoom', code });
      else sock.current?.send({ action: 'createRoom' });
    };
    sock.current = new RoomSocket(onMsg, onOpen, (conn) => setV((s) => ({ ...s, conn })));
    const tick = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => {
      clearInterval(tick);
      sock.current?.close();
    };
  }, []);

  const gs = useMemo(() => gameState(v.moves), [v.moves]);
  const myTurn = v.you !== null && !v.ended && gs.outcome === 'ongoing' && gs.turn === v.you;
  const playable = useMemo(() => new Set(myTurn ? legalMoves(v.moves) : []), [myTurn, v.moves]);
  const link = v.code ? `${location.origin}/r/${v.code}` : '';

  const share = async () => {
    if (navigator.share) {
      await navigator.share({ title: 'Ultimate TicTacToe', text: 'Play me at Ultimate TicTacToe', url: link }).catch(() => {});
    } else {
      await navigator.clipboard.writeText(link);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }
  };

  const play = (mv: number) => {
    if (!v.code) return;
    // Show the move now; the server's state message confirms or corrects it.
    setV((s) => ({ ...s, moves: [...s.moves, mv] }));
    sock.current?.send({ action: 'move', code: v.code, mv, version: v.version });
  };

  const left = v.opponentGoneAt ? Math.max(0, Math.ceil(v.opponentGoneAt + REJOIN_SECS - now)) : null;

  let status: string;
  if (v.conn !== 'open') status = v.conn === 'retrying' ? 'Reconnecting…' : 'Connecting…';
  else if (!v.code) status = 'Making a room…';
  else if (!v.you) status = 'Waiting for your friend to join…';
  else if (v.ended === 'draw' || gs.outcome === 'draw') status = "It's a draw.";
  else if (v.ended || gs.outcome !== 'ongoing') {
    const winner = v.ended?.startsWith('forfeit') ? (v.ended === 'forfeitX' ? 'O' : 'X') : (v.ended ?? gs.outcome);
    status = winner === v.you ? 'You win!' : 'Your friend wins.';
  } else status = myTurn ? `Your move (${v.you})` : "Friend's move";

  return (
    <main class="play">
      <p class="status" aria-live="polite">
        {status}
      </p>
      {v.error && (
        <p class="error" role="alert">
          {v.error}
        </p>
      )}
      {v.code && !v.you && (
        <div class="lobby card">
          <p class="eyebrow">Room code</p>
          <p class="code">{v.code}</p>
          <button type="button" class="btn wide with-icon" onClick={share}>
            {copied ? <CheckIcon /> : <ShareIcon />}
            {copied ? 'Link copied' : 'Share link'}
          </button>
          <p class="muted">Your friend opens the link, or types the code in Join with Code.</p>
        </div>
      )}
      {v.you && (
        <>
          <Board moves={v.moves} state={gs} playable={playable} onPlay={play} />
          {left !== null && !v.ended && (
            <div class="card">
              <p>
                Waiting for your friend to come back… {Math.floor(left / 60)}:{String(left % 60).padStart(2, '0')}
              </p>
              <button
                type="button"
                class="btn with-icon"
                disabled={left > 0}
                onClick={() => v.code && sock.current?.send({ action: 'claimForfeit', code: v.code })}
              >
                <TrophyIcon />
                Claim the win
              </button>
            </div>
          )}
          {(v.ended || gs.outcome !== 'ongoing') && (
            <div class="end-actions">
              <button
                type="button"
                class="btn wide big-cta with-icon"
                disabled={v.rematchYou}
                onClick={() => v.code && sock.current?.send({ action: 'rematch', code: v.code })}
              >
                <RematchIcon />
                {v.rematchYou ? 'Waiting for your friend…' : v.rematchThem ? 'Accept rematch' : 'Rematch'}
              </button>
              <button type="button" class="btn wide ghost with-icon" onClick={() => navigate('/')}>
                <HomeIcon />
                Home
              </button>
            </div>
          )}
        </>
      )}
    </main>
  );
}
