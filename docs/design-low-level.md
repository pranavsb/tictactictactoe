# Low-level design

Each section is marked **Built** (in the repo and tested) or **Designed** (agreed, not written yet).

## 1. Repository layout

```
Cargo.toml                    Rust workspace
crates/
  engine/                     Rules (built). Computer players go here next.
  game-server/
    src/lib.rs                Handler shared by Lambda and the local gateway
    src/protocol.rs           WebSocket message types
    src/store.rs              DynamoDB access
    src/aws.rs                SDK client setup
    src/bin/game-server.rs    Lambda entry point
    src/bin/local-gateway.rs  Local stand-in for API Gateway (dev only)
    tests/local_smoke.rs      End-to-end test over a real WebSocket
    tests/events/             Sample API Gateway events
infra/                        CDK app (TypeScript)
  bin/app.ts                  Wires the three stacks
  lib/{site,game,deploy}-stack.ts
  lib/config.ts               Reads -c settings
  test/stacks.test.ts         Template checks
scripts/
  emulator.sh                 Start / stop / env for AWS Emulator
  emulator/Dockerfile         Builds the emulator image
  local-test.sh               Server end-to-end test
  emulator-deploy-test.sh     Deploys all CDK stacks into the emulator
crates/engine-wasm/            WASM bindings for the browser
web/                          Preact app (src/, e2e/ browser tests)
docs/                         These documents
```

## 2. Engine — **Built**

### 2.1 Coordinates

A move is one byte: `board * 9 + cell`, both 0–8, counted left to right, top to bottom.

```
small boards        cells inside each board
 0 | 1 | 2           0 | 1 | 2
---+---+---         ---+---+---
 3 | 4 | 5           3 | 4 | 5
---+---+---         ---+---+---
 6 | 7 | 8           6 | 7 | 8
```

Move `38` is board 4 (center), cell 2 (top-right). It sends the opponent to board 2.

### 2.2 Board state

Each small board is a 9-bit mask per player, so all checks are a few bit operations.

| Field | Type | Meaning |
|---|---|---|
| `cells` | `[[u16; 9]; 2]` | Per player, per small board: bit `c` set means that player holds cell `c` |
| `won` | `[u16; 2]` | Per player: bit `b` set means that player won small board `b` |
| `closed` | `u16` | Bit `b` set means board `b` is won or full |
| `forced` | `Option<u8>` | The cell of the last move, so the board the next player is sent to |
| `turn` | `Player` | X or O |
| `outcome` | `Outcome` | `Ongoing`, `Win(Player)` or `Draw` |

The whole board is under 50 bytes and `Copy`, so search copies it freely.

The eight winning lines are fixed masks: rows `0x007 0x038 0x1C0`, columns `0x049 0x092 0x124`, diagonals `0x111 0x054`. A mask has a line when `mask & line == line`.

### 2.3 Applying a move

```
is_legal(mv):
  mv < 81, game ongoing
  board = mv / 9
  if forced board is set and not closed: board must equal it
  else: board must not be closed
  cell must be empty

apply(mv):
  set cell bit for current player
  if that small board now has a line: mark won + closed; if won boards have a line: game won
  else if the small board is full: mark closed
  if every board is closed and nobody won: draw
  forced = cell; switch turn
```

The forced board is stored as the cell, not checked at once. `forced_board()` returns `None` when that board is closed, which is rule R3.

Public API: `Board::new`, `turn`, `outcome`, `forced_board`, `is_legal`, `play`, `from_moves`. `from_moves` replays a move list and reports the index of the first bad move. The server uses it to rebuild a game from storage.

### 2.4 Computer players — **Built** (`crates/engine/src/ai.rs`)

Search nodes are capped at 1.5M (20 bytes each, about 30 MB) so a phone tab stays safe; after the cap the search keeps running without growing the tree.

All four live in the engine crate behind one function: `choose_move(board, level, time_budget, seed) -> u8`.

**Easy**

```
if a move wins a small board: play it
if the opponent could win a small board in the board we're in, and coin flip: block it
else: random legal move
```

**Medium** — one-step lookahead with a score per move:

| Feature | Score |
|---|---|
| Wins the game | +1000 |
| Wins a small board | +50 |
| Blocks an opponent small-board win | +40 |
| Takes the center cell | +6 |
| Takes a corner cell | +3 |
| Sends opponent to a board they can win at once | −45 |
| Sends opponent to a closed board (free choice) | −30 |

