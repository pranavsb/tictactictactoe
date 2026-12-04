# Neural-net Legend: experiment results (2026-12-04)

**Verdict: PASS.** A small net, trained only on our own data, guides Legend's search. It beats the MCTS-Solver Legend by a wide margin, with every pass bar cleared.

Labels: **M** = measured here. **E** = estimate. Machine: Intel Xeon Platinum 8259CL @ 2.5 GHz, 24 cores / 48 threads, no GPU. Rust 1.94, Node 24.11.1 (V8).

## Results

| Test | Games | W / L / D | Score ± SE | Bar | Result |
|---|---|---|---|---|---|
| f32 net search vs MCTS-Solver, 1 s/move, native | 400 | 282 / 15 / 103 | **83.4% ± 1.4%** (M) | ≥ 60% | PASS |
| int8 net (as shipped), same test | 400 | 269 / 21 / 110 | **81.0% ± 1.5%** (M) | ≥ 60% | PASS |
| int8 net, WASM + SIMD, 3 s/move | 100 | 66 / 11 / 23 | **77.5% ± 3.4%** (M) | > 50% | PASS |
| int8 net, WASM no SIMD (as shipped), 3 s/move | 100 | 59 / 11 / 30 | **74.0% ± 3.4%** (M) | > 50% | PASS |
| Engine-crate port vs MCTS-Solver, 20k iterations each | 40 | — | **95.0%** (M) | ≥ 60% | PASS |

Split by color, f32 test: as X 155W 5L 40D; as O 127W 10L 63D (M). int8: as X 154W 7L 39D; as O 115W 14L 71D (M).

**Why these bars.**
- 60% at N = 400: one game's score has SD ≤ 0.5, so SE ≤ 2.5% at 400 games. 60% is then ≥ 4 SE above 50%. It is also about +70 Elo, half the solver's own gain (68%). A smaller gain wouldn't pay for a new asset and a training pipeline.
- WASM > 50% at N = 100: this check asks "does the browser build still win at the app's real time limit?", not "by how much". 100 games gives SE ≤ 5%. Both runs sit about 7 SE above 50%.
- int8 vs f32: 81.0% vs 83.4%. The gap is 2.4% against a combined SE of 2.0%, so it is not a clear loss (M). We ship int8 for size.

**Opponent.** MCTS-Solver with tree reuse: the Legend we would otherwise ship. Same tree code, same move-choice rule, same time per move, one game per core.

## Size and speed

| Item | Value |
|---|---|
| Weights, int8 (shipped) | 64,592 B raw, **51,040 B gzipped** (M) |
| Weights, f16 | 126,378 B raw, 119,036 B gzipped (M) |
| Engine WASM with the net code added | 21,258 B gzipped (M); was 14,487 B |
| Net search, shipped WASM (no SIMD), Node | 94,333 iterations/s (M) |
| Net search, WASM + SIMD, Node | 180,800 iterations/s (M, research build) |
| MCTS-Solver, shipped WASM, Node | 290,500 iterations/s (M) |
| Phone speed | Not measured. Guess: 3–5× slower (E) |

The net search does about a third of the solver's iterations per second and still wins. Each net evaluation is worth far more than one random playout.

## Setup

**Net.** 199 sparse binary inputs (my marks, their marks, forced board, small-board status) → 256 → 32 → 32, clipped ReLU. Value head: tanh. Policy head: 81 logits, softmax over legal moves. 63,186 weights.

**Data (all in-house).**
- 200,000 self-play games of MCTS-Solver at 5,000 iterations per move, after 2–6 random opening plies (M).
- 8 positions sampled per game, each relabelled with a deep 100,000-iteration search: 1.6M positions (M).
- Policy target: root visit distribution (all mass on a proven win; proven losses get 0). Value target: a blend of root Q and the game result, λ = 0.75.
- Wall time: 13,157 s (3.65 h) on 46 threads (M).
- Split by game: 1,520,000 train, 80,000 validation (M).

