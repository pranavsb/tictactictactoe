//! Throwaway research prototype: Ultimate TicTacToe rules + MCTS.
//! Usual rule: sent to a won or full board => play anywhere open.
use wasm_bindgen::prelude::*;

const LINES: [u16; 8] = [0x007, 0x038, 0x1C0, 0x049, 0x092, 0x124, 0x111, 0x054];
const FULL: u16 = 0x1FF;

#[inline]
fn has_line(m: u16) -> bool {
    LINES.iter().any(|&l| m & l == l)
}

#[derive(Clone, Copy)]
pub struct Board {
    cells: [[u16; 9]; 2], // per player, per small board, 9-bit masks
    won: [u16; 2],        // small boards won per player
    closed: u16,          // won or full small boards
    forced: u8,           // 0..8, or 9 = anywhere
    turn: u8,             // 0 = X, 1 = O
    result: u8,           // 0 ongoing, 1 X wins, 2 O wins, 3 draw
}

impl Board {
    pub fn new() -> Self {
        Board { cells: [[0; 9]; 2], won: [0; 2], closed: 0, forced: 9, turn: 0, result: 0 }
    }

    /// Legal moves as (board*9 + cell). Returns count.
    pub fn moves(&self, out: &mut [u8; 81]) -> usize {
        let mut n = 0;
        let mut push_board = |b: usize, out: &mut [u8; 81]| {
            let mut free = !(self.cells[0][b] | self.cells[1][b]) & FULL;
            while free != 0 {
                let c = free.trailing_zeros() as usize;
                out[n] = (b * 9 + c) as u8;
                n += 1;
                free &= free - 1;
            }
        };
        if self.forced < 9 && self.closed & (1 << self.forced) == 0 {
            push_board(self.forced as usize, out);
        } else {
            for b in 0..9 {
                if self.closed & (1 << b) == 0 {
                    push_board(b, out);
                }
            }
        }
        n
    }

    pub fn is_over(&self) -> bool { self.result != 0 }
    pub fn outcome(&self) -> u8 { self.result }
    pub fn side(&self) -> u8 { self.turn }

    pub fn play(&mut self, mv: u8) {
        let (b, c) = ((mv / 9) as usize, (mv % 9) as usize);
        let p = self.turn as usize;
        self.cells[p][b] |= 1 << c;
        if has_line(self.cells[p][b]) {
            self.won[p] |= 1 << b;
            self.closed |= 1 << b;
            if has_line(self.won[p]) {
                self.result = 1 + p as u8;
            }
        } else if (self.cells[0][b] | self.cells[1][b]) == FULL {
            self.closed |= 1 << b;
        }
        if self.result == 0 && self.closed == FULL {
            self.result = 3;
        }
        self.forced = c as u8;
        self.turn ^= 1;
    }
}