Plays the top score; 15% of the time plays a random legal move. The weights are starting points to tune in playtests (open question O3).

**Hard** — plain UCT Monte Carlo Tree Search:
- Select by UCB1 with exploration constant `c = 1.4` (≈ √2, the textbook value for win/loss rewards in [0, 1]).
- Expand all children at once. Play out at random to the end. Score win = 1, draw = 0.5, loss = 0.
- Pick the most-visited root child. Budget ~1 s.

**Legend** — neural-net PUCT plus the MCTS-Solver proof logic and tree reuse (`crates/engine/src/nn.rs`):
- Net: 199 sparse binary inputs → 256 → 32 → 32 (clipped ReLU), value head (tanh) and policy head (81 logits). 63,186 weights.
- Weights: `web/public/nets/legend-r1.i8`, int8 with one f32 scale per row; 64,592 bytes, 51,040 gzipped. Fetched by the worker on the first Legend move, cached by the service worker.
- Search: PUCT with prior from the policy head, leaf value from the value head, c_puct 1.0, first-play urgency = parent Q − 0.2. Proven wins and losses override Q as in MCTS-Solver. Settings were frozen before the 400-game test.
- Training: 1.6M positions from 200k self-play games labelled by MCTS-Solver, all in-house, CPU only. Details and reproduce steps: `ultimate-tictactoe/research/nn-experiment-results.md`.
- Fallback: if the weights fail to load, Legend runs MCTS-Solver below.

