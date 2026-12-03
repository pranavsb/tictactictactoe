//! Computer players.
//!
//! | Level  | Method                                                        |
//! |--------|---------------------------------------------------------------|
//! | Easy   | Small-board wins, blocks half the time, else random           |
//! | Medium | One-step move scoring, 15% random                             |
//! | Hard   | UCT Monte Carlo Tree Search                                   |
//! | Legend | MCTS-Solver (proves wins and losses) with tree reuse          |
//!
//! Search runs for a number of iterations, not a time limit, so results are
//! the same on every machine for a given seed. Callers that want a time
//! limit call [`Searcher::run`] in small chunks and check the clock.

use crate::{has_line, Board, Outcome, FULL, LINES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Medium,
    Hard,
    Legend,
}

/// Small, fast xorshift generator. Not for anything secret.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Zero would stay zero forever.
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
    /// True with probability `percent`/100.
    #[inline]
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next_u64() % 100 < percent
    }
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

#[inline]
fn free_cells(b: &Board, board: usize) -> u16 {
    !(b.cells[0][board] | b.cells[1][board]) & FULL
}

/// Does `mv` win its small board for the side to move?
#[inline]
fn wins_small(b: &Board, mv: u8) -> bool {
    let (bd, c) = ((mv / 9) as usize, mv % 9);
    has_line(b.cells[b.turn.idx()][bd] | 1 << c)
}

/// Does `mv` win the game for the side to move?
fn wins_game(b: &Board, mv: u8) -> bool {
    let mut c = *b;
    c.apply(mv);
    c.outcome == Outcome::Win(b.turn)
}

/// Does the side NOT to move have a small-board win waiting at `mv`?
#[inline]
fn blocks_small(b: &Board, mv: u8) -> bool {
    let (bd, c) = ((mv / 9) as usize, mv % 9);
    has_line(b.cells[b.turn.other().idx()][bd] | 1 << c)
}

/// Easy: take a small-board win; else block one half the time; else random.
pub fn easy_move(b: &Board, rng: &mut Rng) -> Option<u8> {
    let mut buf = [0u8; 81];
    let n = b.legal_moves(&mut buf);
    if n == 0 {
        return None;
    }
    let moves = &buf[..n];
    let wins: Vec<u8> = moves.iter().copied().filter(|&m| wins_small(b, m)).collect();
    if !wins.is_empty() {
        return Some(wins[rng.below(wins.len())]);
    }
    if rng.chance(50) {
        let blocks: Vec<u8> = moves.iter().copied().filter(|&m| blocks_small(b, m)).collect();
        if !blocks.is_empty() {
            return Some(blocks[rng.below(blocks.len())]);
        }
    }
    Some(moves[rng.below(n)])
}

/// Medium's score for one move. Weights are starting points for playtests.
fn medium_score(b: &Board, mv: u8) -> i32 {
    if wins_game(b, mv) {
        return 1000;
    }
    let c = mv % 9;
    let mut s = 0;
    if wins_small(b, mv) {
        s += 50;
    }
    if blocks_small(b, mv) {
        s += 40;
    }
    s += match c {
        4 => 6,
        0 | 2 | 6 | 8 => 3,
        _ => 0,
    };
    let mut after = *b;
    after.apply(mv);
    match after.forced_board() {
        None => s -= 30, // opponent gets a free choice
        Some(t) => {
            let opp = after.turn.idx();
            if threats(after.cells[opp][t as usize], free_cells(&after, t as usize)) != 0 {
                s -= 45; // opponent can win that board at once
            }
        }
    }
    s
}

/// Medium: best one-step score, random 15% of the time. Ties broken at random.
pub fn medium_move(b: &Board, rng: &mut Rng) -> Option<u8> {
    let mut buf = [0u8; 81];
    let n = b.legal_moves(&mut buf);
    if n == 0 {
        return None;
    }
    let moves = &buf[..n];
    // A game win is never thrown away by the random 15%.
    if let Some(&m) = moves.iter().find(|&&m| wins_game(b, m)) {
        return Some(m);
    }
    if rng.chance(15) {
        return Some(moves[rng.below(n)]);
    }
    let scores: Vec<i32> = moves.iter().map(|&m| medium_score(b, m)).collect();
    let best = *scores.iter().max().unwrap();
    let top: Vec<u8> = moves.iter().zip(&scores).filter(|&(_, &s)| s == best).map(|(&m, _)| m).collect();
    Some(top[rng.below(top.len())])
}

// ---------------------------------------------------------------- search

/// Nodes kept in one tree. Each node is 20 bytes, so this is about 30 MB:
/// safe in a phone browser tab. After the cap, search keeps running but
/// stops growing the tree.
pub const MAX_NODES: usize = 1_500_000;

