//! Equal-time matches. Each opening (2 random plies, all distinct) is played
//! twice with colors swapped. One game per thread; both sides of a game run
//! on the same thread, so they get equal single-thread time.
//!
//! arena --a SPEC --b SPEC [--openings 200] [--ms 1000] [--par 24] [--seed 1]
//! SPEC: solver | proto | net:PATH[,cpuct,fpu,ptemp]
//!   solver = our MCTS-Solver copy with tree reuse (planned Legend)
//!   proto  = prototype v2::search, Cfg{smart:false, solver:true}, no reuse
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uttt_nn::game::{Board, Rng};
use uttt_nn::net::Net;
use uttt_nn::search::{Budget, NetCfg, Tree};

fn arg<T: std::str::FromStr>(args: &[String], k: &str, d: T) -> T {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d)
}

#[derive(Clone)]
enum Spec {
    Solver,
    Proto,
    Net(Arc<Net>, NetCfg),
}

fn parse(s: &str) -> Spec {
    if s == "solver" {
        Spec::Solver
    } else if s == "proto" {
        Spec::Proto
    } else if let Some(r) = s.strip_prefix("net:") {
        let parts: Vec<&str> = r.split(',').collect();
        let mut c = NetCfg::default();
        if parts.len() >= 4 {
            c.c_puct = parts[1].parse().unwrap();
            c.fpu_red = parts[2].parse().unwrap();
            c.ptemp = parts[3].parse().unwrap();
        }
        Spec::Net(Arc::new(Net::load(parts[0])), c)
    } else {
        panic!("bad spec {s}")
    }
}

struct Player {
    spec: Spec,
    tree: Tree,
    iters: u64,
    moves: u64,
}

impl Player {
    fn mv(&mut self, b: &Board, hist: &[u8], d: Duration, seed: u64) -> u8 {
        self.moves += 1;
        match &self.spec {
            Spec::Proto => {
                let mut pb = uttt_engine_proto::Board::new();
                for &m in hist {
                    pb.play(m);
                }
                let cfg = uttt_engine_proto::v2::Cfg { smart: false, solver: true };
                let (m, st) = uttt_engine_proto::v2::search(&pb, d, cfg, seed);
                self.iters += st.iters as u64;
                m
            }
            Spec::Solver => {
                self.tree.set_root(b);
                let (m, st) = self.tree.search_solver(Budget::Time(d));
                self.iters += st.iters as u64;
                m
            }
            Spec::Net(n, c) => {
                self.tree.set_root(b);
                let (m, st) = self.tree.search_net(n, Budget::Time(d), c);
                self.iters += st.iters as u64;
                m
            }
        }
    }
}

/// Returns (+1 A wins / 0 draw / -1 B wins, plies, A iters/move, B iters/move).
fn game(a: &Spec, b: &Spec, a_is_x: bool, opening: [u8; 2], d: Duration, seed: u64) -> (i32, usize, f64, f64) {
    let mut pa = Player { spec: a.clone(), tree: Tree::new(seed ^ 0xA, true), iters: 0, moves: 0 };
    let mut pb = Player { spec: b.clone(), tree: Tree::new(seed ^ 0xB, true), iters: 0, moves: 0 };
    let mut bd = Board::new();
    let mut hist: Vec<u8> = Vec::new();
    for m in opening {
        bd.play(m);
        hist.push(m);
    }
    let mut k = 0u64;
    while !bd.is_over() {
        k += 1;
        let s = seed ^ k.wrapping_mul(0x9E3779B97F4A7C15);
        let a_turn = (bd.turn == 0) == a_is_x;
        let m = if a_turn { pa.mv(&bd, &hist, d, s) } else { pb.mv(&bd, &hist, d, s) };
        bd.play(m);
        hist.push(m);
    }
    let r = match (bd.result, a_is_x) {
        (3, _) => 0,
        (1, true) | (2, false) => 1,
        _ => -1,
    };
    (r, hist.len(), pa.iters as f64 / pa.moves.max(1) as f64, pb.iters as f64 / pb.moves.max(1) as f64)
}

