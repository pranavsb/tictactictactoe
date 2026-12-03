# Service Impact Analysis

**Type:** Greenfield. No existing code and no Spec Studio target, so there are no existing services to classify. Every component below is NEW.

| Component | Verdict | Contents | Requirements |
|---|---|---|---|
| `engine` (Rust crate) | NEW | Board, rules, Easy/Medium/Hard/Legend AI | R1-R3, F1-F5, F14 |
| `web` (TypeScript + Preact + Vite) | NEW | Screens, theme, tour, worker that loads engine WASM, PWA | F1, F6, F9-F19, N1-N3 |
| `game-server` (Rust Lambda) | NEW | WebSocket routes, rooms, move checks, rejoin, forfeit | F6-F9, N4-N5 |
| `infra` (CDK TypeScript) + GitHub Actions | NEW | Route 53, ACM, S3, CloudFront, API Gateway WebSocket, Lambda, DynamoDB, OIDC deploy role | N4-N5, deploy |

**Shape:** one repo, four components. `engine` is shared by `web` (as WASM) and `game-server` (native).

**Local tools found (2026-12-03):** cargo 1.94.0, rustc 1.94.0, node v24.11.1, npm 11.6.2. wasm-pack not installed.

## Open questions for research
- O1. WASM size vs the 150 KB budget.
- O2. MCTS playouts per second (native now; phone later).
- O4. One stage or beta + prod.
- O5. WebSocket message shapes and DynamoDB layout.
- API Gateway WebSocket limits and pricing, confirmed from AWS docs.

## Research results (2026-12-03)
- O1 WASM size: ~12.6 KB gzip for the speed build. See engine-prototype-results.md.
- O2 Speed: 260k MCTS iterations/s in WASM on a Xeon desktop; phone untested.
- API Gateway limits confirmed. See aws-websocket-limits.md.
- Workers: none spawned. Greenfield project, no existing services to deep-dive.