/// UCB1 exploration constant. sqrt(2) is the textbook value for rewards in [0, 1].
const EXPLORE: f32 = 1.4;

#[derive(Clone)]
struct Node {
    parent: u32,
    first_child: u32,
    visits: u32,
    /// Sum of rewards for the player who moved into this node.
    wins: f32,
    mv: u8,
    kids: u8,
    expanded: bool,
    /// +1 proven win, -1 proven loss, for the player who moved into this node.
    proven: i8,
}

const NO_PARENT: u32 = u32::MAX;

impl Node {
    fn root() -> Node {
        Node { parent: NO_PARENT, first_child: 0, visits: 0, wins: 0.0, mv: 255, kids: 0, expanded: false, proven: 0 }
    }
}

/// A reusable MCTS tree. `solver = true` gives Legend, `false` gives Hard.
pub struct Searcher {
    root: Board,
    nodes: Vec<Node>,
    rng: Rng,
    solver: bool,
    iterations: u64,
}

fn playout(mut b: Board, rng: &mut Rng) -> Outcome {
    let mut buf = [0u8; 81];
    while b.outcome == Outcome::Ongoing {
        let n = b.legal_moves(&mut buf);
        b.apply(buf[rng.below(n)]);
    }
    b.outcome
}

impl Searcher {
    pub fn new(board: Board, solver: bool, seed: u64) -> Searcher {
        Searcher { root: board, nodes: vec![Node::root()], rng: Rng::new(seed), solver, iterations: 0 }
    }

    pub fn board(&self) -> &Board {
        &self.root
    }