struct Rng(u64);
impl Rng {
    #[inline]
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    #[inline]
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn playout(mut b: Board, rng: &mut Rng) -> u8 {
    let mut buf = [0u8; 81];
    while b.result == 0 {
        let n = b.moves(&mut buf);
        b.play(buf[rng.below(n)]);
    }
    b.result
}

struct Node {
    mv: u8,
    parent: u32,
    first_child: u32,
    n_children: u8,
    expanded: bool,
    visits: u32,
    wins: f32, // from the view of the player who made `mv`
}

/// Plain UCT MCTS. Returns the chosen move index (board*9+cell).
pub fn mcts(root: &Board, iters: u32, seed: u64) -> u8 {
    let mut rng = Rng(seed | 1);
    let mut nodes: Vec<Node> = Vec::with_capacity(iters as usize * 2);
    nodes.push(Node { mv: 255, parent: u32::MAX, first_child: 0, n_children: 0, expanded: false, visits: 0, wins: 0.0 });
    let mut buf = [0u8; 81];
    for _ in 0..iters {
        let mut idx = 0usize;
        let mut b = *root;
        // select
        while nodes[idx].expanded && nodes[idx].n_children > 0 && b.result == 0 {
            let pv = (nodes[idx].visits.max(1) as f32).ln();
            let (fc, nc) = (nodes[idx].first_child as usize, nodes[idx].n_children as usize);
            let mut best = fc;
            let mut best_s = f32::MIN;
            for k in fc..fc + nc {
                let ch = &nodes[k];
                let s = if ch.visits == 0 {
                    f32::MAX
                } else {
                    ch.wins / ch.visits as f32 + 1.4 * (pv / ch.visits as f32).sqrt()
                };
                if s > best_s {
                    best_s = s;
                    best = k;
                }
            }
            idx = best;
            b.play(nodes[idx].mv);
        }
        // expand
        if b.result == 0 && !nodes[idx].expanded {
            let n = b.moves(&mut buf);
            let fc = nodes.len() as u32;
            for &m in &buf[..n] {
                nodes.push(Node { mv: m, parent: idx as u32, first_child: 0, n_children: 0, expanded: false, visits: 0, wins: 0.0 });
            }
            nodes[idx].first_child = fc;
            nodes[idx].n_children = n as u8;
            nodes[idx].expanded = true;
        }
        let mover_at_leaf = b.turn ^ 1; // player who made the move into this node
        let res = playout(b, &mut rng);
        // backprop
        let mut who = mover_at_leaf;
        let mut i = idx;
        loop {
            let nd = &mut nodes[i];
            nd.visits += 1;
            nd.wins += match res {
                3 => 0.5,
                r if r == who + 1 => 1.0,
                _ => 0.0,
            };
            if nd.parent == u32::MAX {
                break;
            }
            i = nd.parent as usize;
            who ^= 1;
        }
    }
    let r = &nodes[0];
    let (fc, nc) = (r.first_child as usize, r.n_children as usize);
    (fc..fc + nc).max_by_key(|&k| nodes[k].visits).map(|k| nodes[k].mv).unwrap_or(255)
}

/// Random playouts from the start; returns X-win count (prevents dead-code removal).
pub fn random_games(n: u32, seed: u64) -> u32 {
    let mut rng = Rng(seed | 1);
    let start = Board::new();
    (0..n).filter(|_| playout(start, &mut rng) == 1).count() as u32
}

// ---- WASM exports for the size and speed check ----
#[wasm_bindgen]
pub fn wasm_random_games(n: u32) -> u32 {
    random_games(n, 0x9E3779B97F4A7C15)
}

#[wasm_bindgen]
pub fn wasm_mcts_first_move(iters: u32) -> u8 {
    mcts(&Board::new(), iters, 0x9E3779B97F4A7C15)
}

/// Research variants: smart playouts and a win/loss solver, with a time budget.
pub mod v2 {
    use super::*;
    use std::time::{Duration, Instant};

    #[derive(Clone, Copy, Debug)]
    pub struct Cfg {
        pub smart: bool,  // smarter playouts
        pub solver: bool, // MCTS-Solver: prove wins and losses in the tree
    }

    /// Cells that would complete a line for `mine`, among `free`.
    #[inline]
    fn threats(mine: u16, free: u16) -> u16 {
        let mut t = 0;
        for &l in LINES.iter() {
            let miss = l & !mine;
            if miss.count_ones() == 1 && miss & free != 0 {
                t |= miss;
            }
        }
        t
    }

    /// Smart playout move: win the game if you can; else take a small-board
    /// win 75% of the time; else random.
    fn smart_move(b: &Board, rng: &mut Rng, buf: &[u8; 81], count: usize) -> u8 {
        let p = b.turn as usize;
        let scope: u16 = if b.forced < 9 && b.closed & (1 << b.forced) == 0 { 1 << b.forced } else { !b.closed & FULL };
        let game_threat_boards = threats(b.won[p], !b.closed & FULL);
        let mut small_wins = [0u8; 81];
        let mut ns = 0;
        let mut s = scope;
        while s != 0 {
            let bi = s.trailing_zeros() as usize;
            s &= s - 1;
            let free = !(b.cells[0][bi] | b.cells[1][bi]) & FULL;
            let mut t = threats(b.cells[p][bi], free);
            if t != 0 && game_threat_boards & (1 << bi) != 0 {
                return (bi * 9 + t.trailing_zeros() as usize) as u8;
            }
            while t != 0 {
                small_wins[ns] = (bi * 9 + t.trailing_zeros() as usize) as u8;
                ns += 1;
                t &= t - 1;
            }
        }
        if ns > 0 && rng.below(4) != 0 {
            return small_wins[rng.below(ns)];
        }
        buf[rng.below(count)]
    }

    fn playout(mut b: Board, rng: &mut Rng, smart: bool) -> u8 {
        let mut buf = [0u8; 81];
        while b.result == 0 {
            let count = b.moves(&mut buf);
            let m = if smart { smart_move(&b, rng, &buf, count) } else { buf[rng.below(count)] };
            b.play(m);
        }
        b.result
    }

