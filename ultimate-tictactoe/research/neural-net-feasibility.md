# Neural net for the Legend AI: feasibility study (2026-12-03)

Scope: research only. No repo code was changed. Throwaway benchmarks live in `/tmp/nnbench` and `/tmp/rtsize`.

Labels used on every number:
- **M** = measured here (Xeon Platinum 8259CL @ 2.5 GHz, 24 cores / 48 threads, Rust 1.94, Node 24.11.1 / V8).
- **S** = sourced (link given).
- **E** = estimated (reasoning given).

## Short answer

- **Feasible, and cheap.** Train a small MLP (about 63k parameters) on positions labelled by our own MCTS-Solver. Use it inside the existing search as the leaf value, plus move priors. Skip AlphaZero from scratch.
- **Size:** about 55 KB gzipped at int8, or 114 KB at f16 (M). The earlier "100-500 KB" guess was too high for the network that makes sense here. 500 KB only fits a ResNet stored at f32.
- **Speed:** the MLP runs about 207k evaluations/s in WASM with SIMD (M), which is close to the ~260k random playouts/s we get now. Each evaluation tells the search far more than one random playout does.
- **Cost:** about 4 wall-clock hours of the 48-core desktop for data, under 1 hour of CPU training (E), and no GPU. Allow 1.5-2 weeks for a minimal version and 4-6 weeks for a full one (E).
- **First experiment:** one round of distillation. The net-guided search must score **at least 60% over 400 games** against MCTS-Solver at equal time per move.

---

## 1. Approaches compared

The baseline is MCTS-Solver with tree reuse at 3 s per move. That is about 780k iterations on desktop WASM (M: 260k/s × 3 s). On a phone it is about 150-260k iterations (E, from `engine-prototype-results.md`).

The strength column uses Elo. A 60% score is about +70 Elo, and 68% (our solver-vs-plain result) is about +130 Elo.

| Option | What it is | Expected gain over MCTS-Solver at equal time | CPU cost | Risk |
|---|---|---|---|---|
| **(a) Distill the search** | Label positions with a deep MCTS-Solver search. Supervised-train a policy+value net. Use it in PUCT search with the solver kept. Optionally repeat with net-search labels ("expert iteration"). | **+100 to +250 Elo** (E) | About 4 h wall / 170 core-h for 1M labelled positions (E, from M throughput); training <1 h CPU | Low-medium |
| **(b) Value-only net, or NNUE-style eval** | Same data. The net replaces the random playout and UCT stays as is. | +50 to +150 Elo (E) | Same as (a) | **Lowest** |
| (c) KataGo tricks | Playout-cap randomization, auxiliary targets, symmetry augmentation, and others. They cut self-play cost. | No extra strength by themselves. They make (a) iterations cheaper. | Saves time only in a self-play loop | Medium (more code) |
| (d) Gumbel AlphaZero | Search at the root that still improves the policy with very few simulations (e.g. 2-32) | About 0 at 3 s, because we have 100k+ simulations per move. It only helps cheap self-play. | n/a | Medium |
| (e) Linear / Texel-tuned eval | Hand-picked features with weights fitted by logistic regression on game results | 0 to +80 Elo (E) | Minutes | Medium: likely weak |
| (f) Reuse existing nets or data | uttt.ai datasets (16M labelled positions), or the SaltZero / uttt.ai nets | Data: as (a), with no data-generation step. Nets: unusable as they are (too big, or GPL). | Download only | Medium (license, format) |
| AlphaZero from scratch | Self-play reinforcement learning starting from random weights | Highest ceiling | Weeks (S: uttt.ai took 10 weeks on 1 PC + 2 GPUs) | High |

### Evidence behind each row