**MCTS-Solver** (Legend's fallback) — MCTS-Solver plus tree reuse:
- Same as Hard, plus each node carries `proven ∈ {win, loss, unknown}` for the player who moved into it.
- A child that ends the game with a win is proven at once. A node with any proven-win child is a proven loss for the player before it. A node whose children are all proven losses is a proven win.
- Selection never enters a proven-loss child and always takes a proven-win child.
- The search stops early when the root is proven.
- After each real move, the matching subtree becomes the new root, so earlier work is kept.
- Budget ~3 s.

**Measured** (prototype, one core of an Intel Xeon 8259CL at 2.5 GHz):

| Measure | Value |
|---|---|
| Random games/s, native | 387,233 |
| MCTS steps/s, native | ~330,000 |
| MCTS steps/s, WASM in Node (speed build) | ~260,000 |
| 3× search vs 1× search, 20 games | 13 wins, 1 loss, 6 draws |
| MCTS-Solver vs plain, equal time (100 ms), 40 games | 68% score |
| Smarter play-outs vs plain, equal time, 40 games | 52% score (no clear gain) |
| Engine WASM size, speed build, gzipped | ~12.6 KB (11.3 KB WASM + 1.3 KB JS glue) |

Phone speed is not measured yet. A guess of 3–5× slower gives Hard about 50,000–90,000 steps a move.

### 2.5 Browser worker — **Designed**

The web app talks to a Web Worker by messages:

| To worker | From worker |
|---|---|
| `{ type: "play", moves: number[], mv }` | `{ type: "state", board, legal: number[], outcome }` or `{ type: "illegal", reason }` |
| `{ type: "think", moves, level, ms }` | `{ type: "move", mv }` |
| `{ type: "hint", moves }` | `{ type: "hint", mv }` |

The worker loads the WASM once. Game state crosses as a move list, so the worker stays the single source of truth for the rules.

## 3. WebSocket protocol

All frames are JSON text, one object per frame. API Gateway routes every client message to `$default`; the `action` field picks the handler. Frames over **2,048 bytes** are refused with `BAD_REQUEST`. Real messages are under 200 bytes, so 2 KB leaves 10× headroom while keeping junk out of the handler.

### 3.1 Client → server

| Action | Fields | State |
|---|---|---|
| `ping` | — | Built |
| `createRoom` | — | Built |
| `joinRoom` | `code` (case-insensitive) | Built |
| `rejoin` | `code`, `seatToken` | Built |
| `move` | `code`, `mv` (0–80), `version` | Built |
| `claimForfeit` | `code` | Built |
| `rematch` | `code` | Built |
| `roomStatus` | `code`, `seatToken` | Built: answers `roomStatus { active }`; true only for a seated player in a started, ongoing, unexpired room |
| `resign` | `code` | Designed |

### 3.2 Server → client

| Type | Fields | State |
|---|---|---|
| `pong` | — | Built |
| `roomCreated` | `code`, `seatToken` | Built |
| `joined` | `code`, `seatToken` | Built |
| `gameStart` | `code`, `you` (`"X"`/`"O"`) | Built |
| `state` | `code`, `moves`, `version`, `outcome`, `you?`, `opponentConnected`, `disconnectedAt?`, `rematchYou`, `rematchThem` | Built |
| `roomStatus` | `code`, `active` | Built |
| `error` | `code`, `message` | Built |

Error codes: `BAD_REQUEST`, `ROOM_NOT_FOUND`, `ROOM_FULL`, `INTERNAL` (built); `NOT_YOUR_TURN`, `ILLEGAL_MOVE`, `STALE_VERSION`, `BAD_SEAT`, `TOO_EARLY` (designed).

Example:

```json
→ {"action":"joinRoom","code":"k7q2xm"}
← {"type":"joined","code":"K7Q2XM","seatToken":"Zq…43 chars…"}
← {"type":"gameStart","code":"K7Q2XM","you":"O"}
```

### 3.3 Room codes and seat keys

| Item | Value | Why |
|---|---|---|
| Code alphabet | `ABCDEFGHJKMNPQRSTUVWXYZ23456789` (31 characters) | Drops 0/O and 1/I/L, which people misread |
| Code length | 6 | 31⁶ ≈ 887 million codes. With 10,000 live rooms, a random new code clashes about 1 time in 89,000. |
| Clash handling | Conditional put; retry up to 5 times | Five clashes in a row is effectively impossible at our scale |
| Seat key | 32 random bytes, base64url, 43 characters | 256 bits cannot be guessed |
| Stored form | SHA-256 hex of the seat key | A leaked table cannot be used to take a seat |

## 4. DynamoDB

One table, on-demand billing, partition key `pk`, sort key `sk`, TTL attribute `expiresAt` (epoch seconds).

### 4.1 Items

**Room** — `pk = ROOM#<code>`, `sk = META`

| Attribute | Type | State | Meaning |
|---|---|---|---|
| `hostHash`, `hostConn` | S | Built | Host's seat key hash and current connection |
| `guestHash`, `guestConn` | S | Built | Same for the guest; absent until someone joins |
| `hostSide` | S | Built | `X` or `O`, picked at random on join |
| `version` | N | Built | Goes up by 1 on every change |
| `createdAt` | N | Built | Epoch seconds |
| `expiresAt` | N | Built | Last write + 24 h |
| `moves` | B | Designed | Move list, one byte per move (≤ 81 bytes) |
| `outcome` | S | Designed | `ongoing`, `X`, `O`, `draw`, `forfeitX`, `forfeitO` |
| `hostGoneAt`, `guestGoneAt` | N | Designed | When that seat's socket closed; cleared on rejoin |
| `rematchHost`, `rematchGuest` | BOOL | Designed | Rematch votes |

**Connection** — `pk = CONN#<connectionId>`, `sk = META`

| Attribute | Type | Meaning |
|---|---|---|
| `room` | S | Room code, once the socket is in a room |
| `expiresAt` | N | Created + 3 h |

### 4.2 Writes and their guards

| Operation | Condition | On failure |
|---|---|---|
| Create room | `attribute_not_exists(pk)` | Try a new code |
| Join room | `attribute_not_exists(guestHash) AND version = :v` | `ROOM_FULL` |
| Move (designed) | `version = :v AND outcome = ongoing` | `STALE_VERSION`; the client refetches |
| Claim forfeit (designed) | opponent's `GoneAt` set and `now − GoneAt ≥ 300` | `TOO_EARLY` |

Every room write sets `expiresAt = now + 24 h` again.

### 4.3 TTL values

| Item | TTL | Why |
|---|---|---|
| Room | 24 h after last write | Requirement N4 |
| Connection | 3 h after connect | API Gateway closes any socket after 2 h; one more hour covers late disconnect events |

TTL is only for cleanup. It is never used for timing, because DynamoDB may delete expired items days late.

## 5. Game server — **Built** (create, join), **Designed** (the rest)

### 5.1 Shape

`App<O: Outbox>` holds the `Store` and an `Outbox`. `Outbox::send(conn, msg)` is the only thing that differs between environments:

| Environment | Outbox |
|---|---|
| Lambda | `post_to_connection` on the API Gateway management API, at `https://<domain>/<stage>` from the event |
| Local gateway | An in-memory channel to the open socket |

`App::handle(Event { route, conn, body })`:

| Route | Action |
|---|---|
| `$connect` | Save the connection item |
| `$disconnect` | Delete the connection item (designed: also set the seat's `GoneAt` and tell the opponent) |
| `$default` | Size check → parse JSON → dispatch on `action` → reply |

Handler errors are logged and answered with `INTERNAL` so the client is never left waiting. If the host's socket is gone when the guest joins, the join still succeeds; the host gets the game on rejoin.

### 5.2 Move handling (designed)

```
load room (consistent read)
check the sender's connection holds a seat
check it is that seat's turn: (len(moves) % 2 == 0) == (seat side == X)
board = Board::from_moves(moves); board.play(mv)
conditional update: append mv, version+1, outcome, expiresAt
send `state` to both seats
```

### 5.3 Lambda settings

| Setting | Value | Why |
|---|---|---|
| Runtime | `provided.al2023` | Rust compiles to a native `bootstrap` binary |
| Architecture | ARM64 | About 20% cheaper per second than x86 on Lambda |
| Memory | 128 MB | The smallest size. A Rust handler uses ~20–30 MB. |
| Timeout | 10 s | Each call is a few DynamoDB calls and posts, well under 1 s |
| Log retention | 2 weeks | Enough to debug, small storage cost |
| Binary size | ~11 MB (built with `cargo lambda build --release --arm64`) | |

### 5.4 Throttling

The WebSocket stage limit is **50 messages/s steady, 100 burst**.

- 1,000 games a day × ~60 moves × ~3 messages each (1 in, 2 out) ≈ 180,000 messages a day ≈ 2 per second on average. 50/s leaves room for traffic peaks and growth.
- The worst-case bill is bounded: 50 × 86,400 × 30 ≈ 130 million messages a month.
- Raise it in `infra/lib/game-stack.ts` if the game grows.

## 6. Infrastructure (CDK) — **Built**

### 6.1 Settings

Passed with `-c key=value`:

| Key | Default | Meaning |
|---|---|---|
| `domain` + `hostedZoneId` | unset | Custom domain. Pass both or neither. |
| `gameRegion` | `ap-south-1` | Region of the game stack |
| `siteRegion` | same as `gameRegion` | Region of the site stack. The certificate stack is always us-east-1. |
| `stage` | `prod` | WebSocket stage name |
| `lambdaAsset` | `../target/lambda/game-server` | Folder with the Lambda `bootstrap` |
| `siteDir` | unset | Built web app to upload |
| `githubRepo` | unset | `owner/repo`; creates the deploy stack when set |

### 6.2 Site stack

- S3 bucket: all public access blocked, S3-managed encryption, TLS required, emptied and removed with the stack (the site is rebuilt from git).
- CloudFront: Origin Access Control to the bucket, redirect to HTTPS, optimized caching, compression, security headers, HTTP/2 and HTTP/3, TLS 1.2 (2021 policy) with a custom domain.
- 403 and 404 return `index.html` with status 200, so app routes like `/r/K7Q2XM` load the app.
- With a domain: ACM certificate (DNS validated) plus A and AAAA alias records.
- Deploys invalidate only `index.html`, `sw.js` and `manifest.webmanifest`. Other files get content-hashed names from the build, so they never need invalidating.

### 6.3 Game stack

- DynamoDB `TableV2`: on-demand, TTL `expiresAt`, kept if the stack is deleted, no point-in-time recovery (rooms are short-lived game state).
- Lambda as in §5.3, with read/write on the table and `execute-api:ManageConnections` on the API.
- WebSocket API with `$connect`, `$disconnect` and `$default`, all to the same Lambda.
- Stage with auto-deploy and the throttle in §5.4.
- With a domain: `api.<domain>` certificate, custom domain, API mapping, and A record. The client then uses `wss://api.<domain>`.

### 6.4 Deploy stack

- GitHub OIDC provider as a native CloudFormation resource, with no helper Lambda.
- Role `uttt-github-deploy`: trust requires audience `sts.amazonaws.com` and subject `repo:<owner/repo>:ref:refs/heads/main`. Sessions last at most 1 hour.
- Permission: only `sts:AssumeRole` on `arn:aws:iam::<account>:role/cdk-*`, the roles `cdk bootstrap` creates.
- The provider ARN is built from its URL rather than read with `Ref`. That gives the same value on AWS, and it works around AWS Emulator returning a different ID for `Ref`.
- An AWS account can hold only one GitHub OIDC provider. If one exists, import it instead.

## 7. Web app — **Built** (online moves, rejoin, forfeit and rematch wait on the server)

| Item | Choice |
|---|---|
| Build | Vite, TypeScript, Preact |
| Routing | `/` home, `/play/computer`, `/play/local`, `/r/:code` room, `/rules` |
| State | One store per game. Local games keep their move list in `localStorage` (F15). Online games take state from the server. |
| Engine | One Web Worker loads the WASM (§2.5) |
| Theme | CSS custom properties. `prefers-color-scheme` is the default; the toggle writes `data-theme` on `<html>` and saves it in `localStorage`. |
| Animations | CSS transitions and SVG. `prefers-reduced-motion` turns them off. |
| Offline | A service worker caches the app shell and the WASM. |
| Socket | One `WebSocket` per room. Pings every 5 minutes. Reconnects with backoff (1, 2, 4, 8 s, then every 15 s) and sends `rejoin`. |
| Seat keys | `localStorage`, keyed by room code, deleted when the game ends |
| Share | `navigator.share` when present, else `navigator.clipboard.writeText` |
| Vibration | `navigator.vibrate(15)` when present |

## 8. Testing

### 8.1 What exists

| Test | Command | Checks |
|---|---|---|
| Engine unit tests | `cargo test -p engine` | Forced board, taken cell, won board means play anywhere, small-board win recorded, bad replay index, 2,000 random games always end within 81 moves |
| Server unit tests | `cargo test -p game-server` | Code alphabet and length, seat key size and hashing, message parsing and JSON shapes |
| Server end to end | `scripts/local-test.sh` | Ping, create, join (lower case too), opposite sides, room full, no such room, bad code, bad JSON, oversize frame, Lambda binary connect and disconnect, only hashes stored, listeners on 127.0.0.1 |
| CDK template tests | `cd infra && npm test` | Bucket privacy and TLS, CloudFront-only reads, HTTPS and TLS policy, table keys and TTL, Lambda runtime and size, routes and throttle, manage-connections grant, `api.` domain, deploy role trust and permissions |
| CDK in the emulator | `scripts/emulator-deploy-test.sh` | Bootstraps and deploys all three stacks into a fresh AWS Emulator, then reads back the table, TTL, Lambda, API, routes, throttle, bucket public-access block and role trust |

### 8.2 Local test setup

| Real AWS part | Local test |
|---|---|
| DynamoDB, CloudFormation, S3, IAM, Lambda and API Gateway control plane | AWS Emulator in Docker on 127.0.0.1:9297 |
| WebSocket connections | `local-gateway` on 127.0.0.1:8787, running the same handler |
| Running the Rust Lambda | `cargo lambda watch` on 127.0.0.1:9000 |

AWS Emulator cannot yet open WebSocket connections or run compiled Lambdas (its issues `20261104T160000Z` and `20261109T172143Z`). When those are fixed, the two stand-ins can go.

`source <(scripts/emulator.sh env)` points the AWS CLI and SDKs at the emulator. `aws sts get-caller-identity` then shows account `000000000000`. Both test scripts check this before doing anything.

### 8.3 Still to add

- Strength checks in CI: Legend vs Hard at equal time must stay above a set score.
- Server tests for moves, races (two moves at once), rejoin and forfeit.
- Browser tests for the board, keyboard play and the rules tour.

## 9. Local setup notes

- Node and npm come from `mise`. Bash needs `eval "$(~/.local/bin/mise activate bash)"` in `~/.bashrc` (zsh already has it).
- npm installs through Amazon's CodeArtifact mirror of public npm. Its token lasts 22 hours. Run `harmony npm` when npm returns 401.
- Rust 1.94.1 or newer is needed by the current AWS SDK crates (`rustup update stable`).
- `cargo-lambda` installs with `pip install cargo-lambda`.
