use std::time::Instant;
use uttt_engine_proto::{mcts, random_games, Board};

fn play_match(iters_x: u32, iters_o: u32, seed: u64) -> u8 {
    let mut b = Board::new();
    let mut s = seed;
    let mut buf = [0u8; 81];
    // two random opening moves so games differ
    for _ in 0..2 {
        let n = b.moves(&mut buf);
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        b.play(buf[(s >> 33) as usize % n]);
    }
    loop {
        if let Some(r) = result(&b) {
            return r;
        }
        let it = if turn(&b) == 0 { iters_x } else { iters_o };
        s = s.wrapping_add(0x9E37);
        let mv = mcts(&b, it, s);
        b.play(mv);
    }
}

fn result(b: &Board) -> Option<u8> {
    let mut buf = [0u8; 81];
    // Board fields are private; use moves()==0 plus a playout-free check via a copy
    // Simplest: expose through moves count; a finished game has result != 0.
    // We re-derive by trying: if no moves, game over (draw or win already set).
    let _ = buf;
    if b.is_over() { Some(b.outcome()) } else { None }
}
fn turn(b: &Board) -> u8 { b.side() }

fn main() {
    let n = 200_000;
    let t = Instant::now();
    let xw = random_games(n, 42);
    let dt = t.elapsed().as_secs_f64();
    println!("random games: {:.0}/s  (X wins {:.1}%)", n as f64 / dt, 100.0 * xw as f64 / n as f64);

    for iters in [10_000u32, 100_000] {
        let t = Instant::now();
        let mv = mcts(&Board::new(), iters, 7);
        let dt = t.elapsed().as_secs_f64();
        println!("mcts {iters} iters from start: {:.0} iters/s, move b{} c{}", iters as f64 / dt, mv / 9, mv % 9);
    }

    // Does 3x more search win more? (both sides swap colors)
    let (a, b) = (20_000u32, 60_000u32);
    let games = 20;
    let mut big_wins = 0; let mut small_wins = 0; let mut draws = 0;
    let t = Instant::now();
    for g in 0..games {
        let big_is_x = g % 2 == 0;
        let r = if big_is_x { play_match(b, a, g as u64 * 977 + 1) } else { play_match(a, b, g as u64 * 977 + 1) };
        match (r, big_is_x) {
            (3, _) => draws += 1,
            (1, true) | (2, false) => big_wins += 1,
            _ => small_wins += 1,
        }
    }
    println!("match {b} vs {a} iters, {games} games: bigger wins {big_wins}, smaller wins {small_wins}, draws {draws} ({:.0}s)", t.elapsed().as_secs_f64());
}
