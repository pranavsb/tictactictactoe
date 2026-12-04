import { useState } from 'preact/hooks';
import { ThemeToggle } from './components/ThemeToggle';
import { Tour } from './components/Tour';
import type { Level, Side } from './game';
import { go, useRoute } from './router';
import { Home, Join, Setup } from './screens/Home';
import { Play } from './screens/Play';
import { Room } from './screens/Room';
import { savedGame, tour } from './storage';

const LEVEL_IDS: Level[] = ['easy', 'medium', 'hard', 'legend'];

function Screen() {
  const { path, query } = useRoute();
  if (path === '/play/setup') return <Setup />;
  const saved = query.get('resume') ? savedGame.get() : null;
  if (path === '/play/local') {
    const moves = saved?.kind === 'local' ? saved.moves : [];
    return <Play key={`local-${moves.length}`} mode="local" level="easy" human="X" initialMoves={moves} />;
  }
  if (path === '/play/computer') {
    if (saved?.kind === 'computer')
      return <Play key="resume" mode="computer" level={saved.level} human={saved.human} initialMoves={saved.moves} />;
    const level = LEVEL_IDS.find((l) => l === query.get('level')) ?? 'easy';
    const human: Side = query.get('side') === 'O' ? 'O' : 'X';
    return <Play key={`${level}-${human}`} mode="computer" level={level} human={human} />;
  }
  if (path === '/join') return <Join />;
  const room = path.match(/^\/r\/([A-Za-z0-9]+)$/);
  // One Room instance across /r/new -> /r/CODE, so the socket stays open.
  if (room) return <Room key="room" initialCode={room[1] === 'new' ? 'new' : room[1].toUpperCase()} />;
  return <Home />;
}

export function App() {
  const [showTour, setShowTour] = useState(() => !tour.seen());
  const close = () => {
    tour.markSeen();
    setShowTour(false);
  };
  return (
    <>
      <header class="top">
        <a href="/" class="brand" aria-label="TicTacTicTacToe, home" onClick={go('/')}>
          <span class="mark-X">Tic</span>
          <span class="mark-O">Tac</span>
          <span class="mark-X">Tic</span>
          <span class="mark-O">Tac</span>
          <span>Toe</span>
        </a>
        <div class="row">
          <button type="button" class="icon-btn" aria-label="How to play" title="How to play" onClick={() => setShowTour(true)}>
            ?
          </button>
          <ThemeToggle />
        </div>
      </header>
      <Screen />
      {showTour && <Tour onClose={close} />}
    </>
  );
}
