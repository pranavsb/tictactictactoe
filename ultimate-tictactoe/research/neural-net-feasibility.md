# Neural net for the Legend AI: feasibility study (2026-12-03)

Scope: research only. No repo code was changed by this study. Throwaway benchmarks live in `/tmp/nnbench` and `/tmp/rtsize`.

Revision note (evening of 2026-12-03): this version adds measured results read from the experiment crate `research/nn`, which someone else was running while this was written (data generation still in progress at 18:12 UTC). Those numbers are marked **M (research/nn)** and the log file is named. I ran no new benchmarks for this revision, because the data-generation job was using 46 of the 48 threads and any timing would have been skewed.

Labels used on every number:
- **M** = measured on this desktop (Xeon Platinum 8259CL @ 2.5 GHz, 24 cores / 48 threads, Node 24.11.1 / V8).
- **S** = sourced (link given; every link below was reachable on 2026-12-03 unless stated).
- **E** = estimated (reasoning given).

## Short answer

- **Feasible, and cheap.** Train a small MLP (63k parameters) on positions labelled by our own MCTS-Solver, then use it inside the existing search for move priors and leaf values. Skip AlphaZero from scratch.
- **Early evidence is positive.** A first net trained on only 242k positions already scored **61.7% over 60 games** against MCTS-Solver with tree reuse at equal time (100 ms/move, native) (M, research/nn `logs/tune1.log`). That was the best of 5 settings tried on the same openings, so it is optimistic. All 5 settings pooled score 57.5% over 300 games, about 3 standard errors above 50%.
- **Size:** 58 KB gzipped at int8, 114 KB at f16, for real trained weights (M). The earlier "100-500 KB" guess was too high for the net that fits this game. 500 KB only fits a ResNet stored at f32.
- **Speed:** the MLP runs about 207k evaluations/s in WASM with SIMD (M), close to our ~260k random playouts/s. Natively, the net-guided search reached 94% of the solver's iterations per move (M, research/nn).
- **Cost:** 2.3 h of the 48-thread desktop per 1M labelled positions (M, research/nn), and about 20 minutes of CPU training (M). No GPU needed. Allow 1.5-2 weeks for a minimal version and 4-6 weeks for a full one (E).
- **Go/no-go:** finish the running round, then require **at least 60% over 400 games** against MCTS-Solver at equal time, on fresh openings, plus a WASM check.

---

## 1. Approaches compared

The baseline is MCTS-Solver with tree reuse at 3 s per move: about 780k iterations on desktop WASM (M: 260k/s × 3 s), and about 150-260k on a phone (E, 3-5x slower, from `engine-prototype-results.md`).

Elo conversions used throughout: 55% ≈ +35, 60% ≈ +70, 68% ≈ +130 (standard logistic formula, 400·log10(p/(1−p))).

| Option | What it is | Expected gain over MCTS-Solver at equal time | CPU cost | Risk |
|---|---|---|---|---|
| **(a) Distill the search** | Label positions with a deep MCTS-Solver search. Train a policy+value net on them. Use it in PUCT search with the solver kept. Optionally repeat with net-search labels ("expert iteration"). | **+100 to +250 Elo** after 1-2 rounds (E). First interim net: +50 to +80 (M, see below) | 2.3 h wall per 1M positions (M); training ~20 min CPU (M) | Low-medium |
| **(b) Value-only net, or NNUE-style eval** | Same data. The net replaces the random playout; UCT stays. | +50 to +150 Elo (E) | Same as (a) | **Lowest** |
| (c) KataGo tricks | Symmetry augmentation, auxiliary targets, playout-cap randomization | No strength by themselves. They make (a) cheaper per round. | Saves time only in a self-play loop | Medium (more code) |
| (d) Gumbel AlphaZero | Root search that still improves the policy with very few simulations (2-32) | About 0 at 3 s, because we have 100k+ simulations per move. Helps only cheap self-play. | n/a | Medium |
| (e) Linear / Texel-tuned eval | Hand-picked features, weights fitted by logistic regression | 0 to +80 Elo (E) | Minutes | Medium: likely weak |
| (f) Reuse existing nets or data | uttt.ai datasets (16M labelled positions); SaltZero / uttt.ai nets | Data: as (a), minus data generation. Nets: unusable as they are (too big, or GPL). | Download only | Medium (license, format) |
| AlphaZero from scratch | Self-play reinforcement learning from random weights | Highest ceiling | Weeks (S: uttt.ai took 10 weeks on 1 PC + 2 GPUs) | High |

