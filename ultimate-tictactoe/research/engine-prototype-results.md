# Engine prototype results (2026-12-03)

Code: `research/prototype/engine` (throwaway). Rust 1.94.0, wasm-bindgen 0.2.130, Node v24.11.1.
Machine: Intel Xeon Platinum 8259CL @ 2.50GHz (cloud desktop). Single thread.
Engine: 9-bit masks per small board per player; usual rule (won or full board -> play anywhere). Plain UCT MCTS, C = 1.4, random playouts.

## Size (O1)
| Build | WASM gzip -9 | JS glue gzip |
|---|---|---|
| opt-level "z" (size) | 9,353 B | 1,321 B |
| opt-level 3 (speed) | 11,311 B | ~1.3 KB |

Verdict: ~12.6 KB for the speed build, ~8% of the 150 KB budget. Use the speed build (only ~2 KB bigger).
Gap: real engine adds Easy/Medium scoring, tree reuse, endgame solver. Expect it to stay well under 50 KB; re-measure in CI.

## Speed (O2)
| Where | Random games/s | MCTS iterations/s (from start) |
|---|---|---|
| Native, opt 3 | 387,233 | ~330,000-337,000 |
| WASM in Node (V8), opt "z" | 237,202 | 223,066 |
| WASM in Node (V8), opt 3 | 334,344 | 260,016 |

WASM speed build runs at ~79% of native MCTS speed.

## Does more search play stronger?
MCTS 60,000 iterations vs 20,000 iterations (3x), 20 games, colors alternated, 2 random opening moves:
- 3x search won 13, lost 1, drew 6.
Verdict: time budget is a good strength dial. Supports Hard (~1 s) < Legend (~3 s).

## Other numbers
- Random play: X wins 41.0% of 200,000 random games.

## Phone estimate (not measured)
Assumption: mid-range phone single core is 3-5x slower than this Xeon. Then Hard (1 s) ~50,000-90,000 iterations; Legend (3 s) ~150,000-260,000.
Close the gap: run the same WASM on a real mid-range Android phone and an iPhone in the browser before tuning budgets.

## Not measured
- Win rates of Easy/Medium vs real people (needs playtests).
- Strength of tree reuse and endgame solver.

## Smarter search at equal time (2026-12-03)
Native, 100 ms per move, 40 games per pair, colors alternate, 2 random opening moves.
Iterations in 100 ms from the start: plain 32,512; smart 31,232; solver 31,232; both 30,208.

| Match | A wins | B wins | Draws | A score |
|---|---|---|---|---|
| Smart playouts vs plain | 15 | 13 | 12 | 52% |
| Solver vs plain | 22 | 8 | 10 | 68% |
| Smart + solver vs plain | 21 | 8 | 11 | 66% |
| Smart + solver vs smart | 16 | 5 | 19 | 64% |

- Smart playouts = win the game if possible, else take a small-board win 75% of the time. No clear gain.
- Solver (MCTS-Solver) = mark proven wins and losses in the tree, never pick a proven loss, always take a proven win. Clear gain.
- Noise: with 40 games one score has about +/- 8% standard error. 68% is about 2 standard errors above 50%.

Decision: Legend = MCTS-Solver + tree reuse + 3 s. Hard = plain MCTS, 1 s.
Later options: opening book from offline self-play; small policy/value neural net trained by self-play, lazy-loaded for Legend only.
