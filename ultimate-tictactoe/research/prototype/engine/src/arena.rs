//! Equal-time matches between MCTS variants. Games run in parallel threads.
use std::time::Duration;
use uttt_engine_proto::v2::{search, Cfg};
use uttt_engine_proto::Board;

fn game(a: Cfg, b: Cfg, a_is_x: bool, ms: u64, seed: u64) -> i32 {
    let mut bd = Board::new();
    let mut s = seed;
    let mut buf = [0u8; 81];
    for _ in 0..2 {
        let count = bd.moves(&mut buf);
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        bd.play(buf[(s >> 33) as usize % count]);
    }
    let mut k = 0u64;
    while !bd.is_over() {
        let a_turn = (bd.side() == 0) == a_is_x;
        let cfg = if a_turn { a } else { b };
        k += 1;
        let (mv, _) = search(&bd, Duration::from_millis(ms), cfg, seed ^ (k.wrapping_mul(0x9E3779B97F4A7C15)));
        bd.play(mv);
    }
    match (bd.outcome(), a_is_x) {
        (3, _) => 0,
        (1, true) | (2, false) => 1,
        _ => -1,
    }
}

fn duel(name: &str, a: Cfg, b: Cfg, games: u32, ms: u64) {
    let hs: Vec<_> = (0..games)
        .map(|g| std::thread::spawn(move || game(a, b, g % 2 == 0, ms, g as u64 * 7919 + 13)))
        .collect();
    let r: Vec<i32> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    let w = r.iter().filter(|&&x| x == 1).count();
    let l = r.iter().filter(|&&x| x == -1).count();
    let d = r.iter().filter(|&&x| x == 0).count();
    println!(
        "{name}: A wins {w}, B wins {l}, draws {d}  (A score {:.0}%)",
        100.0 * (w as f64 + 0.5 * d as f64) / games as f64
    );
}

fn main() {
    let plain = Cfg { smart: false, solver: false };
    let smart = Cfg { smart: true, solver: false };
    let solver = Cfg { smart: false, solver: true };
    let both = Cfg { smart: true, solver: true };
    let ms = 100;
    let games = 40;
    for (label, c) in [("plain", plain), ("smart", smart), ("solver", solver), ("both", both)] {
        let (_, st) = search(&Board::new(), Duration::from_millis(ms), c, 1);
        println!("{label}: {} iters in {ms} ms from start", st.iters);
    }
    println!("--- {games} games each, {ms} ms per move, colors alternate ---");
    duel("smart playouts (A) vs plain (B)", smart, plain, games, ms);
    duel("solver (A) vs plain (B)", solver, plain, games, ms);
    duel("smart+solver (A) vs plain (B)", both, plain, games, ms);
    duel("smart+solver (A) vs smart (B)", both, smart, games, ms);
}