    /// Total iterations in the current tree, including reused ones.
    pub fn iterations(&self) -> u64 {
        self.iterations
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// The side to move has a proven result: no more search will change it.
    pub fn is_proven(&self) -> bool {
        self.solver && self.nodes[0].proven != 0
    }

    /// Runs up to `iters` iterations. Returns early if the root is proven.
    pub fn run(&mut self, iters: u32) {
        if self.root.outcome != Outcome::Ongoing {
            return;
        }
        for _ in 0..iters {
            if self.is_proven() {
                return;
            }
            self.iterate();
        }
    }

    fn iterate(&mut self) {
        self.iterations += 1;
        let mut idx = 0usize;
        let mut b = self.root;
        // Select.
        while self.nodes[idx].expanded && b.outcome == Outcome::Ongoing {
            let Some(next) = self.select_child(idx) else { break };
            idx = next;
            b.apply(self.nodes[idx].mv);
        }
        // Expand.
        if b.outcome == Outcome::Ongoing && !self.nodes[idx].expanded && self.nodes.len() + 81 <= MAX_NODES {
            let mut buf = [0u8; 81];
            let n = b.legal_moves(&mut buf);
            let first = self.nodes.len() as u32;
            for &m in &buf[..n] {
                let proven = if self.solver && wins_game(&b, m) { 1 } else { 0 };
                self.nodes.push(Node { parent: idx as u32, mv: m, proven, ..Node::root() });
            }
            let node = &mut self.nodes[idx];
            node.first_child = first;
            node.kids = n as u8;
            node.expanded = true;
        }
        // Simulate.
        let mover = b.turn.other();
        let result = if b.outcome != Outcome::Ongoing { b.outcome } else { playout(b, &mut self.rng) };
        if self.solver && b.outcome != Outcome::Ongoing && b.outcome != Outcome::Draw {
            self.nodes[idx].proven = if b.outcome == Outcome::Win(mover) { 1 } else { -1 };
        }
        // Back up.
        let mut who = mover;
        let mut i = idx;
        loop {
            let node = &mut self.nodes[i];
            node.visits += 1;
            node.wins += match result {
                Outcome::Draw => 0.5,
                Outcome::Win(p) if p == who => 1.0,
                _ => 0.0,
            };
            let parent = node.parent;
            if parent == NO_PARENT {
                break;
            }
            if self.solver {
                self.update_proof(parent as usize);
            }
            i = parent as usize;
            who = who.other();
        }
    }

    fn children(&self, idx: usize) -> std::ops::Range<usize> {
        let n = &self.nodes[idx];
        n.first_child as usize..n.first_child as usize + n.kids as usize
    }

    fn update_proof(&mut self, idx: usize) {
        if self.nodes[idx].proven != 0 || !self.nodes[idx].expanded {
            return;
        }
        let kids = self.children(idx);
        if self.nodes[kids.clone()].iter().any(|c| c.proven == 1) {
            // The side to move here has a winning reply, so whoever moved here loses.
            self.nodes[idx].proven = -1;
        } else if self.nodes[kids].iter().all(|c| c.proven == -1) {
            self.nodes[idx].proven = 1;
        }
    }

    fn select_child(&mut self, idx: usize) -> Option<usize> {
        let log_n = (self.nodes[idx].visits.max(1) as f32).ln();
        let mut best = None;
        let mut best_score = f32::MIN;
        for k in self.children(idx) {
            let c = &self.nodes[k];
            let score = if self.solver && c.proven == 1 {
                return Some(k);
            } else if self.solver && c.proven == -1 {
                continue;
            } else if c.visits == 0 {
                // Try every child once, in a random order.
                f32::MAX / 2.0 + (self.rng.next_u64() % 1024) as f32
            } else {
                c.wins / c.visits as f32 + EXPLORE * (log_n / c.visits as f32).sqrt()
            };
            if score > best_score {
                best_score = score;
                best = Some(k);
            }
        }
        best
    }

    /// The move to play now. `None` if the game is over.
    pub fn best_move(&self) -> Option<u8> {
        if self.root.outcome != Outcome::Ongoing {
            return None;
        }
        if !self.nodes[0].expanded {
            let mut buf = [0u8; 81];
            return (self.root.legal_moves(&mut buf) > 0).then(|| buf[0]);
        }
        let kids = &self.nodes[self.children(0)];
        if self.solver {
            if let Some(c) = kids.iter().find(|c| c.proven == 1) {
                return Some(c.mv);
            }
            if let Some(c) = kids.iter().filter(|c| c.proven != -1).max_by_key(|c| c.visits) {
                return Some(c.mv);
            }
        }
        kids.iter().max_by_key(|c| c.visits).map(|c| c.mv)
    }

    /// Moves the root to the position after `mv`, keeping that subtree.
    /// Panics if `mv` is illegal.
    pub fn advance(&mut self, mv: u8) {
        self.root.play(mv).expect("advance: illegal move");
        let child = if self.nodes[0].expanded {
            self.children(0).find(|&k| self.nodes[k].mv == mv)
        } else {
            None
        };
        let Some(child) = child else {
            self.nodes = vec![Node::root()];
            self.iterations = 0;
            return;
        };
        let mut fresh = Vec::with_capacity(self.nodes.len());
        let mut top = self.nodes[child].clone();
        top.parent = NO_PARENT;
        top.mv = 255;
        fresh.push(top);
        // Copy breadth first so each child block stays contiguous.
        let mut queue = vec![(child, 0usize)];
        let mut i = 0;
        while i < queue.len() {
            let (old, new) = queue[i];
            i += 1;
            if !self.nodes[old].expanded {
                continue;
            }
            let first = fresh.len();
            for (j, k) in self.children(old).enumerate() {
                let mut n = self.nodes[k].clone();
                n.parent = new as u32;
                fresh.push(n);
                queue.push((k, first + j));
            }
            fresh[new].first_child = first as u32;
        }
        self.iterations = fresh[0].visits as u64;
        self.nodes = fresh;
    }
}

/// One move for any level. Hard and Legend run `iters` iterations.
pub fn choose_move(b: &Board, level: Level, iters: u32, seed: u64) -> Option<u8> {
    let mut rng = Rng::new(seed);
    match level {
        Level::Easy => easy_move(b, &mut rng),
        Level::Medium => medium_move(b, &mut rng),
        Level::Hard | Level::Legend => {
            let mut s = Searcher::new(*b, level == Level::Legend, seed);
            s.run(iters);
            s.best_move()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Player;

    fn legal(b: &Board) -> Vec<u8> {
        let mut buf = [0u8; 81];
        let n = b.legal_moves(&mut buf);
        buf[..n].to_vec()
    }

    /// Random positions from random games, `skip` plies apart, with a fixed seed.
    fn positions(seed: u64, count: usize, keep: impl Fn(&Board) -> bool) -> Vec<Board> {
        let mut rng = Rng::new(seed);
        let mut out = Vec::new();
        while out.len() < count {
            let mut b = Board::new();
            while b.outcome() == Outcome::Ongoing && out.len() < count {
                if keep(&b) {
                    out.push(b);
                }
                let m = legal(&b);
                b.apply(m[rng.below(m.len())]);
            }
        }
        out
    }

    fn has_game_win(b: &Board) -> bool {
        legal(b).iter().any(|&m| wins_game(b, m))
    }

    /// Moves after which the opponent can win the game at once.
    fn losing_moves(b: &Board) -> Vec<u8> {
        legal(b)
            .into_iter()
            .filter(|&m| {
                let mut a = *b;
                a.apply(m);
                a.outcome() == Outcome::Ongoing && has_game_win(&a)
            })
            .collect()
    }

    #[test]
    fn legal_moves_matches_is_legal() {
        for b in positions(1, 300, |_| true) {
            let fast = legal(&b);
            let slow: Vec<u8> = (0..81).filter(|&m| b.is_legal(m).is_ok()).collect();
            assert_eq!(fast, slow);
        }
    }

    #[test]
    fn every_level_returns_a_legal_move() {
        for (i, b) in positions(2, 120, |_| true).iter().enumerate() {
            for level in [Level::Easy, Level::Medium, Level::Hard, Level::Legend] {
                let mv = choose_move(b, level, 200, i as u64).expect("a move");
                assert!(b.is_legal(mv).is_ok(), "{level:?} played illegal {mv}");
            }
        }
    }

    #[test]
    fn easy_always_takes_a_small_board_win() {
        let ps = positions(3, 100, |b| legal(b).iter().any(|&m| wins_small(b, m)));
        for (i, b) in ps.iter().enumerate() {
            let mv = choose_move(b, Level::Easy, 0, i as u64).unwrap();
            assert!(wins_small(b, mv));
        }
    }

    #[test]
    fn medium_always_takes_a_game_win() {
        for (i, b) in positions(4, 100, has_game_win).iter().enumerate() {
            let mv = choose_move(b, Level::Medium, 0, i as u64).unwrap();
            assert!(wins_game(b, mv));
        }
    }

    #[test]
    fn hard_takes_a_game_win() {
        for (i, b) in positions(5, 50, has_game_win).iter().enumerate() {
            let mv = choose_move(b, Level::Hard, 3000, i as u64).unwrap();
            assert!(wins_game(b, mv), "position {i}");
        }
    }

    #[test]
    fn legend_never_misses_a_win_in_one() {
        for (i, b) in positions(6, 200, has_game_win).iter().enumerate() {
            let mv = choose_move(b, Level::Legend, 100, i as u64).unwrap();
            assert!(wins_game(b, mv), "position {i}");
        }
    }

    #[test]
    fn legend_avoids_handing_over_a_win_when_it_can() {
        let ps = positions(7, 60, |b| {
            let lose = losing_moves(b).len();
            !has_game_win(b) && lose > 0 && lose < legal(b).len()
        });
        for (i, b) in ps.iter().enumerate() {
            let mv = choose_move(b, Level::Legend, 3000, i as u64).unwrap();
            assert!(!losing_moves(b).contains(&mv), "position {i}: {mv} lets the opponent win");
        }
    }

    #[test]
    fn same_seed_same_move() {
        for b in positions(8, 20, |_| true) {
            for level in [Level::Easy, Level::Medium, Level::Hard, Level::Legend] {
                assert_eq!(choose_move(&b, level, 500, 42), choose_move(&b, level, 500, 42));
            }
        }
    }

    #[test]
    fn advance_keeps_the_subtree() {
        let mut s = Searcher::new(Board::new(), true, 9);
        s.run(5000);
        let mv = s.best_move().unwrap();
        s.advance(mv);
        assert!(s.iterations() > 0, "kept no work");
        assert_eq!(s.board().forced_board(), Some(mv % 9));
        // The kept tree still answers with a legal move.
        let reply = s.best_move().unwrap();
        assert!(s.board().is_legal(reply).is_ok());
        // An unexplored move resets cleanly.
        let mut t = Searcher::new(Board::new(), true, 9);
        t.advance(40);
        assert_eq!(t.iterations(), 0);
        t.run(10);
        assert!(t.best_move().is_some());
    }

    #[test]
    fn search_stops_growing_at_the_node_cap() {
        let mut s = Searcher::new(Board::new(), false, 10);
        s.run(1000);
        assert!(s.node_count() <= MAX_NODES);
    }

    /// Slow: run with `cargo test -p engine --release -- --ignored`.
    #[test]
    #[ignore]
    fn legend_beats_easy() {
        let mut legend_wins = 0;
        for g in 0..20u64 {
            let legend_side = if g % 2 == 0 { Player::X } else { Player::O };
            let mut b = Board::new();
            while b.outcome() == Outcome::Ongoing {
                let level = if b.turn() == legend_side { Level::Legend } else { Level::Easy };
                b.play(choose_move(&b, level, 20_000, g * 1000 + b.cells.iter().flatten().count() as u64).unwrap()).unwrap();
            }
            if b.outcome() == Outcome::Win(legend_side) {
                legend_wins += 1;
            }
        }
        assert!(legend_wins >= 19, "Legend won only {legend_wins} of 20");
    }
}