### Measured so far in research/nn (interim, not the final test)

The crate `research/nn` implements option (a): a 199-256-32-32 MLP with value and policy heads, trained in Rust, used in PUCT with the solver logic and tree reuse (`src/search.rs`, `src/net.rs`).

| Item | Result | Source |
|---|---|---|
| Our MCTS-Solver + tree reuse vs prototype MCTS-Solver (no reuse), 100 ms | 33 W / 16 L / 31 D over 80 games = **60.6%** (se 4.2%) | `logs/sanity_solver_vs_proto_100ms.log` |
| Data generation, 46 threads, 5k iterations per played move, 100k per label, 8 positions per game | **121.5 positions/s** → 1M positions in 2.3 h | `logs/gen_r1.log` |
| Training, 242k positions, 16 epochs, 2 threads | 263 s total; val policy top-1 35%, value sign accuracy 68% | `logs/train_interim_lr5.log` |
| Net search vs MCTS-Solver + reuse, 100 ms, 60 games each, 5 settings (c_puct 1.0-4.0, FPU 0-0.2) | Best (c_puct 1.0): 29 W / 15 L / 16 D = **61.7%** (se 5.4%). Range 54.2-61.7%. Pooled 133 W / 88 L / 79 D = **57.5%** (se ≈ 2.4%, E). | `logs/tune1.log` |
| Iterations per move at 100 ms, net vs solver | 42,182 vs 45,072 (**94%**) | `logs/tune1.log` |

What this tells us:
- Tree reuse alone is worth about +75 Elo at 100 ms. So the Legend baseline is stronger than the 68%-vs-plain number suggests, and the net must beat that stronger baseline. The interim net does.
- The 61.7% is optimistic, because c_puct was picked on the same 30 openings it was scored on. The pooled 57.5% is a fairer interim number.
- The net was trained on 242k positions; the running round targets 1.6M. More data usually helps a net this size (E). A larger interim set (513k) was mid-training at 18:11 UTC with lower validation error than the 242k run at the same epoch (`logs/train_interim_540k.log`).
- All of this is native at 100 ms. Whether the gain holds at 3 s in WASM is the open question (section 5).

### Evidence behind each row

