import { useState } from 'preact/hooks';
import { LEVELS, normalizeCode, type Level, type Side } from '../game';
import { go, navigate } from '../router';
import { savedGame } from '../storage';

export function Home() {
  const saved = savedGame.get();
  return (
    <main class="home">
      <h1>
        Ultimate <span class="mark-X">Tic</span>
        <span class="mark-O">Tac</span>Toe
      </h1>
      <p class="lede">Nine boards. Every move picks where your opponent plays next.</p>
      {saved && (
        <a class="btn wide" href="/play/computer?resume=1" onClick={go('/play/computer?resume=1')}>
          Continue your game
        </a>
      )}
      <nav class="menu">
        <a class="btn wide" href="/play/setup" onClick={go('/play/setup')}>
          Vs Computer
        </a>
        <a class="btn wide" href="/r/new" onClick={go('/r/new')}>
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
    savedGame.set(null);
    navigate(`/play/computer?level=${level}&side=${s}`);
  };
  return (
    <main class="setup">
      <h2>Vs Computer</h2>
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
            <label key={s} class={`choice small${side === s ? ' on' : ''}`}>
              <input type="radio" name="side" checked={side === s} onChange={() => setSide(s)} />
              <strong class={s === 'random' ? '' : `mark-${s}`}>{s === 'random' ? 'Random' : s}</strong>
              <span>{s === 'X' ? 'moves first' : s === 'O' ? 'moves second' : 'surprise me'}</span>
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
