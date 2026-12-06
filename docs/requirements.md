# Requirements

## 1. What we are building

A website for playing **Ultimate TicTacToe** (also called Meta TicTacToe or TicTacTicTacToe). It works well on phones and desktops, loads fast, and costs almost nothing to run when nobody is playing.

You can play:

- against the computer, at four levels, or
- against a friend online, by sharing a short room code or link, or
- against a friend on the same device.

## 2. Who it is for

| Player | What they want | What serves them |
|---|---|---|
| New to the game | Learn the rules without reading a wall of text | Animated rules tour, Easy level, hints, undo |
| Has played a few times | A fair game that is winnable | Medium level |
| Wants a challenge | A computer that punishes mistakes | Hard level |
| Has beaten Hard, or wants to study strong play | The strongest computer we can ship | Legend level |
| Wants to play a friend | Start a game in seconds, no sign-up | Room code and share link |

## 3. Rules of the game

The board is a 3×3 grid of small boards. Each small board is a 3×3 grid of cells, so there are 81 cells.

| # | Rule |
|---|---|
| R1 | X moves first. The first move can go anywhere. |
| R2 | The cell you play in picks the small board your opponent must play in next. For example, playing the top-right cell of any small board sends your opponent to the top-right small board. |
| R3 | If that small board is already **won or full**, your opponent may play in any open cell of any open board. |
| R4 | Three marks in a row (across, down, or diagonal) wins a small board. Once won, a small board is closed and takes no more moves. |
| R5 | A small board that fills up with no winner belongs to nobody. |
| R6 | Three won small boards in a row wins the game. |
| R7 | If every small board is closed and nobody has three in a row, the game is a draw. |

**Why R3 says "won or full".** A paper by Bertholon et al. ([arXiv 2006.02353](https://arxiv.org/abs/2006.02353)) proves X can always win, in at most 43 moves, under a different rule: there, you must still play inside a won board if it has free cells. That proof needs X to keep sending O into the won center board. Under our rule a won board closes, so the proof does not apply. Nobody has solved our version, though X may still have some edge from moving first. We chose this rule because it makes the game more open and more fun.

## 4. Functional requirements

### Playing the computer

| # | Requirement |
|---|---|
| F1 | The player picks a level (Easy, Medium, Hard, Legend) and picks X or O. |
| F2 | **Easy** suits adults new to the game. It takes a small-board win when it sees one, blocks the player's small-board win half the time, and otherwise plays at random. It ignores where its move sends the player. |
| F3 | **Medium** suits returning players. It scores each legal move: wins, blocks, centers and corners score up; sending the player to a board they can win at once, or to a free choice, scores down. It plays the best-scoring move, except 15% of the time it plays a random one. |
| F4 | **Hard** suits players who want a challenge. It runs a tree search (Monte Carlo Tree Search) for about 1 second per move. |
| F5 | **Legend** suits players who have beaten Hard. A small neural net, trained in-house, guides a tree search that also proves forced wins and losses. It keeps its search between moves and thinks for about 3 seconds. It plays the same way as X or as O. If the net can't load, it falls back to MCTS-Solver. |
| F13 | Undo works on every computer level, one move back at a time. Not online. |
| F14 | A hint button shows a good move: Hard's search vs Easy/Medium, Legend's search vs Hard/Legend. |
| F15 | A game against the computer survives a page refresh. |

### Playing a friend online

| # | Requirement |
|---|---|
| F6 | A player creates a room and gets a 6-character code and a share link. The friend joins by typing the code or opening the link. X and O are assigned at random. |
| F7 | The server checks every move. A client cannot cheat by sending an illegal move. |
| F8 | A player who refreshes or loses signal can rejoin within **5 minutes**. Their opponent sees a countdown. After 5 minutes the waiting player wins. |
| F9 | After a game, a rematch button starts a new game with X and O swapped. |
| F16 | The share button opens the phone's share menu where available. Otherwise it copies the link. |

### Everyone

| # | Requirement |
|---|---|
| F9b | Two people can play on one device (pass and play). |
| F10 | The home screen has four buttons: Play vs Computer, Play a Friend, Join with Code, Pass and Play. The board fits on one screen. The small board you must play in glows. The last move is marked. Moves work by tap, click, or keyboard. |
| F11 | Light and dark themes. The site follows the device setting at first. A toggle overrides it and is remembered. |
| F12 | First-time visitors see a short animated rules tour (5 steps, with Next and Skip). It can be replayed from How to Play. |
| F17 | Phones vibrate briefly on each move, where the browser supports it. |
| F18 | The site can be installed as an app. Playing the computer works offline. |
| F19 | After a game, players can step through the moves. |

## 5. Quality requirements

| # | Requirement | Target | Why this number |
|---|---|---|---|
| N1 | First load size | ≤ 150 KB gzipped, including the engine | On Lighthouse's mobile test link (~1.6 Mbit/s), 150 KB downloads in about 0.75 s. The engine is ~12.6 KB today. |
| N2 | Screen sizes | 360 px wide phones up to desktop, portrait and landscape | 360 px is the narrowest common phone width. |
| N3 | Accessibility | Full keyboard play, screen-reader labels on every cell, colors pass contrast checks | Anyone should be able to play. |
| N4 | Privacy | No accounts, no personal data. Rooms delete themselves 24 hours after the last move. | We store only what a live game needs. |
| N5 | Cost | About $0.50/month idle plus the domain. Grows with use, not with time. | Every server part is pay-per-use. |
| N6 | Bill safety | The WebSocket API is capped at 50 messages/s (bursts of 100) | See [design-low-level.md](design-low-level.md#54-throttling). We chose not to add a budget alert. |
| N7 | Operations | No servers to patch. Deploys run on every push to `main`. | One person runs this as a hobby. |

## 6. Out of scope for version 1

- Quick-match queue (needs many players online at once)
- Leaderboard and ratings (need accounts and anti-cheat)
- Accounts and sign-in
- Chat
- Sound, emoji reactions, spectators, online turn timer, mistake review, win statistics, other languages (candidates for later; see [features.md](features.md#later))

## 7. Constraints

- Hosted on AWS. Domain bought through Route 53. Infrastructure written in CDK.
- Rules and computer players written once in Rust and shared by the browser and the server.
- Deploys through GitHub Actions with no stored AWS keys.

## 8. Open questions

| # | Question | How we will close it |
|---|---|---|
| O2 | How fast is the engine on a mid-range phone? | Run the WASM benchmark on a real Android phone and an iPhone. Then tune the Hard and Legend time limits. |
| O3 | Are Easy's 50% block rate and Medium's 15% random rate right? | Playtests with new and returning players. Target win rates are in [features.md](features.md#computer-levels). |
| O4 | One live stage, or a test stage plus live? | Decide before writing the GitHub Actions workflow. |
| O7 | ~~Is a small neural net worth adding to Legend?~~ | Closed: yes. 81–83% over 400 games vs MCTS-Solver. See `ultimate-tictactoe/research/nn-experiment-results.md`. |
