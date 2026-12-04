import { useEffect, useState } from 'preact/hooks';
import { LEVELS, normalizeCode, type Level, type Side } from '../game';
import { roomActive } from '../online';
import { go, navigate } from '../router';
import { savedGame, seats, type SavedGame } from '../storage';

// Inline icons: emoji render differently (or not at all) across devices.
function ComputerIcon() {
  return (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="3" y="4" width="18" height="12" rx="2" />
      <path d="M8 20h8M12 16v4" />
    </svg>
  );
}

function FriendsIcon() {
  return (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0" />
      <circle cx="17" cy="9" r="2.8" />
      <path d="M16 14.2a5 5 0 0 1 5.5 4.8" />
    </svg>
  );
}

function ResumeIcon() {
  return (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M3 12a9 9 0 1 0 3-6.7" />
      <path d="M3 3v5h5" />
      <path d="M10 9l5 3-5 3z" fill="currentColor" />
    </svg>
  );
}

function resumeHref(g: SavedGame): string {
  if (g.kind === 'online') return `/r/${g.code}`;
  return g.kind === 'local' ? '/play/local?resume=1' : '/play/computer?resume=1';
}

function resumeLabel(g: SavedGame): string {
  if (g.kind === 'online') return `friend, room ${g.code}`;
  if (g.kind === 'local') return 'pass and play';
  return `vs ${LEVELS.find((l) => l.id === g.level)?.name ?? 'computer'}`;
}

/** The saved game to offer. Online games show only after the server says the room is still on. */
function useResumable(): SavedGame | null {
  const [saved] = useState(() => savedGame.get());
  const [confirmed, setConfirmed] = useState<SavedGame | null>(saved && saved.kind !== 'online' ? saved : null);
  useEffect(() => {
    if (saved?.kind !== 'online') return;
    const drop = () => savedGame.clearIf((g) => g.kind === 'online' && g.code === saved.code);
    const token = seats.get(saved.code);
    if (!token) return drop();
    let live = true;
    roomActive(saved.code, token).then((active) => {
      if (!live) return;
      if (active) setConfirmed(saved);
      else drop();
    });
    return () => void (live = false);
  }, []);
  return confirmed;
}

export function Home() {
  const saved = useResumable();
  return (
    <main class="home">
      <h1>
        Ultimate <span class="mark-X">Tic</span>
        <span class="mark-O">Tac</span>Toe
      </h1>
      <p class="lede">Nine boards. Every move picks where your opponent plays next.</p>
      {saved && (
        <a class="btn wide with-icon continue" href={resumeHref(saved)} onClick={go(resumeHref(saved))}>
          <ResumeIcon />
          <span>
            Continue your game <span class="sub">· {resumeLabel(saved)}</span>
          </span>
        </a>
      )}
      <nav class="menu">
        <a class="btn wide with-icon" href="/play/setup" onClick={go('/play/setup')}>
          <ComputerIcon />
          Play vs Computer
        </a>
        <a class="btn wide with-icon" href="/r/new" onClick={go('/r/new')}>
          <FriendsIcon />
          Play a Friend
        </a>
        <a class="btn wide ghost" href="/join" onClick={go('/join')}>
          Join with Code
        </a>
        <a class="btn wide ghost" href="/play/local" onClick={go('/play/local')}>
          Pass and Play
        </a>
      </nav>
    </main>
  );
}

export function Setup() {
  const [level, setLevel] = useState<Level>('easy');
  const [side, setSide] = useState<Side | 'random'>('X');
  const start = () => {
    const s = side === 'random' ? (Math.random() < 0.5 ? 'X' : 'O') : side;
    navigate(`/play/computer?level=${level}&side=${s}`);
  };
  return (
    <main class="setup">
      <h2>Play vs Computer</h2>
      <fieldset>
        <legend>Level</legend>
        {LEVELS.map((l) => (
          <label key={l.id} class={`choice${level === l.id ? ' on' : ''}`}>
            <input type="radio" name="level" checked={level === l.id} onChange={() => setLevel(l.id)} />
            <strong>{l.name}</strong>
            <span>{l.blurb}</span>
          </label>
        ))}
      </fieldset>
      <fieldset>
        <legend>Play as</legend>
        <div class="row">
          {(['X', 'O', 'random'] as const).map((s) => (
            <label key={s} class={`choice compact${side === s ? ' on' : ''}`}>
              <input type="radio" name="side" checked={side === s} onChange={() => setSide(s)} />
              <strong class={s === 'random' ? '' : `mark-${s}`}>{s === 'random' ? 'Random' : s}</strong>
              <span>{s === 'X' ? 'goes first' : s === 'O' ? 'goes second' : 'surprise me'}</span>
            </label>
          ))}
        </div>
      </fieldset>
      <button type="button" class="btn wide" onClick={start}>
        Start
      </button>
    </main>
  );
}

export function Join() {
  const [raw, setRaw] = useState('');
  const [bad, setBad] = useState(false);
  const submit = (e: Event) => {
    e.preventDefault();
    const code = normalizeCode(raw);
    if (!code) return setBad(true);
    navigate(`/r/${code}`);
  };
  return (
    <main class="join">
      <h2>Join with Code</h2>
      <form onSubmit={submit}>
        <label for="code">Room code</label>
        <input
          id="code"
          class="code-input"
          value={raw}
          maxLength={6}
          autoComplete="off"
          autoCapitalize="characters"
          spellcheck={false}
          placeholder="K7Q2XM"
          aria-invalid={bad}
          aria-describedby={bad ? 'code-err' : undefined}
          onInput={(e) => {
            setRaw((e.target as HTMLInputElement).value);
            setBad(false);
          }}
          autoFocus
        />
        {bad && (
          <p id="code-err" class="error">
            That doesn't look like a room code.
          </p>
        )}
        <button type="submit" class="btn wide">
          Join
        </button>
      </form>
    </main>
  );
}