**(a) Distillation works for this exact game.**
- uttt.ai first trained only on positions labelled by plain random-playout MCTS. Its "initial self-play dataset was generated from pure MCTS simulations (random playouts are faster and better than random Policy-Value Network predictions)". Then NMCTS1 and NMCTS2 (one more round on its own search's labels) were compared against MCTS at 10M simulations, with the net search using only 1k or 10k (S: https://github.com/arnowaczynski/utttai README, "Evaluation results"). The exact win rates are drawn in an SVG and could not be extracted as text.
- Its first dataset was 8.0M positions at an average of 1.36M simulations each (S: https://github.com/arnowaczynski/utttai/blob/main/datasets/README.md).
- The general method is Expert Iteration (S: Anthony et al. 2017, https://arxiv.org/abs/1705.08439).
- Matching uttt.ai's label depth would take about 11 days on our desktop (E: 1.09e13 iterations / ~12M per s). We do not need that depth to beat a 3 s search, and the interim result already shows gains with 100k-iteration labels.

**(b) Value-only is the simplest step.**
- It changes one function: playout → eval. UCT, the solver and tree reuse stay.
- It loses the policy prior, which is what lets the search ignore bad moves. So the expected gain is lower than (a).
- At CodinGame, jacek wrote: "I'm using mcts 'ept' with one-hots NN (very similar to NNUE), and afaik reCurse uses mcts with CNN for his bot. The average branching factor seems like about 5" (S: https://forum.codingame.com/t/22616/141, 2022-02-12). "EPT" means early playout termination: an evaluation replaces the end of the playout.
- NNUE background: https://github.com/official-stockfish/nnue-pytorch/blob/master/docs/nnue.md and https://www.chessprogramming.org/NNUE.

**(c) KataGo.**
- KataGo reports a "50x reduction in computation over comparable methods" in Go (S: https://arxiv.org/abs/1902.10565).
- Most of that comes from Go-specific targets and scale. Three tricks are cheap and worth copying:
  - 8-way symmetry augmentation. Rotating or flipping the whole 9×9 board keeps the "send" rule valid. research/nn already does this (`sym_board` in `src/game.rs`).
  - An auxiliary target: predict who wins each small board, like KataGo's ownership target.
  - Playout-cap randomization, only if we run a self-play loop.

**(d) Gumbel.**
- Gumbel MuZero "guarantees a policy improvement if the action values are correctly evaluated" with few simulations (S: https://github.com/google-deepmind/mctx README; paper at https://openreview.net/forum?id=bERaNdoegnO, which returned a bot-check page and could not be read).
- It pays off when each simulation is an expensive network call. We get 100k+ simulations per move, so it is not worth the code.

**(e) Linear eval.**
- Vingte, today's #1 on the CodinGame leaderboard, wrote in 2018 that evaluation functions "are difficult to find for this game" (S: https://forum.codingame.com/t/22616/59).
- Our own smarter playouts gave 52% over 40 games, no clear gain (M, `engine-prototype-results.md`).
- Texel tuning: https://www.chessprogramming.org/Texel%27s_Tuning_Method.
- Recommendation: fit a linear model on the same data as (a) as a free baseline. Do not ship it alone.

**(f) Existing nets and data.**
- **uttt.ai** (Apache-2.0, S: GitHub API):
  - Its net has 5M parameters (about 20 MB) and runs in the browser at 75 simulations/s on desktop and 2.5/s on a phone (S: `website/src/blog/Blog.js` in the repo). Far too slow for us.
  - Its datasets are useful: `stage1-mcts` (8.0M positions, 815 MB) and `stage2-nmcts` (8.0M positions labelled by the net search at 10k simulations, 481 MB), on Google Drive (S: datasets README). They carry no separate license; check before use.
  - Its rule matches ours: a decided target board frees the next move (S: `utttpy/game/ultimate_tic_tac_toe.py`).
- **SaltZero** (GPL-3.0, S: GitHub API): 6 dense layers of 512. "After 200 games played with a fixed 400ms per move, SaltZero v0.0.3 beat NinjaDoggy's bot with a score of 113 to 87" (+65 =96 −39) (S: https://github.com/farmersrice/saltzero). Do not ship its weights. Two useful design points from its README:
  - It uses only dense layers, because convolutions that span two small boards mix unrelated cells. This supports the MLP choice.
  - Its gate for a new net is "≥ 52.5% at 400 games". Our 60% bar is stricter on purpose (section 5).
- **CodinGame top bots:**
  - Top 3 today: Vingte (C++), Angecide (C++), RoboStac (Rust) (S: CodinGame leaderboard API, read 2026-12-03). Their methods are not public.
  - A 2026 post: "A plain bitboard UCT with an exact solver can easily take you from Gold to Legend … A faster version can reach the top 100 without RL" (S: https://forum.codingame.com/t/22616/206).
  - Caveat: CodinGame breaks a drawn big board by counting won small boards; our game calls it a draw. CodinGame values differ in endgames.

## 2. Weight size

Input: 199 binary features (81 cells × 2 players, forced board as one-hot over 9 boards plus "any", and each small board's status X won / O won / drawn). Heads: 1 value output and 81 policy logits.

Sizes are gzip -9. Rows with a raw/gz pair were measured on Gaussian random weights (M). The bold row was also measured on **trained** weights from research/nn (M).

| Architecture | Parameters | f32 raw / gz | f16 raw / gz | int8 raw / gz |
|---|---|---|---|---|
| MLP 199-128-128 | 52,690 | 206 / 191 KB | 103 / 95 KB | 52 / 46 KB |
| **MLP 199-256-32-32, random weights** | 63,186 | 247 / 229 KB | 123 / 114 KB | 62 / 55 KB |
| **MLP 199-256-32-32, trained (`net_lr5`)** | 63,186 | 247 / **229 KB** | 123 / **114 KB** | 63 / **58 KB** |
| ResNet 4 blocks × 16 channels, 9×9×8 input | 38,292 | 150 / 139 KB | 75 / 69 KB | 37 / 33 KB |
| ResNet 6 × 32 | 131,924 | 515 / 477 KB | 258 / 238 KB | 129 / 115 KB |
| ResNet 10 × 64 | 761,940 | 2,976 / 2,757 KB | 1,488 / 1,372 KB | 744 / 662 KB |
| MLP 6 × 512 (SaltZero-like) | 1,457,746 | 5,694 / 5,275 KB | 2,847 / 2,625 KB | 1,424 / 1,266 KB |

(Trained file bytes: f32 252,750 → 234,481 gz; f16 126,378 → 116,914 gz; int8 64,592 → 59,883 gz. KB = 1,024 bytes.)

- **Trained weights compress no better than random ones** (about 7%). My earlier estimate of "5-15% smaller" was wrong at the low end and should be dropped. Quantization is what shrinks the file.
- In research/nn, f16 and int8 copies of the trained net gave the same validation numbers as f32 to 3 decimals (M, `logs/train_interim_l75.log`). So int8 is free in accuracy at this size, though the int8 search speed path is not yet tested.
- **Verdict on "100-500 KB": too high.** Plan on 58 KB (int8) to 114 KB (f16) gzipped. It is lazy-loaded for Legend only, so the 150 KB first-load budget is unaffected.

## 3. Browser inference speed

Benchmark: hand-written Rust forward passes (`/tmp/nnbench`), built as a bare `wasm32-unknown-unknown` module, timed in Node 24 / V8 (M, measured earlier today on an idle machine). The MLP input is sparse: about 33 active features, as in a mid-game position.

| Model | Native evals/s | WASM, no SIMD | WASM + simd128 | µs per eval (SIMD) |
|---|---|---|---|---|
| MLP 199-128-128 f32 | 256,004 | 67,880 | 197,736 | 5.1 |
| MLP 199-256-32-32 f32 | 296,388 | 96,884 | **206,912** | 4.8 |
| MLP 199-256-32 int8 (NNUE-style) | 233,195 | 76,684 | 229,817 | 4.4 |
| ResNet 4×16 f32 (naive direct conv) | 1,919 | 962 | 1,597 | 626 |
| ResNet 6×32 f32 (naive direct conv) | 559 | 203 | 403 | 2,480 |
| Reference: random-playout MCTS iteration | 330,000 | — | 260,000 | 3.8 |

The ResNet code is naive. A tuned im2col+GEMM version would likely be 2-4x faster (E), still about 100x slower than the MLP.

**Simulations per move at 3 s:**

| Search | Desktop WASM SIMD | Phone (3-5x slower, E) |
|---|---|---|
| MCTS-Solver, random playouts | ~780k (M rate × 3 s) | ~150-260k |
| PUCT + MLP | ~500-730k (E: 65% from eval cost alone; native search measured 94%, M) | ~100-240k |
| PUCT + MLP, no SIMD (~3% of browsers) | ~250k (E) | ~50-80k |
| PUCT + ResNet 6×32, tuned | ~3-6k (E) | ~1k |

The native ratio (94%) is better than the eval-cost estimate (65%) because a random playout also costs time, and a net call at a leaf replaces a whole playout (M: research/nn `logs/tune1.log`).

**Would the net-guided search be stronger at equal 3 s? Yes for the MLP (E, medium-high confidence).**
- It gets most of the iterations, and each leaf value is far less noisy than one random playout.
- The policy prior concentrates search on a few of the ~5 moves that matter on average (S: CodinGame post #141).
- It already wins at 100 ms natively (M, interim). A risk is that the gain shrinks at 3 s, because random-playout MCTS improves with more time too (13 W / 1 L / 6 D for 3x more iterations, M, `engine-prototype-results.md`). That is why the go/no-go test includes a 3 s WASM check.
- The ResNet is too slow on phones unless the net is very strong. Skip it.

**WASM SIMD** works in Chrome 91+, Firefox 89+ and Safari/iOS 16.4+, about 96.8% of global users (S: https://github.com/Fyrd/caniuse, `wasm-simd.json`). Ship a SIMD build plus a non-SIMD fallback, or accept ~2.3x slower Legend for ~3% of users. research/nn already has both builds (`wasm/target-simd`, `wasm/target-nosimd`).

### Runtime options

| Runtime | WASM size, gzipped | Notes |
|---|---|---|
| **Hand-written Rust** (recommended) | ≤20 KB for all 5 benchmark models in one module (M); one model ≈ 5-10 KB (E) | research/nn `src/net.rs` is 300 lines including f16/int8 file formats. Same code natively and in WASM. No dependencies. |
| candle 0.11 (linear + safetensors only) | 231 KB (873 KB raw) (M) | The runtime alone is 4x the weights. |
| tract-onnx 0.23 | 4,467 KB (17.9 MB raw) (M) | Far over budget. tract-core/NNEF alone not measured. |
| onnxruntime-web 1.31 | 3,800 KB for `ort-wasm-simd-threaded.wasm` (14.8 MB raw), plus JS (M) | What uttt.ai uses. Far over budget. |
| burn (ndarray backend) | Not measured | Expected between candle and tract (E). |

## 4. Effort

### Measured reference: research/nn

research/nn is a working prototype of the minimal version, minus browser integration. It is **2,503 lines** (M, `wc -l`): game rules + symmetry 235, features + MLP + weight files 300, PUCT/solver search 455, data format 104, Rust training 334 + 172, data generation 135, arena 207, bench 63, WASM wrapper 116 + 116 JS, tests 259. It trains in pure Rust, so **no Python or PyTorch is needed**, which suits a Rust-strong owner.

### Estimate for production (E, one developer, full days)

| Piece | Minimal: value+policy MLP, one distillation round | Full: plus expert iteration, int8, CI |
|---|---|---|
| Move research/nn pieces into the engine crate (features, net, PUCT search) | 800 lines, mostly copied | 900 lines |
| Data generation + training (keep as an offline tool crate) | Reuse as is (~750 lines) | +200 lines (net-guided labels, small-board auxiliary target) |
| Lazy-load weights in the worker (TypeScript) | 40 lines | 60 lines (cache, version check, fallback to MCTS-Solver) |
| Weight file versioning + golden test (Rust outputs on 100 fixed positions) | 60 lines | 100 lines |
| Arena / strength gate | Reuse arena | 100 lines (CI gate) |
| Tests | 150 lines | 300 lines |
| **New production code** | **~1,050 lines** (≈1,000 Rust, 40-60 TypeScript) | **~1,650 lines** |
| **Calendar time** | **1.5-2 weeks** | **4-6 weeks** (each extra round ≈ 1 day of compute and checks) |

The calendar times are unchanged from my earlier estimate, but the risk is lower, because the riskiest parts (training without Python, net search, WASM builds) already exist and run.

### Compute and money

- Data: 2.3 h wall per 1M positions on 46 threads (M). The running round (200k games, 1.6M positions) is due to take about 3.7 h (M, `logs/gen_r1.log` ETA).
- Training: 513k positions × 16 epochs ≈ 9-10 min on 2 threads (M, ~35 s/epoch). 1.6M positions ≈ 30 min on 2 threads, less with more threads (E).
- **No GPU needed for the MLP.** A ResNet would take hours on CPU; if ever needed, AWS on-demand is g4dn.xlarge (T4) **$0.526/h**, g6.xlarge (L4) $0.805/h, g5.xlarge (A10G) $1.006/h (S: https://instances.vantage.sh/aws/ec2/g4dn.xlarge and the matching pages).

### Maintenance

The weights are a versioned file; the net is frozen after training. A rule change or feature-encoding change means retraining, about half a day of unattended compute. The planned CI strength gate (`docs/design-low-level.md`: "Legend vs Hard at equal time must stay above a set score") catches regressions.

## 5. Verdict and first experiment

**Verdict: feasible. Use approach (a)** — a 199-256-32-32 MLP with value and policy heads, in PUCT with the solver and tree reuse kept, shipped at int8 (58 KB gz) or f16 (114 KB gz), lazy-loaded for Legend only. Keep the value-only variant (b) as the fallback from the same data. Do not attempt AlphaZero from scratch, Gumbel search, or a CNN.

### Go/no-go experiment

Steps 1-2 are already running in research/nn. The remaining steps are what decides go or no-go.

1. **Data** (running): 200k self-play games with MCTS-Solver at 5k iterations per move, 8 positions per game, labelled at 100k iterations. About 3.7 h.
2. **Train** on the full 1.6M positions with 8x symmetry. Also train a linear model (e) and a value-only MLP (b) on the same data, as controls.
3. **Tune on separate openings.** Pick c_puct and FPU on a tuning seed, as `logs/tune1.sh` does. Then freeze them.
4. **Match on fresh openings:** net search vs MCTS-Solver + tree reuse, **1 s per move, native**, 200 openings × 2 colors = **N = 400 games**, 24 at a time (one per physical core; hyper-threading cut per-copy speed 26% earlier, M). About 15 min per candidate (E: 400 × ~50 s / 24).
5. **WASM check:** the chosen net in Node WASM-SIMD at **3 s per move**, N = 100 games.

**Pass rule:** ≥ 60% over the 400 native games, and > 50% in the 100 WASM games.

| Score (400 games) | Decision |
|---|---|
| **≥ 60%** | Go: build the minimal version. |
| 55-60% | One expert-iteration round (re-label with the net search, or use uttt.ai `stage2-nmcts` if its license allows), then retest. |
| < 55% | No-go. Ship MCTS-Solver + tree reuse at 3 s as planned. |

**Why 60%:**
- 60% is about +70 Elo, roughly the gain tree reuse alone gave (60.6%, M) and about half of what the solver gave over plain MCTS (68%, M). A smaller gain does not justify a new asset, a training pipeline and retraining on rule changes.
- It is clearly above noise. With N = 400 the standard error of the score is at most 0.5/√400 = **2.5%**, and lower with draws (26-48% of our games were draws, M). So 60% is 4 standard errors above 50%.
- It is stricter than SaltZero's 52.5% gate on purpose: SaltZero gated new nets against old nets inside one pipeline, while we are deciding whether to build the pipeline at all.
- The interim pooled result (57.5% at 100 ms on 242k positions) sits just under the bar. That is the right place for a threshold: a full-data net should clear it if the approach is worth it, and a flat result would mean it is not.

**Why fresh openings:** the interim 61.7% chose c_puct on the same openings it was scored on. Tuning and scoring on the same games inflates the score.

**Why N = 400:**
- If the true score is 65%, the chance of seeing under 60% is about 2% (2 standard errors). A real gain is unlikely to be missed.
- N = 100 has a 5% standard error, too wide to tell 55% from 60%.
- N = 1,600 only narrows the error to 1.25%, at 4x the cost.

**Why 100 WASM games is enough for the second check:** it only has to show the native result carries over to the browser setting (3 s, WASM). Against an expected ~60%+, a 50% bar with 5% standard error fails a true 60% net only about 2% of the time.

## Data gaps and how to close them

| Gap | Why it matters | How to close |
|---|---|---|
| Final strength on full data, at 1 s and 3 s | All gains beyond the interim 100 ms result are estimates | Finish steps 2-5 of section 5. |
| Gain may shrink with more time | Random-playout MCTS also improves with time; interim results are at 100 ms only | The 1 s native match and 3 s WASM check in section 5. |
| Real phone speed of playouts and the MLP | Phone numbers are 3-5x-slower estimates | Load `/tmp/nnbench/simd.wasm` or research/nn's WASM build in a test page; time on one mid-range Android phone and one iPhone. |
| Net search speed in WASM | Only native search speed (94%) and WASM eval speed were measured | Run `research/nn/wasm/run.cjs` on an idle machine and compare iterations/move with the solver build. |
| int8 inference in the search | int8 accuracy matched f32, but search speed and strength with int8 untested | One 400-game match with the int8 file. |
| burn WASM size; tract without ONNX | Runtime table incomplete | Not needed if inference stays hand-written. |
| uttt.ai dataset license and format | Could replace a data-generation round | Ask the author or read the Google Drive notes; parse 1k lines and replay them in our rules engine. |
| uttt.ai exact win rates | Drawn in SVG, no text to extract | Read `graphics/evaluation_results.svg` by eye if needed. |
| Gumbel paper details | OpenReview blocked automated access | Read https://openreview.net/forum?id=bERaNdoegnO in a browser. Not needed for the decision. |
| Methods of the current CodinGame top 3 | Would show what wins at 100 ms per move | Ask on the CodinGame forum. Remember the different drawn-board tie-break. |
