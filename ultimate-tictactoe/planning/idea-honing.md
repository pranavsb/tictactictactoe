# Idea Honing

Context: greenfield project. No Spec Studio target (no existing code).

## Brainstorm (agent, round 1)

- v1 modes: vs computer (Easy/Medium/Hard/Legend, pick X or O), vs friend online (room code + share link, random X/O), pass-and-play on one device (cheap add).
- Quick match queue and leaderboard: defer. Both need accounts or identity, anti-cheat, and enough players online. Revisit after launch.
- Legend: Ultimate TTT is not practically solvable. Legend = strongest search (MCTS or alpha-beta) with a big time budget, near-perfect, not provably optimal.
- AI runs in the browser (Web Worker). No server cost, works offline.
- Online: small WebSocket server, server checks every move. Rooms expire.
- UI: one screen board, next-allowed board highlighted, last move marked, works by tap and click. Static site, small bundle.

## Q1
When a player is sent to a board that is already won or full, what happens?
Common rule: they may play in any open board.

**Answer:** Usual rule: you play anywhere. User asked me to read https://arxiv.org/pdf/2006.02353 for rules and the Legend strategy.

## Finding: the paper uses a different rule (Bertholon et al., 2020)

- Paper rule: you are sent to field j if field j has ANY free spot, even if field j is already won. Only a FULL field lets you play anywhere. Marks in a won field change nothing.
- Usual rule (user's pick): a won OR full field is closed; being sent there lets you play anywhere.
- Under the paper rule, X has a proven forced win in at most 43 moves; O can last at least 29 moves. The optimal first move is a "double" (i,i); if O replies (i,j), X must reply (j,i).
- The forced win (open (4,4); then always play (j,4); then the field-0/field-8 squeeze) depends on X being sent back into field 4 after it is won. Under the usual rule, field 4 closes once won, so this proof does not apply. The usual-rule game has no known solution.
- Correction to round 1: under the paper rule the game IS solved for X; my earlier "cannot be solved" holds only for the usual rule.

Paper text saved at research/uttt-paper-notes.md.

## Q2
Which rule set should the game use, given the paper's forced win for X?

**Answer:** Legend must play the paper's optimal strategy whether the computer is X or O. Hard should use tree search. Design Easy and Medium too. Audience: Easy = adults new to the game; Hard = players who have played several times and want a challenge; Legend = people who want to learn optimal play or have already beaten Hard.

## Difficulty design (agent proposal)

Shared engine: one rules module (move list, apply move, winner check). Small boards stored as 9-bit masks per player, so moves and win checks are cheap. All AI runs in a Web Worker.

| Level | Who | How it picks a move | Target human win rate (tune in playtests) |
|---|---|---|---|
| Easy | New adults | Takes a small-board win if one exists; blocks a small-board threat half the time; else random. Ignores where it sends you. | ~70-80% for a new player |
| Medium | Played a few times | Scores each move: small-board win, block, center/corner value, penalty for sending you to a board you can win now or to a free choice. Plays the top move, random 15% of the time. | ~50% for a returning player |
| Hard | Wants a challenge | MCTS (Monte Carlo Tree Search: random playouts, keep the best branch) with a ~1 s budget. | Hard to beat; strong players win sometimes |
| Legend X | Learners / Hard beaters | Paper script: (4,4) opening, middle squeeze, field 0/8 endgame. Proven win. | 0% |
| Legend O | Learners / Hard beaters | Paper has no optimal O, only a delay rule (send X to a board with no X; lasts >= 29 moves). Use the delay rule early, then deep MCTS (~3 s) to punish mistakes. | Low; perfect X always wins |

Numbers are starting points, not measured. Close the gap: build Hard/Legend, measure playouts per second on a mid-range phone, then play-test win rates.

## Conflict found
The paper's X script is only proven under the paper rule (must play in a won field if it has free spots). Under the usual rule (won field is closed) the script breaks in the opening: O wins field 4, it closes, and X loses control of where O plays. So "Legend plays the paper's optimal strategy" needs the paper rule.

## Q3
Switch the whole game to the paper rule so Legend can play the proven strategy?

**Answer:** No. Keep the usual rule: being sent to a won (or full) board means you play anywhere open. User finds it more fun and expects it removes the paper's forced win.

**Agent note:** Correct that the paper's proof no longer applies (its opening needs O to keep playing in won field 4). That does not prove the game is fair; no solution is known for this rule. X may still have an edge.

**Legend (revised):** strongest search, not a proven script.
- MCTS with a longer budget (~3 s vs ~1 s for Hard), reusing its tree between moves.
- Exact search once few empty cells remain, so it never misplays an endgame.
- Same algorithm for X and O.
- Numbers to be tuned by measuring on a mid-range phone.

## Q4
Online games: if a player refreshes or loses signal, should they be able to rejoin the same game?

**Answer:** Yes, rejoin within a few minutes.

**Agent proposal (defaults, user may change):**
- On joining, the server gives each player a secret seat token, saved in the browser (localStorage). Rejoin = same room link + token.
- Rejoin window: 5 minutes. Why 5: covers a refresh (seconds), a tunnel or app switch (1-2 min), with margin; longer keeps dead rooms open.
- While waiting, the opponent sees "Waiting for X to come back" and a countdown.
- After 5 minutes the opponent wins by forfeit. No leaderboard, so this only ends the game cleanly.
- The server holds the full game state, so the rejoining player gets the board exactly as it was.

## Q5
Where do you want to host the site and the game server?

**Answer:** AWS. Buy the domain in Route 53, CDK for infrastructure. Thinking TypeScript, maybe Rust WASM on the client. DynamoDB + API Gateway + Lambda on the server. Must be cheap, hands-free, and scale if it takes off.

## Tech stack (agent proposal)

| Part | Pick | Why |
|---|---|---|
| Domain + DNS | Route 53 | User's choice. Hosted zone ~$0.50/month |
| Site | S3 (private) + CloudFront + ACM cert (us-east-1) | Static files, global cache, free HTTPS |
| Front end | Vite + TypeScript + Preact (~4 KB) | Small bundle; board is 81 buttons |
| AI | Web Worker, TypeScript first | See Q6 |
| Realtime | API Gateway WebSocket API | Pay per message and connection minute, no servers |
| Logic | Lambda, Node LTS, ARM64, one function | Shares the rules module with the client |
| State | DynamoDB on-demand, one table, TTL | Pay per request; TTL clears old rooms |
| Infra | CDK (TypeScript), one app, two stacks (site, game) | User's choice |
| Cost guard | API Gateway throttling (budget alert dropped by user) | Caps a runaway bill |

### Design details
- Server is the referee: Lambda checks every move with the shared rules module.
- Two moves at once: DynamoDB conditional write on a game version number; the loser of the race gets an error.
- Room code: 6 characters from a 31-letter set (no 0/O/1/I/L), 31^6 ~ 887M codes. Conditional put prevents a clash.
- API Gateway WebSocket limits: 10 min idle timeout, 2 h max connection. Client sends a ping every ~5 min; a dropped socket uses the 5-minute rejoin.
- Forfeit timer: no background timer. Store `disconnectedAt`. The waiting player's client asks to claim the win after 5 min; Lambda checks the time. DynamoDB TTL is not used for this because TTL deletes can lag by up to days.
- Seat tokens stored hashed in DynamoDB.
- No WAF at first (fixed monthly fee); throttling covers abuse for now.

### Rough cost (unverified; check AWS pricing pages)
- Idle: ~$0.50/month hosted zone + domain (~$13-15/year for .com).
- 1,000 online games/day: ~60 moves/game, each move ~3 messages (1 in, 2 out) -> ~5.4M messages/month -> ~$5.4 at $1/M. Connection minutes, Lambda, DynamoDB: ~$1-3 combined. Total ~$8-10/month.
- Games vs computer cost only CloudFront traffic (free tier 1 TB/month).

## Q6
AI language: TypeScript for all levels, or Rust compiled to WASM for Hard and Legend?

**Answer:** Skip the budget alert. User likes Rust, is not very familiar with TypeScript. Asked: are Rust animations and tooling mature, or could they be dead in 5 years? If painful, go TypeScript everywhere.

## Rust tooling check (GitHub API, 2026-12-03)

| Tool | Status |
|---|---|
| wasm-bindgen (Rust <-> JS glue) | wasm-bindgen/wasm-bindgen, active (push 2026-12-02), 9.2k stars, release 0.2.130 on 2026-10-30. Moved out of the archived rustwasm org. |
| wasm-pack (build + package) | wasm-bindgen/wasm-pack, active (push 2026-12-03), 7.3k stars |
| AWS Lambda Rust runtime | aws/aws-lambda-rust-runtime, AWS-owned, active, lambda_runtime v1.5.0 on 2026-10-21 |
| cargo-lambda + cargo-lambda-cdk | active (pushes Nov 2026); CDK construct builds Rust Lambdas |
| Leptos (full Rust UI) | active, 21.6k stars |

Animations: not a Rust job in either plan. The browser does them with CSS (placing a mark, glowing the next board, a win line).

Agent recommendation: Rust core, thin TypeScript shell.
- One Rust crate: rules + all four AIs. Built to WASM for the browser; built native for the Lambda referee. Rules written once.
- TypeScript only for the UI (Preact, small) and CDK.
- Not a full Rust UI (Leptos/Yew): bigger download, smaller ecosystem, no gain for an 81-button board.
- Risk: two toolchains (cargo + npm). Rust Lambda runs on the provided.al2023 runtime with fast cold starts.

## Q7
Go with a Rust core (rules + AI + Lambda) and a thin TypeScript UI and CDK?

**Answer:** Yes. Rust core (rules + AI, WASM in browser, native in Lambda), thin TypeScript + Preact UI, CDK in TypeScript.

## Coverage check

| Area | Status |
|---|---|
| Problem & Motivation | Provided in input |
| Scope & Boundaries | Covered (no queue, no leaderboard, no accounts) |
| Functional Requirements | Covered |
| API & Data Model | Covered at proposal level; details in design |
| Non-Functional Requirements | Gap: load size, screen sizes, accessibility, privacy |
| Backward Compatibility & Deployment | Gap: how code gets deployed |
| Edge Cases & Failure Modes | Covered (rejoin, forfeit, move races, drawn boards) |
| Constraints & Dependencies | Covered (cheap, hands-free, AWS) |

## Q8 (NFR gap)
Accept these quality targets?
- First load <= 150 KB gzipped, including the rules/AI WASM. Why: Lighthouse's mobile test link is ~1.6 Mbit/s, so 150 KB takes ~0.75 s to download. WASM size not yet measured.
- Works from 360 px wide phones up to desktop; portrait and landscape.
- Playable by keyboard; cells have screen-reader labels; colors pass contrast checks.
- No accounts; no personal data stored; rooms deleted by TTL 24 h after last move.

**Answer:** Yes, use these targets.

## Q9 (deployment gap)
How should code get deployed?
- GitHub Actions on push to main: builds Rust + UI, runs tests, runs `cdk deploy`. Uses an OIDC role (no stored AWS keys). Free for public repos; 2,000 free minutes/month for private.
- Manual `cdk deploy` from the laptop.
- AWS CodePipeline: all in AWS, small monthly cost.

**Answer:** GitHub Actions on push to main.

## Coverage check (final)

| Area | Status |
|---|---|
| Problem & Motivation | Provided in input |
| Scope & Boundaries | Covered |
| Functional Requirements | Covered |
| API & Data Model | Covered (details in design) |
| Non-Functional Requirements | Covered (Q8) |
| Backward Compatibility & Deployment | Covered (Q9); greenfield, no compatibility concerns |
| Edge Cases & Failure Modes | Covered |
| Constraints & Dependencies | Covered |

---

# Refined Requirements Summary

## Problem
Build a light, mobile- and desktop-friendly website to play Ultimate TicTacToe (9x9: 3x3 small boards of 3x3 cells) against the computer or a friend online.

## Rules
- R1. X moves first. Your move's cell position sends the opponent to the matching small board.
- R2. If that board is won or full, the opponent may play in any open cell on any open board. (Usual rule, not the paper's rule.)
- R3. Three in a row wins a small board. Three won small boards in a row wins the game. A full small board with no winner counts for nobody. A finished game with no three-in-a-row of boards is a draw.

## Functional requirements
- F1. Vs computer: Easy, Medium, Hard, Legend. Player picks X or O.
- F2. Easy (new adults): takes a small-board win, blocks half the time, else random; ignores where it sends you.
- F3. Medium (returning players): scored moves (wins, blocks, center/corner, avoid sending opponent to a winnable board or a free choice); random 15% of the time.
- F4. Hard (wants a challenge): MCTS, ~1 s per move.
- F5. Legend (learners, Hard beaters): MCTS ~3 s per move, tree reused between moves, exact search near the end. Same for X and O. Paper's forced win does not apply under R2.
- F6. Online vs friend: create a room, get a 6-character code and a share link; friend joins by code or link. X/O assigned at random.
- F7. Server checks every online move.
- F8. Rejoin: refresh or signal loss can rejoin within 5 minutes using a seat token saved in the browser; opponent sees a countdown; after 5 minutes the opponent wins by forfeit.
- F9. Rematch button (swaps X and O). Pass-and-play on one device.
- F10. UI: home with Vs Computer / Play a Friend / Join with Code; one-screen board; next allowed board glows; last move marked; tap and click; CSS animations.
- Out of scope: quick match queue, leaderboard, accounts, chat.

## Non-functional requirements
- N1. First load <= 150 KB gzipped, including WASM.
- N2. 360 px phones to desktop, portrait and landscape.
- N3. Keyboard play, screen-reader labels, contrast checks.
- N4. No accounts, no personal data; rooms removed by DynamoDB TTL 24 h after last move.
- N5. Cheap when idle (~$0.50/month + domain), scales on demand; API Gateway throttling as the cost guard (no budget alert).

## Tech stack
- Rust crate: rules + all AIs. WASM (wasm-bindgen / wasm-pack) in a Web Worker; native in Lambda.
- TypeScript + Preact + Vite UI; CDK in TypeScript.
- Route 53 domain, S3 + CloudFront + ACM; API Gateway WebSocket API; Rust Lambda (ARM, cargo-lambda-cdk); DynamoDB on-demand single table.
- GitHub Actions on push to main, AWS access via OIDC role.

## Technical constraints
- API Gateway WebSocket: 10 min idle timeout, 2 h max connection -> client ping every ~5 min; reconnect via rejoin.
- Move races: DynamoDB conditional write on a game version.
- Forfeit: no background timer; client claims after 5 min, Lambda checks `disconnectedAt`.

## Open questions for research / design
- O1. Real WASM size of the Rust crate (opt-level "z", wasm-opt) vs the 150 KB budget.
- O2. MCTS playouts per second on a mid-range phone; tune the Hard/Legend budgets and test win rates.
- O3. Medium/Easy numbers (50% block, 15% random) need playtests.
- O4. One stage (prod) or beta + prod in the GitHub Actions flow.
- O5. Exact WebSocket message shapes and the DynamoDB item layout.
- O6. Room code length/alphabet confirmed (6 chars, 31 letters).


---

## Q10
User asked what Preact is. Agent explained: ~4 KB React-compatible UI library (components as functions returning JSX).

**Answer:** Keep Preact. Move on to design. Also think of more features, e.g. dark theme with a light/dark toggle.

## Feature brainstorm (agent, round 2)

Proposed v1 (all run in the browser, near-zero server cost, small size):

| # | Feature | Notes |
|---|---|---|
| V1 | Light/dark theme | Follows the device setting at first; toggle saved in the browser |
| V2 | How-to-play screen | Short rules with pictures; first-visit tip |
| V3 | Undo vs computer | Easy and Medium only, so Hard/Legend stay honest |
| V4 | Hint button vs computer | Asks Hard's AI for a good move; helps learners |
| V5 | Resume vs-computer game after refresh | Saved in the browser |
| V6 | Share sheet for room links | Phone share menu where supported, else copy button |
| V7 | Vibrate on move (phones) | Free; Android only, iPhone Safari ignores it |
| V8 | Install as app + offline vs computer (PWA) | Service worker caches the site |
| V9 | Move history + replay after a game | Step through the moves |

Later (not v1): sound effects, emoji reactions, spectators, online turn timer, blunder review, local win stats, other languages.

## Q11
Accept this v1 feature list?

**Answer:** Make the first-visit rules tip animated for easy understanding.

**Agent proposal (V2 revised): animated first-visit tour**
1. A mark lands in a cell.
2. An arrow shows its spot sends the opponent to the matching board, which glows.
3. Three in a row wins a small board; it turns into one big X.
4. Three won boards in a row wins the game; a line draws across.
5. Sent to a won or full board: every open board glows ("play anywhere").
- Each step is a ~3 s looping CSS/SVG animation on a mini board, with Next and Skip.
- Shown once; replay from How to play.
- Follows the device's "reduce motion" setting (shows still pictures instead).
- Size: SVG + CSS, a few KB; no animation library.

## Q12
Accept the v1 feature list with this animated tour?

**Answer:** Yes, lock the list and start design.

## Refined Requirements Summary — addendum (2026-12-03)
Adds to F1-F10 above:
- F11. Light/dark theme; follows device setting by default; toggle saved in the browser.
- F12. Animated first-visit rules tour (5 steps, CSS/SVG, Next/Skip, reduce-motion fallback); replay from How to play.
- F13. Undo vs computer on Easy and Medium only.
- F14. Hint button vs computer (uses Hard's AI).
- F15. Resume a vs-computer game after refresh (saved in the browser).
- F16. Share room link via the phone share menu, else copy button.
- F17. Vibrate on move where supported.
- F18. Install as app (PWA); vs computer works offline.
- F19. Move history and replay after a game.
- Later: sound, emoji reactions, spectators, online turn timer, blunder review, local stats, other languages.

