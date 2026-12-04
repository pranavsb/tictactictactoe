# High-level design

## 1. The shape of the system

Most of the game runs in the player's browser. The server exists only so two people on different devices can share a game.

```mermaid
flowchart LR
  subgraph Browser
    UI[Web app<br/>TypeScript + Preact]
    W[Web Worker]
    E1[Engine WASM<br/>rules + computer players]
    UI <--> W --> E1
  end

  subgraph "AWS us-east-1"
    ACM[ACM certificate<br/>for CloudFront]
  end

  subgraph "AWS ap-south-1 (Mumbai)"
    R53[Route 53<br/>example.com]
    CF[CloudFront]
    S3[(S3 bucket<br/>private)]
    APIGW[API Gateway<br/>WebSocket API]
    L[Lambda<br/>Rust, ARM]
    E2[Engine<br/>native Rust]
    DDB[(DynamoDB<br/>one table)]
    APIGW --> L --> DDB
    L --- E2
    L -- post to socket --> APIGW
  end

  UI -- HTTPS --> CF --> S3
  UI -- WSS: online games only --> APIGW
  R53 -.-> CF
  R53 -.-> APIGW
```

| Part | Job |
|---|---|
| Web app | Screens, board, theme, rules tour, offline app |
| Web Worker | Runs the computer players off the main thread, so the page never freezes |
| Engine | Rules and all four computer players. One Rust crate, built twice: to WASM for the browser, to native code for Lambda. |
| CloudFront + S3 | Serves the static site worldwide over HTTPS |
| API Gateway WebSocket | Holds the live connection for online games |
| Lambda | The referee: creates rooms, seats players, checks moves, tells both players |
| DynamoDB | Holds live rooms and connections. Old items delete themselves. |
| Route 53 | The domain: `example.com` for the site, `api.example.com` for the WebSocket |

## 2. Main flows

### Playing the computer

Everything happens in the browser. No server call.

```mermaid
sequenceDiagram
  participant P as Player
  participant UI as Web app
  participant W as Worker (engine)
  P->>UI: taps a cell
  UI->>W: move + current game
  W-->>UI: legal? new state
  UI->>W: think (level, time limit)
  W-->>UI: computer's move
  UI-->>P: board updates
```

### Starting an online game

```mermaid
sequenceDiagram
  participant H as Host browser
  participant G as API Gateway
  participant L as Lambda
  participant D as DynamoDB
  participant F as Friend browser
  H->>G: connect
  G->>L: $connect
  L->>D: save connection
  H->>G: createRoom
  G->>L: $default
  L->>D: put ROOM#K7Q2XM (only if new)
  L-->>H: roomCreated (code, seat key)
  H-->>F: shares link /r/K7Q2XM
  F->>G: connect, joinRoom K7Q2XM
  G->>L: $default
  L->>D: fill guest seat (only if empty)
  L-->>F: joined (seat key), gameStart (you: O)
  L-->>H: gameStart (you: X)
```

### Making an online move (designed, not built)

1. The player's browser sends `move` with the cell and the game version it saw.
2. Lambda loads the room, replays the move list through the engine, and checks it is that player's turn and the move is legal.
3. Lambda saves the new move list only if the version still matches (a conditional write). This stops two moves landing at once.
4. Lambda sends the new state to both players.

### Rejoining (designed, not built)

1. The browser kept its seat key from when it joined.
2. On reconnect it sends `rejoin` with the room code and seat key.
3. Lambda hashes the key, compares it with the stored hash, points the seat at the new connection, and sends the full game.
4. If the player does not return within 5 minutes, the opponent's browser sends `claimForfeit`. Lambda checks the clock and ends the game.

## 3. Key decisions