**(a) Distillation works for this exact game.**
- uttt.ai first trained its net only on positions labelled by plain random-playout MCTS. That net ("NMCTS1") beat MCTS. One more round on its own search's labels ("NMCTS2") beat MCTS running 10M simulations while itself using only 1k simulations (S: https://github.com/arnowaczynski/utttai README, "Evaluation results"). Its first dataset was 8.0M positions at an average of 1.36M simulations each (S: https://github.com/arnowaczynski/utttai/blob/main/datasets/README.md).
- The general method is Expert Iteration: distill the search into a net, then let the net guide a better search (S: Anthony et al. 2017, "Thinking Fast and Slow with Deep Learning and Tree Search", https://arxiv.org/abs/1705.08439).
- Our labels are cheaper than uttt.ai's because our engine is faster. On all 48 threads the engine does **11.2M iterations/s** (M: 48 parallel copies of the prototype bench, 233k it/s each). With 24 copies it does 7.6M/s (315k each).
- Data cost for 1M positions labelled with 100k iterations each: 1e11 iterations / 11.2M/s ≈ **2.5 h**. Generating the games that the positions come from, at 5k iterations per move, adds about 1 h (E).
- Matching uttt.ai's label depth would take about 11 days (E: 1.09e13 / 11.2M/s). We do not need that depth to beat a 3 s search.
- The gain estimate is E. It is anchored on uttt.ai's result and on CodinGame (below), discounted because our net is about 80x smaller than uttt.ai's.

**(b) Value-only is the simplest step.**
- It changes one function: playout → eval. UCT, the solver and tree reuse stay.
- It loses the policy prior, which is what lets search ignore bad moves. So the expected gain is lower than (a).
- At CodinGame, jacek's bot uses "mcts 'ept' with one-hots NN (very similar to NNUE)", and reCurse's uses "mcts with CNN" (S: https://forum.codingame.com/t/22616, post #141, 2022). EPT means MCTS with early playout termination, where an evaluation replaces the end of the playout.
- NNUE background: https://github.com/official-stockfish/nnue-pytorch/blob/master/docs/nnue.md and https://www.chessprogramming.org/NNUE (both reachable).

**(c) KataGo.**
- KataGo reports a "50x reduction in computation" against comparable AlphaZero-style runs in Go (S: https://arxiv.org/abs/1902.10565).
- Most of that gain comes from scale and Go-specific targets. Three tricks are worth copying, all cheap:
  - 8-way board symmetry augmentation (UTTT has the 8 symmetries of the square: rotate or flip the whole 9×9 board and the "send" rule still holds).
  - An auxiliary target: predict who wins each small board, similar to KataGo's ownership target.
  - Playout-cap randomization, if we ever run a self-play loop.

**(d) Gumbel.**
- Gumbel MuZero "guarantees a policy improvement if the action values are correctly evaluated" with few simulations (S: https://github.com/google-deepmind/mctx README, with the paper at https://openreview.net/forum?id=bERaNdoegnO).
- I could not read the paper itself, because OpenReview returned a "challenge verification" page.
- It helps when every simulation costs a big network call. We get 100k+ simulations per move, so it is not worth the code.

**(e) Linear eval.**
- CodinGame players report that evaluation functions are "difficult to find for this game" (S: https://forum.codingame.com/t/22616, post #59).
- Our own smarter playouts gave 52% over 40 games, which is no clear gain (M, `engine-prototype-results.md`).
- Texel tuning is described at https://www.chessprogramming.org/Texel%27s_Tuning_Method.
- Recommendation: fit a linear model (no hidden layer) on the same data as (a) and use it as a free baseline. Do not ship it on its own.

**(f) Existing nets and data.**
- **uttt.ai** (Apache-2.0):
  - Its net has 5M parameters, about 20 MB. In the browser it runs at 75 simulations/s on a desktop and **2.5 simulations/s on a phone** (S: `website/src/blog/Blog.js` in the repo). That is far too slow for us.
  - Its datasets are useful: `stage1-mcts` has 8.0M positions (815 MB), and `stage2-nmcts` has 8.0M positions labelled by the net-guided search at 10k simulations (481 MB). Both are on Google Drive (S: datasets README).
  - Its rule matches ours: if the target board is decided, the next move is unconstrained (S: `utttpy/game/ultimate_tic_tac_toe.py`, `_set_next_constraint` and `_update_supergame_result`).
  - Training our small net on `stage2-nmcts` would distill their 5M net into ours.
  - The datasets carry no separate license. Check before use.
- **SaltZero:** 6 dense layers of 512 (about 1.46M parameters). It beat the #2 CodinGame bot 113-87 over 200 games at 400 ms per move (S: https://github.com/farmersrice/saltzero). It is **GPL-3.0**, so do not ship its weights.
- **CodinGame top bots:**
  - The current leaderboard top 3 are Vingte (C++), Angecide (C++) and RoboStac (Rust) (S: CodinGame leaderboard API, read 2026-12-03).
  - Their methods are not public. The forum shows at least two top players using a NN inside MCTS (post #141 above).
  - A 2026 post says plain bitboard UCT plus an exact solver reaches Legend, and the top 100 is possible "without RL" (S: same thread, post #206).
  - Caveat: CodinGame breaks a drawn big board by counting won small boards, while our game calls it a draw. So CodinGame values differ in endgames.

## 2. Weight size

The input is 199 features: 81 cells × 2 players, the forced board as one-hot over 9 boards plus "any", and each small board's status (X won, O won, or drawn) for 9 boards. Heads: 1 value output and 81 policy outputs.

Sizes below are M for gzip -9 on Gaussian random weights. Trained weights usually compress a bit better (E: about 5-15% smaller).

| Architecture | Parameters | f32 raw / gz | f16 raw / gz | int8 raw / gz |
|---|---|---|---|---|
| MLP 199-128-128 | 52,690 | 206 / 191 KB | 103 / 95 KB | 52 / **46 KB** |
| **MLP 199-256-32-32 (NNUE-like)** | 63,186 | 247 / 229 KB | 123 / **114 KB** | 62 / **55 KB** |
| ResNet 4 blocks × 16 channels, 9×9×8 input | 38,292 | 150 / 139 KB | 75 / 69 KB | 37 / 33 KB |
| ResNet 6 × 32 | 131,924 | 515 / 477 KB | 258 / 238 KB | 129 / 115 KB |
| ResNet 10 × 64 | 761,940 | 2,976 / 2,757 KB | 1,488 / 1,372 KB | 744 / 662 KB |
| MLP 6 × 512 (SaltZero-like) | 1,457,746 | 5,694 / 5,275 KB | 2,847 / 2,625 KB | 1,424 / 1,266 KB |

**Verdict on "100-500 KB": too high for the right net.** Plan on 50-120 KB gzipped (int8 or f16 MLP). The net is lazy-loaded for Legend only, so the 150 KB first-load budget is unaffected.

Random weights do not compress, so gzip saves almost nothing. Quantizing is what shrinks the file: f16 halves it and int8 quarters it. Store f16 and convert to f32 at load time. This needs no quantization-aware training, and f16 rarely costs measurable strength in nets this small (E).

## 3. Browser inference speed

Benchmark: hand-written Rust forward passes (`/tmp/nnbench`), built as a bare `wasm32-unknown-unknown` module and timed in Node 24 / V8 (M). The MLP input is sparse: about 33 active features, as in a mid-game position.

| Model | Native evals/s | WASM, no SIMD | WASM + simd128 | µs per eval (SIMD) |
|---|---|---|---|---|
| MLP 199-128-128 f32 | 256,004 | 67,880 | 197,736 | 5.1 |
| MLP 199-256-32-32 f32 | 296,388 | 96,884 | **206,912** | 4.8 |
| MLP 199-256-32 int8 (NNUE-style) | 233,195 | 76,684 | 229,817 | 4.4 |
| ResNet 4×16 f32 (naive direct conv) | 1,919 | 962 | 1,597 | 626 |
| ResNet 6×32 f32 (naive direct conv) | 559 | 203 | 403 | 2,480 |
| Reference: random-playout MCTS iteration | 330,000 | — | 260,000 | 3.8 |

The ResNet code is naive. A tuned im2col+GEMM version would likely be 2-4x faster (E). That is still about 100x slower than the MLP.

**Searches per move at 3 s (E):**

| Search | Desktop WASM SIMD | Phone (3-5x slower, E) |
|---|---|---|
| MCTS-Solver, random playouts | ~780k iterations | ~150-260k |
| PUCT + MLP (4.8 µs eval + ~1 µs tree, E) | ~500k simulations | ~100-170k |
| PUCT + MLP, no SIMD (~3% of browsers) | ~250k | ~50-80k |
| PUCT + ResNet 6×32, tuned | ~3-6k | ~1k |

**Would net-guided search be stronger at equal 3 s? Yes for the MLP (E, high confidence).**
- It gets about 65% as many iterations. Each value is far less noisy than one random playout.
- The policy prior focuses search on a few moves; the average branching factor is about 5 (S: CodinGame post #141).
- uttt.ai shows 1k net-guided simulations beating 10M random-playout simulations with a strong net (S).
- The ResNet is too slow on phones unless the net is very strong. Skip it.

**WASM SIMD** is supported by Chrome 91+, Firefox 89+ and Safari/iOS 16.4+, about 96.8% of global users (S: https://github.com/Fyrd/caniuse, `wasm-simd.json`). Ship a SIMD build and a non-SIMD fallback, or accept about 2.3x slower play for about 3% of users.

### Runtime options

| Runtime | WASM size, gzipped | Notes |
|---|---|---|
| **Hand-written Rust** (recommended) | ≤20 KB for all 5 benchmark models in one module (M); one model ≈ 5-10 KB (E) | About 150 lines for an MLP. Same code natively and in WASM. No dependencies. |
| candle 0.11 (linear + safetensors only) | 231 KB (873 KB raw) (M) | Fine API, but the runtime alone is 4x the weights. |
| tract-onnx 0.23 | 4,467 KB (17.9 MB raw) (M) | Far over budget. A build with only tract-core/NNEF would be smaller (not measured). |
| onnxruntime-web 1.31 | 3,800 KB for `ort-wasm-simd-threaded.wasm` (14.8 MB raw), plus JS (M) | What uttt.ai uses. Far over budget. |
| burn (ndarray backend) | Not measured | Expected to fall between candle and tract (E). |

Use a framework only for training. Export the weights as raw f16 arrays plus a small header (shape and version), and run them with the hand-written forward pass.

## 4. Effort

All lines-of-code and calendar figures are E, for one developer working full days.

| Piece | Minimal: value+policy MLP, one distillation round | Full: plus expert iteration, int8, CI |
|---|---|---|
| Feature encoding, shared by data generation and inference (Rust) | 80 lines | 120 lines (symmetry tables) |
| Data generation binary: self-play, sampling, deep labels, multi-core | 200 lines | 300 lines (net-guided labels) |
| Training: PyTorch CPU, 8x symmetry augmentation, losses, export | 200 lines Python | 350 lines (small-board auxiliary target, int8 export) |
| Rust inference plus golden test against PyTorch on 100 positions | 200 lines | 300 lines (int8, SIMD and non-SIMD builds) |
| PUCT with solver and tree reuse, priors stored per node | 250 lines | 300 lines |
| Lazy-load the weights in the worker (TypeScript) | 40 lines | 60 lines (cache, version check, fallback to MCTS-Solver) |
| Arena changes (`research/prototype/engine/src/arena.rs` already plays equal-time parallel games) | 50 lines | 100 lines (CI strength gate) |
| Tests | 150 lines | 300 lines |
| **Total** | **~1,150 lines (about 950 Rust, 200 Python)** | **~1,800 lines** |
| **Calendar time** | **1.5-2 weeks** | **4-6 weeks** (each extra round costs about 1 day of compute and checks) |

**Compute and money:**
- Data: about 4 h wall on the desktop (from M throughput).
- Training the MLP: 1M positions × 8 symmetries × 10 epochs = 80M samples, so about 0.5 h on CPU (E).
- **A GPU is not needed for the MLP.** For a ResNet 6×32, CPU training takes about 2-3 h (E); a T4 takes about 20 min.
- If a GPU is ever wanted, AWS on-demand prices are g4dn.xlarge (T4) **$0.526/h**, g6.xlarge (L4) $0.805/h and g5.xlarge (A10G) $1.006/h (S: https://instances.vantage.sh/aws/ec2/g4dn.xlarge and the matching pages).
- The desktop has no numpy or torch installed (M). Plan a Python virtual environment with CPU-only torch. Training in Rust with candle is an alternative if staying in one language matters more than the number of examples available.

**Maintenance:** the weights are a versioned file and the net is frozen after training. Rule changes or encoding changes require retraining, which takes about one day. The CI strength gate already planned in `docs/design-low-level.md` ("Legend vs Hard at equal time must stay above a set score") covers regressions.

## 5. Verdict and first experiment

**Verdict: feasible. Use approach (a) with the (b) fallback** built from the same data. This means a 199-256-32-32 MLP with value and policy heads, used in PUCT with the solver and tree reuse kept, shipped as f16 at about 114 KB gzipped, lazy-loaded for Legend. Do not attempt AlphaZero from scratch, Gumbel search, or a CNN.

### Go/no-go experiment (native, about 1 day including coding)

1. **Data.** Play self-play games with MCTS-Solver at 5k iterations per move, with the first 4 moves random. Sample about 8 positions per game, 1M positions in total. Label each with MCTS-Solver at 100k iterations: the root mean value and the visit distribution. Expected time: about 4 h on 48 threads (E).
2. **Train three models on the same data, with 8x symmetry augmentation:**
   - a linear model (option e),
   - a value-only MLP (option b),
   - the value+policy MLP (option a).
3. **Match.** Each candidate plays MCTS-Solver at **equal time: 1 s per move, native**.
   - 200 openings (2 random moves each), each played twice with colors swapped, so **N = 400 games**.
   - Run 24 games at a time, one per physical core, because hyper-threading slows each copy about 26% (M: 315k → 233k it/s).
   - Expected run time: about 15 min per candidate (E: 400 games × ~50 s / 24).
4. **Check in WASM.** Run the winning model in Node WASM-SIMD at 3 s per move for N = 100 games, to confirm the native result carries over.

**Pass rule:** the value+policy MLP scores **at least 60%** (wins + ½ draws) over the 400 games, and the WASM check is above 50%.

| Score | Decision |
|---|---|
| **≥ 60%** | Go: build the minimal version. |
| 55-60% | Run one expert-iteration round (re-label with the net search, or use uttt.ai `stage2-nmcts` if its license allows), then retest. |
| < 55% | No-go. Ship MCTS-Solver at 3 s as planned. |

**Why 60%:**
- 60% is about +70 Elo, roughly half of the gain the solver gave (68%). A smaller gain does not justify a new asset, a training pipeline and retraining on rule changes.
- 60% is also clearly above noise. With N = 400 the standard error of the score is at most 0.5/√400 = **2.5%**, and lower with draws (25-48% of our games were draws in the four 40-game arena runs in `engine-prototype-results.md`, M). So 60% sits 4 standard errors above 50%, and a lucky pass is very unlikely.

**Why N = 400:**
- If the true score is 65%, the chance of seeing less than 60% is about 2% (2 standard errors). So a real gain is unlikely to be missed.
- N = 100 has a 5% standard error, too wide to separate 55% from 60%.
- N = 1,600 would only narrow the error to 1.25%, at 4x the cost.
- 400 games also costs only about 15 minutes on the desktop.

## Data gaps and how to close them

| Gap | Why it matters | How to close |
|---|---|---|
| Real phone speed for playouts and the MLP | Phone simulation counts are estimates (3-5x slower) | Load `/tmp/nnbench/simd.wasm` and the engine WASM in a test page. Time them on one mid-range Android phone and one iPhone. |
| Strength gain of (a) and (b) | All Elo gains above are estimates | Run the go/no-go experiment in section 5. |
| Gzip size of trained weights | Measured only on Gaussian random weights | Gzip the f16 export after the first training run. |
| PUCT tree overhead per simulation (~1 µs assumed) | Changes simulation counts by about ±20% | Time PUCT with a dummy constant-output net in the prototype. |
| Tuned ResNet speed | Only a naive convolution was measured | Only needed if the MLP fails. Write an im2col+GEMM version and re-time. |
| burn WASM size; tract without ONNX | Runtime table incomplete | Not needed if inference is hand-written. Otherwise build each minimally, as in `/tmp/rtsize`. |
| uttt.ai dataset license and format | It could replace our data generation or the second round | Ask the author or check the Google Drive notes. Parse 1k lines and compare against our rules engine. |
| uttt.ai exact win rates | Numbers are drawn as paths in SVG, so no text could be extracted | Read `graphics/evaluation_results.svg` by eye if exact numbers matter. |
| Gumbel paper details | OpenReview blocked automated access | Read https://openreview.net/forum?id=bERaNdoegnO in a browser. It is not needed for the decision. |
| Methods of the current CodinGame top 3 | They show what works best at 100 ms per move | Check the players' forum posts or ask on the CodinGame forum. CodinGame's drawn-board tie-break also differs from our rule. |