**Training.** Pure Rust, CPU only, hand-written backprop and Adam. Batch 1,024, LR 0.005 with decay, weight decay 1e-4, 8-way board symmetry augmentation, 60 epochs, 984 s on 24 threads (M).

| Epochs | Val value MSE | Val policy loss | Val top-1 vs search |
|---|---|---|---|
| 16 | 0.1135 | 1.866 | 45.5% |
| 30 | 0.1114 | 1.849 | 47.8% |
| **60 (shipped)** | **0.1080** | **1.834** | **48.7%** (int8: 48.6%) |

Policy target entropy is 1.502, so a perfect policy would reach loss 1.502.

**Search.** PUCT using the policy prior, with the value head instead of playouts. c_puct 1.0, first-play urgency = parent Q − 0.2, temperature 1.0. Proven wins and losses override Q exactly as in MCTS-Solver. Tree reuse between moves.

**Test hygiene.**
- Settings were picked on tuning runs only: 5 configs × 60 games at 100 ms, 5 × 200 games at 100 ms, and 40 games at 1 s (logs `tune*.log`). Then they were frozen.
- The weight hashes were written to `logs/frozen_r1.sha256` before the test.
- The 400-game test used 200 fresh openings with seed 2026. The 197 openings used in tuning were excluded.
- The WASM checks used the first 50 of those 200 test openings.

## Shipped in the app

| Part | Path |
|---|---|
| Weights | `web/public/nets/legend-r1.i8` (same SHA-256 as `data/final/legend_r1.i8`: `54f83ebc…`) |
| Inference + search | `crates/engine/src/nn.rs` |
| Browser bindings | `crates/engine-wasm/src/lib.rs` (`load_net`, `NetAi`) |
| Loading | `web/src/worker.ts`: fetches weights on the first Legend move; falls back to MCTS-Solver if that fails |

The port is checked against the research forward pass on 60 positions (`crates/engine/tests/fixtures/net_eval.txt`, value within 1e-5).

## Reproduce

Run from `ultimate-tictactoe/research/nn`:

```
cargo build --release
./target/release/gen --out data/r1 --prefix r1 --games 200000 --threads 46 --seed 1
./target/release/train --data data/r1 --prefix r1 --out data/final/net_e60.f32 --epochs 60 --threads 24 --lr 0.005
cp data/final/net_e60.i8 data/final/legend_r1.i8      # likewise .f32 / .f16
./target/release/arena --a net:data/final/legend_r1.i8,1.0,0.2,1.0 --b solver --openings 200 --ms 1000 --par 24 \
  --seed 2026 --exclude 7:40,3:20,5:30,11:100,13:20
WASM_KIND=nosimd node wasm/run.cjs match data/final/legend_r1.i8 50 3000 24 1.0 0.2 1.0 data/final/test_openings.txt
./target/release/dump_eval > ../../../crates/engine/tests/fixtures/net_eval.txt
```

The engine port check runs with `cargo test -p engine --release -- --ignored net_beats_solver`.

Logs: `logs/gen_r1.log`, `logs/train_final_e60.log`, `logs/test_r1_1s.log`, `logs/test_r1_int8_1s.log`, `logs/wasm_{simd,nosimd}_3s.log`.

## Data gaps and how to close them

| Gap | Why it matters | How to close it |
|---|---|---|
| Phone speed | Legend gets ~3× fewer iterations per second than MCTS-Solver; on a slow phone that could narrow the gap | Time `NetAi` on one mid-range Android phone and one iPhone; replay 100 games at that iteration count |
| Strength vs people | We only tested against our own search | Watch win rates once live |
| SIMD build not shipped | SIMD roughly doubles net speed (181k vs 94k iterations/s) and scored 77.5% vs 74.0% at 3 s | Ship a SIMD WASM plus the current build as a fallback for the ~3% of browsers without SIMD |
| Only one training round | A second round on the net's own search labels (expert iteration) might add more | Generate with `gen --net data/final/legend_r1.i8`, retrain, rerun the 400-game test |
| Net at 3 s native not tested | The 1 s native result is the go/no-go; the 3 s data point is WASM only | Rerun `arena` with `--ms 3000` if needed |
