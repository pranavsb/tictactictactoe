//! Throughput: MCTS-Solver iterations/s per thread with T parallel threads,
//! and net evals/s single thread.
use std::time::{Duration, Instant};
use uttt_nn::game::{Board, Rng};
use uttt_nn::net::Net;
use uttt_nn::search::{Budget, NetCfg, Tree};

fn pos(seed: u64, plies: usize) -> Board {
    let mut r = Rng::new(seed);
    let mut b = Board::new();
    let mut buf = [0u8; 81];
    for _ in 0..plies {
        let n = b.moves(&mut buf);
        b.play(buf[r.below(n)]);
        if b.is_over() {
            return Board::new();
        }
    }
    b
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let threads: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let net_path = args.get(2).cloned();
    let t0 = Instant::now();
    let hs: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let mut it = 0u64;
                let s = Instant::now();
                let mut k = 0;
                while s.elapsed() < Duration::from_secs(10) {
                    let mut tr = Tree::new(t as u64 * 100 + k, false);
                    tr.set_root(&pos(t as u64 * 1000 + k, 10));
                    it += tr.search_solver(Budget::Iters(100_000)).1.iters as u64;
                    k += 1;
                }
                it as f64 / s.elapsed().as_secs_f64()
            })
        })
        .collect();
    let r: Vec<f64> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    let tot: f64 = r.iter().sum();
    println!("solver: {threads} threads, {:.0} it/s per thread, {:.2}M it/s total ({:.1}s)", tot / threads as f64, tot / 1e6, t0.elapsed().as_secs_f64());
    if let Some(p) = net_path {
        let net = Net::load(&p);
        let mut tr = Tree::new(1, false);
        let b = pos(5, 10);
        tr.set_root(&b);
        let (_, st) = tr.search_net(&net, Budget::Time(Duration::from_secs(3)), &NetCfg::default());
        println!("net search: {:.0} sims/s single thread, {} nodes", st.iters as f64 / 3.0, st.nodes);
        let mut buf = [0u8; 81];
        let n = b.moves(&mut buf);
        let mut lg = [0f32; 81];
        let s = Instant::now();
        let mut acc = 0.0;
        for _ in 0..1_000_000 {
            acc += net.eval(&b, &buf[..n], &mut lg);
        }
        println!("net eval: {:.0} evals/s ({} legal moves) [{acc:.1}]", 1e6 / s.elapsed().as_secs_f64(), n);
    }
}