/// `count` distinct 2-ply openings from `seed`, skipping `banned`.
fn gen_openings(seed: u64, count: usize, banned: &[[u8; 2]]) -> Vec<[u8; 2]> {
    let mut rng = Rng::new(seed);
    let mut ops: Vec<[u8; 2]> = Vec::new();
    let mut buf = [0u8; 81];
    while ops.len() < count {
        let mut bd = Board::new();
        let n = bd.moves(&mut buf);
        let m1 = buf[rng.below(n)];
        bd.play(m1);
        let n = bd.moves(&mut buf);
        let m2 = buf[rng.below(n)];
        if !ops.contains(&[m1, m2]) && !banned.contains(&[m1, m2]) {
            ops.push([m1, m2]);
        }
    }
    ops
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sa: String = arg(&args, "--a", "solver".to_string());
    let sb: String = arg(&args, "--b", "solver".to_string());
    let openings: usize = arg(&args, "--openings", 200);
    let ms: u64 = arg(&args, "--ms", 1000);
    let par: usize = arg(&args, "--par", 24);
    let seed: u64 = arg(&args, "--seed", 1);
    // --exclude "seed:count,seed:count": drop openings used by earlier runs
    let exclude: String = arg(&args, "--exclude", String::new());
    let (a, b) = (parse(&sa), parse(&sb));
    let mut banned: Vec<[u8; 2]> = Vec::new();
    for e in exclude.split(',').filter(|e| !e.is_empty()) {
        let (s, c) = e.split_once(':').expect("seed:count");
        banned.extend(gen_openings(s.parse().unwrap(), c.parse().unwrap(), &[]));
    }
    let ops = gen_openings(seed, openings, &banned);
    if !banned.is_empty() {
        banned.sort();
        banned.dedup();
        eprintln!("excluded {} distinct tuning openings", banned.len());
    }
    let jobs: Vec<(usize, bool)> = (0..openings).flat_map(|o| [(o, true), (o, false)]).collect();
    let next = Arc::new(AtomicUsize::new(0));
    let results = Arc::new(Mutex::new(Vec::new()));
    let t0 = Instant::now();
    eprintln!("arena: A={sa} B={sb} openings={openings} games={} ms={ms} par={par}", jobs.len());
    let hs: Vec<_> = (0..par)
        .map(|_| {
            let (next, results, jobs, ops, a, b) =
                (next.clone(), results.clone(), jobs.clone(), ops.clone(), a.clone(), b.clone());
            std::thread::spawn(move || loop {
                let j = next.fetch_add(1, Ordering::Relaxed);
                if j >= jobs.len() {
                    break;
                }
                let (o, a_is_x) = jobs[j];
                let r = game(&a, &b, a_is_x, ops[o], Duration::from_millis(ms), seed * 1_000_003 + j as u64);
                println!(
                    "game {j} opening {o} [{},{}] a_is_x {a_is_x} result {} plies {} a_iters/move {:.0} b_iters/move {:.0}",
                    ops[o][0], ops[o][1], r.0, r.1, r.2, r.3
                );
                let mut g = results.lock().unwrap();
                g.push((j, r));
                let n = g.len();
                if n % 20 == 0 {
                    let w = g.iter().filter(|x| x.1 .0 == 1).count();
                    let l = g.iter().filter(|x| x.1 .0 == -1).count();
                    let d = n - w - l;
                    eprintln!(
                        "[{:.0}s] {n}/{} games: A {w} W, {l} L, {d} D, score {:.1}%",
                        t0.elapsed().as_secs_f64(),
                        jobs.len(),
                        100.0 * (w as f64 + 0.5 * d as f64) / n as f64
                    );
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    let g = results.lock().unwrap();
    let n = g.len() as f64;
    let w = g.iter().filter(|x| x.1 .0 == 1).count();
    let l = g.iter().filter(|x| x.1 .0 == -1).count();
    let d = g.len() - w - l;
    let scores: Vec<f64> = g.iter().map(|x| (x.1 .0 as f64 + 1.0) / 2.0).collect();
    let mean = scores.iter().sum::<f64>() / n;
    let var = scores.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    let se = (var / n).sqrt();
    let ax = g.iter().filter(|x| jobs[x.0].1);
    let (mut axw, mut axl, mut axn) = (0, 0, 0);
    for x in ax {
        axn += 1;
        if x.1 .0 == 1 {
            axw += 1
        } else if x.1 .0 == -1 {
            axl += 1
        }
    }
    let ai = g.iter().map(|x| x.1 .2).sum::<f64>() / n;
    let bi = g.iter().map(|x| x.1 .3).sum::<f64>() / n;
    let plies = g.iter().map(|x| x.1 .1 as f64).sum::<f64>() / n;
    println!(
        "SUMMARY A={sa} B={sb} ms={ms} games={} A wins {w} losses {l} draws {d} score {:.2}% se {:.2}% | A as X: {axw}W {axl}L {}D of {axn} | A as O: {}W {}L {}D | A iters/move {ai:.0} B iters/move {bi:.0} | mean plies {plies:.1} | {:.0}s",
        g.len(),
        100.0 * mean,
        100.0 * se,
        axn - axw - axl,
        w - axw,
        l - axl,
        d - (axn - axw - axl),
        t0.elapsed().as_secs_f64()
    );
}
