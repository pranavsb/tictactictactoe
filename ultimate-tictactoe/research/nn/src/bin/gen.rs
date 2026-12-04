//! Self-play data generation with our own MCTS-Solver (or the net search for
//! the expert-iteration round). Each worker thread writes its own shard.
//!
//! gen --out DIR --prefix P --games N --threads T [--play-iters 5000]
//!     [--label-iters 100000] [--per-game 8] [--seed S]
//!     [--net FILE --play-sims K --label-sims K]   (net search instead of solver)
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use uttt_nn::data::Record;
use uttt_nn::game::{Board, Rng};
use uttt_nn::net::Net;
use uttt_nn::search::{Budget, NetCfg, Tree};

fn arg<T: std::str::FromStr>(args: &[String], k: &str, d: T) -> T {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out: String = arg(&args, "--out", "data".to_string());
    let prefix: String = arg(&args, "--prefix", "r1".to_string());
    let games: u64 = arg(&args, "--games", 1000);
    let threads: usize = arg(&args, "--threads", 48);
    let play_iters: u32 = arg(&args, "--play-iters", 5000);
    let label_iters: u32 = arg(&args, "--label-iters", 100_000);
    let per_game: usize = arg(&args, "--per-game", 8);
    let seed: u64 = arg(&args, "--seed", 1);
    let net_path: String = arg(&args, "--net", String::new());
    let net = Arc::new(if net_path.is_empty() { None } else { Some(Net::load(&net_path)) });
    let cfg = NetCfg {
        c_puct: arg(&args, "--cpuct", NetCfg::default().c_puct),
        fpu_red: arg(&args, "--fpu", NetCfg::default().fpu_red),
        ptemp: arg(&args, "--ptemp", NetCfg::default().ptemp),
    };
    std::fs::create_dir_all(&out).unwrap();
    let next_game = Arc::new(AtomicU64::new(0));
    let done_pos = Arc::new(AtomicU64::new(0));
    let done_games = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    eprintln!(
        "gen: games={games} threads={threads} play_iters={play_iters} label_iters={label_iters} per_game={per_game} net={net_path:?} cfg={cfg:?}"
    );
    let hs: Vec<_> = (0..threads)
        .map(|t| {
            let (next_game, done_pos, done_games, net) =
                (next_game.clone(), done_pos.clone(), done_games.clone(), net.clone());
            let path = format!("{out}/{prefix}_{t:02}.bin");
            std::thread::spawn(move || {
                let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).unwrap();
                let mut buf = [0u8; 81];
                loop {
                    let g = next_game.fetch_add(1, Ordering::Relaxed);
                    if g >= games {
                        break;
                    }
                    let mut rng = Rng::new(seed.wrapping_mul(1_000_003).wrapping_add(g));
                    let mut b = Board::new();
                    let mut hist: Vec<Board> = Vec::new();
                    let k = 2 + rng.below(5); // 2..=6 random opening plies
                    for _ in 0..k {
                        hist.push(b);
                        let n = b.moves(&mut buf);
                        b.play(buf[rng.below(n)]);
                    }
                    let mut tree = Tree::new(rng.next(), true);
                    while !b.is_over() {
                        hist.push(b);
                        tree.set_root(&b);
                        let (mv, _) = match &*net {
                            None => tree.search_solver(Budget::Iters(play_iters)),
                            Some(n) => tree.search_net(n, Budget::Iters(play_iters), &cfg),
                        };
                        b.play(mv);
                    }
                    let res = b.result;
                    let mut cand: Vec<Board> = hist.into_iter().filter(|h| h.moves(&mut buf) >= 2).collect();
                    let mut bytes = Vec::new();
                    for _ in 0..per_game.min(cand.len()) {
                        let pos = cand.swap_remove(rng.below(cand.len()));
                        let mut lt = Tree::new(rng.next(), false);
                        lt.set_root(&pos);
                        let (q, proven, pol) = match &*net {
                            None => {
                                let (_, st) = lt.search_solver(Budget::Iters(label_iters));
                                (lt.solver_root_value(), st.proven_root, lt.root_policy())
                            }
                            Some(n) => {
                                let (_, st) = lt.search_net(n, Budget::Iters(label_iters), &cfg);
                                (lt.net_root_value(), st.proven_root, lt.root_policy())
                            }
                        };
                        let mut pi = [0u16; 81];
                        for (m, p) in pol {
                            pi[m as usize] = (p * 65535.0).round() as u16;
                        }
                        let me = pos.turn + 1;
                        let z = if res == 3 { 0 } else if res == me { 1 } else { -1 };
                        // root proven -1 => side to move wins
                        let r = Record { board: pos, z, proven: -proven, q, pi, game: g as u32, ply: pos.ply() as u8 };
                        r.write(&mut bytes);
                        done_pos.fetch_add(1, Ordering::Relaxed);
                    }
                    f.write_all(&bytes).unwrap();
                    done_games.fetch_add(1, Ordering::Relaxed);
                }
            })
        })
        .collect();
    let monitor = {
        let (done_pos, done_games) = (done_pos.clone(), done_games.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
            let (p, g) = (done_pos.load(Ordering::Relaxed), done_games.load(Ordering::Relaxed));
            let s = t0.elapsed().as_secs_f64();
            let eta = if g > 0 { (games - g.min(games)) as f64 * s / g as f64 } else { 0.0 };
            eprintln!("[{:.0}s] games {g}/{games} positions {p} ({:.1} pos/s) eta {:.0}s", s, p as f64 / s, eta);
            if g >= games {
                break;
            }
        })
    };
    for h in hs {
        h.join().unwrap();
    }
    let s = t0.elapsed().as_secs_f64();
    eprintln!(
        "DONE games {} positions {} in {:.0}s",
        done_games.load(Ordering::Relaxed),
        done_pos.load(Ordering::Relaxed),
        s
    );
    drop(monitor);
}