| Decision | Chosen | Over | Why |
|---|---|---|---|
| Where the computer thinks | In the browser | On the server | Free to run, works offline, no wait for the network |
| Engine language | Rust, shared by browser and server | TypeScript; or separate code on each side | Rules written once. The owner prefers Rust. Measured at ~12.6 KB gzipped and ~260k search steps/s in WASM. |
| UI language | TypeScript + Preact | All-Rust UI (Leptos, Yew); React | An 81-button board needs little. Preact is ~4 KB vs ~45 KB for React. A Rust UI adds download size for no gain. |
| Live connection | API Gateway WebSocket | Polling; a server we run ourselves | Pay per message, no servers to patch, scales on its own |
| Server compute | One Lambda for all routes | One Lambda per route; containers | Fewer moving parts. Every route shares the same setup. |
| Storage | One DynamoDB table, on-demand, with TTL | A SQL database; one table per item kind | Pay per request. TTL removes old rooms for free. |
| Who checks online moves | The server | Trusting the clients | Stops cheating |
| Forfeit timing | The waiting player's browser asks; Lambda checks the clock | A server-side timer | Lambda cannot wait 5 minutes. DynamoDB TTL can delete items days late, so it can't time a forfeit. |
| Infrastructure | CDK in TypeScript, three stacks | Clicking in the console; Terraform | The owner's choice. Repeatable and reviewable. |
| Deploys | GitHub Actions with an OIDC role | Stored AWS keys; CodePipeline | No secrets to leak. Free at this size. |
| Region | Everything in ap-south-1 (Mumbai) except the site certificate | us-east-1 for the site | Closest to the first players. CloudFront only accepts certificates from us-east-1, so that one stack stays there. |
| Local testing | AWS Emulator, plus two small stand-ins | LocalStack | LocalStack now needs a sign-in token. AWS Emulator is AWS's own and free. |

## 4. Deployment layout

There are three CDK stacks, deployed separately.

| Stack | Region | Contents |
|---|---|---|
| `UtttCert` | us-east-1 (CloudFront requires certificates there) | Site certificate only. Created only with a custom domain. |
| `UtttSite` | ap-south-1 | S3 bucket, CloudFront, DNS records, upload of the built site. Reads the certificate through a CDK cross-region reference. |
| `UtttGame` | ap-south-1 | WebSocket API and stage, Lambda, DynamoDB table, `api.` certificate and DNS record |
| `UtttDeploy` | ap-south-1 (IAM is global) | GitHub OIDC provider and the deploy role |

Deploy flow (workflow not written yet):

```
push to main → GitHub Actions
  → cargo test, npm test
  → cargo lambda build --arm64, web build
  → assume uttt-github-deploy role (OIDC, no keys)
  → cdk deploy UtttCert UtttGame UtttSite
```

## 5. Security

| Area | Protection |
|---|---|
| Site bucket | All four S3 public-access blocks on. Only CloudFront can read it, through Origin Access Control. HTTPS required. |
| Site traffic | HTTPS only, TLS 1.2 or newer, standard security headers |
| Online play | No accounts. A seat is proved by a random 256-bit seat key. Only its SHA-256 hash is stored. |
| Moves | The server checks every move with the same rules engine |
| Abuse and cost | The WebSocket stage is capped at 50 messages/s, bursts of 100. Messages over 2 KB are refused. |
| Deploy role | Only pushes to `main` of one named repo can take it. It may only assume the CDK bootstrap roles. Sessions last at most 1 hour. |
| Data | No personal data. Rooms expire 24 hours after the last write, connections after 3 hours. |
| Local tools | Every local server listens on 127.0.0.1 only |

## 6. Cost

Estimates from AWS list prices as remembered, not yet checked against the AWS Pricing Calculator.

| Usage | Approximate monthly cost |
|---|---|
| Nobody playing | ~$0.50 (Route 53 hosted zone), plus the domain (~$13–15 a year for .com) |
| 1,000 online games a day | ~$8–10, mostly WebSocket messages |
| Any amount of play against the computer | ~$0 server cost; CloudFront's free tier covers 1 TB of traffic |

## 7. Limits we live with

| Limit | Source | Effect |
|---|---|---|
| An idle WebSocket closes after 10 minutes | API Gateway quota | The browser pings every 5 minutes |
| Every WebSocket closes after 2 hours | API Gateway quota | A long game reconnects through rejoin |
| 500 new connections/s per account per region | API Gateway quota (can be raised) | Far above our need |
| DynamoDB TTL deletes can be days late | DynamoDB behavior | Never used for timing; only for cleanup |
| No one can prove perfect play under our rule | The game is unsolved | Legend is very strong, not perfect |