    struct Node {
        mv: u8,
        parent: u32,
        first_child: u32,
        kids: u8,
        expanded: bool,
        visits: u32,
        wins: f32,
        proven: i8, // +1 win / -1 loss for the player who moved into this node
    }

    pub struct Stats {
        pub iters: u32,
        pub proven_root: i8,
    }

    pub fn search(root: &Board, budget: Duration, cfg: Cfg, seed: u64) -> (u8, Stats) {
        let mut rng = Rng(seed | 1);
        let mut nodes: Vec<Node> = Vec::with_capacity(1 << 20);
        nodes.push(Node { mv: 255, parent: u32::MAX, first_child: 0, kids: 0, expanded: false, visits: 0, wins: 0.0, proven: 0 });
        let mut buf = [0u8; 81];
        let start = Instant::now();
        let mut iters = 0u32;
        while iters & 255 != 0 || start.elapsed() < budget {
            iters += 1;
            if cfg.solver && nodes[0].proven != 0 {
                break;
            }
            let mut idx = 0usize;
            let mut b = *root;
            while nodes[idx].expanded && nodes[idx].kids > 0 && b.result == 0 {
                let pv = (nodes[idx].visits.max(1) as f32).ln();
                let (fc, kc) = (nodes[idx].first_child as usize, nodes[idx].kids as usize);
                let mut best = usize::MAX;
                let mut best_s = f32::MIN;
                for k in fc..fc + kc {
                    let ch = &nodes[k];
                    let sc = if cfg.solver && ch.proven == 1 {
                        f32::MAX
                    } else if cfg.solver && ch.proven == -1 {
                        continue;
                    } else if ch.visits == 0 {
                        f32::MAX / 2.0
                    } else {
                        ch.wins / ch.visits as f32 + 1.4 * (pv / ch.visits as f32).sqrt()
                    };
                    if sc > best_s {
                        best_s = sc;
                        best = k;
                    }
                }
                if best == usize::MAX {
                    break;
                }
                idx = best;
                b.play(nodes[idx].mv);
            }
            if b.result == 0 && !nodes[idx].expanded {
                let count = b.moves(&mut buf);
                let fc = nodes.len() as u32;
                for &m in &buf[..count] {
                    let mut c = b;
                    c.play(m);
                    let proven = if cfg.solver && (c.result == 1 || c.result == 2) { 1 } else { 0 };
                    nodes.push(Node { mv: m, parent: idx as u32, first_child: 0, kids: 0, expanded: false, visits: 0, wins: 0.0, proven });
                }
                nodes[idx].first_child = fc;
                nodes[idx].kids = count as u8;
                nodes[idx].expanded = true;
            }
            let mover = b.turn ^ 1;
            let res = if b.result != 0 { b.result } else { playout(b, &mut rng, cfg.smart) };
            if cfg.solver && (res == 1 || res == 2) && b.result != 0 {
                nodes[idx].proven = if res == mover + 1 { 1 } else { -1 };
            }
            let mut who = mover;
            let mut i = idx;
            loop {
                let nd = &mut nodes[i];
                nd.visits += 1;
                nd.wins += match res {
                    3 => 0.5,
                    r if r == who + 1 => 1.0,
                    _ => 0.0,
                };
                if nd.parent == u32::MAX {
                    break;
                }
                let p = nd.parent as usize;
                if cfg.solver {
                    let (fc, kc) = (nodes[p].first_child as usize, nodes[p].kids as usize);
                    if nodes[fc..fc + kc].iter().any(|c| c.proven == 1) {
                        nodes[p].proven = -1;
                    } else if nodes[fc..fc + kc].iter().all(|c| c.proven == -1) {
                        nodes[p].proven = 1;
                    }
                }
                i = p;
                who ^= 1;
            }
        }
        let r = &nodes[0];
        let (fc, kc) = (r.first_child as usize, r.kids as usize);
        let kids = &nodes[fc..fc + kc];
        let mv = if cfg.solver {
            kids.iter()
                .find(|c| c.proven == 1)
                .map(|c| c.mv)
                .or_else(|| kids.iter().filter(|c| c.proven != -1).max_by_key(|c| c.visits).map(|c| c.mv))
                .unwrap_or_else(|| kids.iter().max_by_key(|c| c.visits).unwrap().mv)
        } else {
            kids.iter().max_by_key(|c| c.visits).unwrap().mv
        };
        (mv, Stats { iters, proven_root: r.proven })
    }
}
