//! Neural-net Legend: a small MLP (199-256-32-32, value + policy heads)
//! guiding a PUCT search that keeps the MCTS-Solver proof logic and tree reuse.
//!
//! Ported from `ultimate-tictactoe/research/nn` (net.rs, search.rs), where it
//! scored 83.4% over 400 games against MCTS-Solver at 1 s per move. Weights are
//! trained in-house only; see `ultimate-tictactoe/research/nn-experiment-results.md`.
//!
//! Inputs (199, all 0/1, from the side to move's point of view):
//!   0..81    my mark at move index board*9+cell
//!   81..162  opponent mark at move index
//!   162..172 forced board 0..8, or 171 = any open board
//!   172..199 per small board b: 172+3b mine won, +1 theirs won, +2 drawn

use crate::ai::Rng;
use crate::{Board, Outcome};

const NIN: usize = 199;
const H1: usize = 256;
const H2: usize = 32;
const H3: usize = 32;
const NPOL: usize = 81;
const MAX_ACTIVE: usize = 100;

/// Search settings frozen before the 400-game test (c_puct 1.0, fpu 0.2, temp 1.0).
const C_PUCT: f32 = 1.0;
const FPU_RED: f32 = 0.2;

/// Same cap as the MCTS searcher: 1.5M nodes, about 40 MB here.
pub const MAX_NODES: usize = crate::ai::MAX_NODES;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    BadHeader,
    BadFormat,
    WrongSize,
}

/// Network parameters in f32. `w1` is one row of H1 per input feature.
pub struct Net {
    w1: Vec<f32>,
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
    w3: Vec<f32>,
    b3: Vec<f32>,
    wv: Vec<f32>,
    bv: Vec<f32>,
    wp: Vec<f32>,
    bp: Vec<f32>,
}

const SIZES: [usize; 10] = [NIN * H1, H1, H2 * H1, H2, H3 * H2, H3, H3, 1, NPOL * H3, NPOL];
const ROW_LEN: [usize; 10] = [H1, H1, H1, H2, H2, H3, H3, 1, H3, NPOL];

impl Net {
    /// Reads a UTNN v1 file: b"UTNN", version 1, format (0 f32, 1 f16, 2 int8),
    /// then 10 tensors. int8 rows carry an f32 scale first.
    pub fn from_bytes(data: &[u8]) -> Result<Net, LoadError> {
        if data.len() < 6 || &data[..4] != b"UTNN" || data[4] != 1 {
            return Err(LoadError::BadHeader);
        }
        let format = data[5];
        if format > 2 {
            return Err(LoadError::BadFormat);
        }
        let mut p = 6;
        let mut take = |n: usize| -> Result<&[u8], LoadError> {
            let s = data.get(p..p + n).ok_or(LoadError::WrongSize)?;
            p += n;
            Ok(s)
        };
        let mut t: Vec<Vec<f32>> = Vec::with_capacity(10);
        for (i, &size) in SIZES.iter().enumerate() {
            let mut v = Vec::with_capacity(size);
            match format {
                0 => v.extend(take(size * 4)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))),
                1 => v.extend(take(size * 2)?.chunks_exact(2).map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]])))),
                _ => {
                    for _ in 0..size / ROW_LEN[i] {
                        let s = take(4)?;
                        let scale = f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                        v.extend(take(ROW_LEN[i])?.iter().map(|&q| q as i8 as f32 * scale));
                    }
                }
            }
            t.push(v);
        }
        if p != data.len() {
            return Err(LoadError::WrongSize);
        }
        let mut it = t.into_iter();
        let mut next = || it.next().unwrap();
        Ok(Net {
            w1: next(), b1: next(), w2: next(), b2: next(), w3: next(),
            b3: next(), wv: next(), bv: next(), wp: next(), bp: next(),
        })
    }

    /// Value for the side to move (tanh, -1..1) and one logit per move in `moves`.
    pub fn eval(&self, b: &Board, moves: &[u8], logits: &mut [f32]) -> f32 {
        let mut f = [0u16; MAX_ACTIVE];
        let n = features(b, &mut f);
        let mut a1 = [0f32; H1];
        a1.copy_from_slice(&self.b1);
        for &i in &f[..n] {
            let row = &self.w1[i as usize * H1..(i as usize + 1) * H1];
            for (a, w) in a1.iter_mut().zip(row) {
                *a += *w;
            }
        }
        for a in a1.iter_mut() {
            *a = a.max(0.0);
        }
        let mut a2 = [0f32; H2];
        for (o, a) in a2.iter_mut().enumerate() {
            *a = (dot(&self.w2[o * H1..(o + 1) * H1], &a1) + self.b2[o]).max(0.0);
        }
        let mut a3 = [0f32; H3];
        for (o, a) in a3.iter_mut().enumerate() {
            *a = (dot(&self.w3[o * H2..(o + 1) * H2], &a2) + self.b3[o]).max(0.0);
        }
        for (k, &m) in moves.iter().enumerate() {
            let m = m as usize;
            logits[k] = dot(&self.wp[m * H3..(m + 1) * H3], &a3) + self.bp[m];
        }
        (dot(&self.wv, &a3) + self.bv[0]).tanh()
    }
}

fn features(b: &Board, out: &mut [u16; MAX_ACTIVE]) -> usize {
    let me = b.turn.idx();
    let op = me ^ 1;
    let mut n = 0;
    for (side, base) in [(me, 0u16), (op, 81u16)] {
        for sb in 0..9 {
            let mut m = b.cells[side][sb];
            while m != 0 {
                out[n] = base + sb as u16 * 9 + m.trailing_zeros() as u16;
                n += 1;
                m &= m - 1;
            }
        }
    }
    out[n] = 162 + b.forced_board().map_or(9, u16::from);
    n += 1;
    for sb in 0..9u16 {
        let bit = 1 << sb;
        let k = if b.won[me] & bit != 0 {
            0
        } else if b.won[op] & bit != 0 {
            1
        } else if b.closed & bit != 0 {
            2
        } else {
            continue;
        };
        out[n] = 172 + 3 * sb + k;
        n += 1;
    }
    n
}

/// Same 8-accumulator order as the research crate, so results match it exactly.
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let ca = a.chunks_exact(8);
    let cb = b.chunks_exact(8);
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for k in 0..8 {
            acc[k] += x[k] * y[k];
        }
    }
    let mut s = (acc[0] + acc[4]) + (acc[1] + acc[5]) + (acc[2] + acc[6]) + (acc[3] + acc[7]);
    for (x, y) in ra.iter().zip(rb) {
        s += x * y;
    }
    s
}

fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let man = (h & 0x3ff) as u32;
    let bits = if exp == 0 {
        if man == 0 {
            sign
        } else {
            let mut e: u32 = 127 - 15 + 1;
            let mut m = man;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x3ff) << 13)
        }
    } else if exp == 31 {
        sign | 0x7f80_0000 | (man << 13)
    } else {
        sign | ((exp + 127 - 15) << 23) | (man << 13)
    };
    f32::from_bits(bits)
}

// ---------------------------------------------------------------- search

#[derive(Clone, Copy)]
struct Node {
    parent: u32,
    first: u32,
    visits: u32,
    /// Sum of values in [-1, 1] for the player who moved into this node.
    w: f32,
    prior: f32,
    mv: u8,
    kids: u8,
    expanded: bool,
    /// +1 proven win, -1 proven loss, for the player who moved into this node.
    proven: i8,
}

const NONE: u32 = u32::MAX;

impl Node {
    fn root() -> Node {
        Node { parent: NONE, first: 0, visits: 0, w: 0.0, prior: 0.0, mv: 255, kids: 0, expanded: false, proven: 0 }
    }
}

fn wins_game(b: &Board, mv: u8) -> bool {
    let mut c = *b;
    c.apply(mv);
    c.outcome == Outcome::Win(b.turn)
}

/// Net-guided PUCT search with proven wins/losses and tree reuse.
pub struct NetSearcher<'n> {
    net: &'n Net,
    root: Board,
    nodes: Vec<Node>,
    iterations: u64,
    _rng: Rng,
}

impl<'n> NetSearcher<'n> {
    pub fn new(net: &'n Net, board: Board, seed: u64) -> Self {
        NetSearcher { net, root: board, nodes: vec![Node::root()], iterations: 0, _rng: Rng::new(seed) }
    }

    pub fn board(&self) -> &Board {
        &self.root
    }

    pub fn iterations(&self) -> u64 {
        self.iterations
    }

    pub fn is_proven(&self) -> bool {
        self.nodes[0].proven != 0 && self.nodes[0].expanded
    }

    fn kids(&self, i: usize) -> std::ops::Range<usize> {
        let n = &self.nodes[i];
        n.first as usize..n.first as usize + n.kids as usize
    }

    fn expand(&mut self, idx: usize, b: &Board, buf: &mut [u8; 81]) -> usize {
        let count = b.legal_moves(buf);
        let first = self.nodes.len() as u32;
        for &m in &buf[..count] {
            let proven = if wins_game(b, m) { 1 } else { 0 };
            self.nodes.push(Node { parent: idx as u32, mv: m, proven, ..Node::root() });
        }
        let n = &mut self.nodes[idx];
        n.first = first;
        n.kids = count as u8;
        n.expanded = true;
        count
    }

    pub fn run(&mut self, iters: u32) {
        if self.root.outcome != Outcome::Ongoing {
            return;
        }
        let mut buf = [0u8; 81];
        let mut logits = [0f32; 81];
        for _ in 0..iters {
            if self.is_proven() {
                return;
            }
            self.iterations += 1;
            // Select.
            let mut idx = 0usize;
            let mut b = self.root;
            while self.nodes[idx].expanded && b.outcome == Outcome::Ongoing && self.nodes[idx].proven == 0 {
                let nd = &self.nodes[idx];
                let sq = (nd.visits as f32).sqrt();
                let fpu = if nd.visits > 0 { -nd.w / nd.visits as f32 } else { 0.0 } - FPU_RED;
                let mut best = usize::MAX;
                let mut best_s = f32::MIN;
                for k in self.kids(idx) {
                    let ch = &self.nodes[k];
                    if ch.proven == 1 {
                        best = k;
                        break;
                    }
                    if ch.proven == -1 {
                        continue;
                    }
                    let q = if ch.visits > 0 { ch.w / ch.visits as f32 } else { fpu };
                    let s = q + C_PUCT * ch.prior * sq / (1.0 + ch.visits as f32);
                    if s > best_s {
                        best_s = s;
                        best = k;
                    }
                }
                if best == usize::MAX {
                    break;
                }
                idx = best;
                b.apply(self.nodes[idx].mv);
            }
            // Evaluate, from the view of the player who moved into `idx`.
            let was_proven = self.nodes[idx].proven;
            let val = match b.outcome {
                Outcome::Draw => 0.0,
                Outcome::Win(_) => {
                    self.nodes[idx].proven = 1;
                    1.0
                }
                Outcome::Ongoing if self.nodes[idx].proven != 0 => self.nodes[idx].proven as f32,
                Outcome::Ongoing if self.nodes.len() + 81 > MAX_NODES => {
                    // Tree is full: value only, no new nodes.
                    let count = b.legal_moves(&mut buf);
                    -self.net.eval(&b, &buf[..count], &mut logits)
                }
                Outcome::Ongoing => {
                    let n = self.expand(idx, &b, &mut buf);
                    let ks = self.kids(idx);
                    if self.nodes[ks.clone()].iter().any(|c| c.proven == 1) {
                        self.nodes[idx].proven = -1;
                        -1.0
                    } else {
                        let v = self.net.eval(&b, &buf[..n], &mut logits);
                        let mx = logits[..n].iter().fold(f32::MIN, |m, &x| m.max(x));
                        let mut sum = 0.0;
                        for l in logits[..n].iter_mut() {
                            *l = (*l - mx).exp();
                            sum += *l;
                        }
                        for (k, ci) in ks.enumerate() {
                            self.nodes[ci].prior = logits[k] / sum;
                        }
                        -v
                    }
                }
            };
            // Back up, propagating proofs while they keep changing.
            let mut changed = was_proven == 0 && self.nodes[idx].proven != 0;
            let mut v = val;
            let mut i = idx;
            loop {
                let nd = &mut self.nodes[i];
                nd.visits += 1;
                nd.w += v;
                if nd.parent == NONE {
                    break;
                }
                let p = nd.parent as usize;
                if changed && self.nodes[p].proven == 0 {
                    if self.nodes[i].proven == 1 {
                        self.nodes[p].proven = -1;
                    } else if self.nodes[self.kids(p)].iter().all(|c| c.proven == -1) {
                        self.nodes[p].proven = 1;
                    } else {
                        changed = false;
                    }
                } else {
                    changed = false;
                }
                v = -v;
                i = p;
            }
        }
    }

    /// The move to play now. `None` if the game is over.
    pub fn best_move(&self) -> Option<u8> {
        if self.root.outcome != Outcome::Ongoing {
            return None;
        }
        if !self.nodes[0].expanded {
            let mut buf = [0u8; 81];
            let n = self.root.legal_moves(&mut buf);
            if n == 0 {
                return None;
            }
            // No search yet: take the policy's favourite.
            let mut logits = [0f32; 81];
            self.net.eval(&self.root, &buf[..n], &mut logits);
            let k = (0..n).max_by(|&a, &b| logits[a].total_cmp(&logits[b])).unwrap();
            return Some(buf[k]);
        }
        let ks = &self.nodes[self.kids(0)];
        ks.iter()
            .find(|c| c.proven == 1)
            .or_else(|| ks.iter().filter(|c| c.proven != -1).max_by_key(|c| c.visits))
            .or_else(|| ks.iter().max_by_key(|c| c.visits))
            .map(|c| c.mv)
    }

    /// Moves the root to the position after `mv`, keeping that subtree.
    /// Panics if `mv` is illegal.
    pub fn advance(&mut self, mv: u8) {
        self.root.play(mv).expect("advance: illegal move");
        let child = if self.nodes[0].expanded { self.kids(0).find(|&k| self.nodes[k].mv == mv) } else { None };
        let Some(child) = child else {
            self.nodes = vec![Node::root()];
            self.iterations = 0;
            return;
        };
        let mut fresh = Vec::with_capacity(self.nodes.len());
        let mut top = self.nodes[child];
        top.parent = NONE;
        fresh.push(top);
        let mut queue = vec![(child, 0usize)];
        let mut i = 0;
        while i < queue.len() {
            let (old, new) = queue[i];
            i += 1;
            if !self.nodes[old].expanded {
                continue;
            }
            let first = fresh.len();
            for (j, k) in self.kids(old).enumerate() {
                let mut n = self.nodes[k];
                n.parent = new as u32;
                fresh.push(n);
                queue.push((k, first + j));
            }
            fresh[new].first = first as u32;
        }
        self.iterations = fresh[0].visits as u64;
        self.nodes = fresh;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{choose_move, Level};

    /// The shipped weights, the same file the web app loads.
    const WEIGHTS: &[u8] = include_bytes!("../../../web/public/nets/legend-r1.i8");

    fn net() -> Net {
        Net::from_bytes(WEIGHTS).expect("weights load")
    }

    fn legal(b: &Board) -> Vec<u8> {
        let mut buf = [0u8; 81];
        let n = b.legal_moves(&mut buf);
        buf[..n].to_vec()
    }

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

    #[test]
    fn rejects_bad_files() {
        assert_eq!(Net::from_bytes(b"nope").err(), Some(LoadError::BadHeader));
        assert_eq!(Net::from_bytes(&WEIGHTS[..WEIGHTS.len() - 1]).err(), Some(LoadError::WrongSize));
        let mut bad = WEIGHTS.to_vec();
        bad[5] = 9;
        assert_eq!(Net::from_bytes(&bad).err(), Some(LoadError::BadFormat));
    }

    /// Values computed by the research crate on the same weights and positions
    /// (`cargo run --release --bin dump_eval` in research/nn).
    #[test]
    fn matches_research_forward_pass() {
        let net = net();
        let fixture = include_str!("../tests/fixtures/net_eval.txt");
        let mut checked = 0;
        for line in fixture.lines().filter(|l| !l.trim().is_empty()) {
            let (moves, rest) = line.split_once(" | ").unwrap();
            let (value, logit0) = rest.split_once(' ').unwrap();
            let moves: Vec<u8> = moves.split(',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
            let b = Board::from_moves(&moves).unwrap();
            let lm = legal(&b);
            let mut logits = [0f32; 81];
            let v = net.eval(&b, &lm, &mut logits);
            assert!((v - value.parse::<f32>().unwrap()).abs() < 1e-5, "value after {moves:?}");
            assert!((logits[0] - logit0.parse::<f32>().unwrap()).abs() < 1e-4, "logit after {moves:?}");
            checked += 1;
        }
        assert!(checked >= 50);
    }

    #[test]
    fn returns_legal_moves() {
        let net = net();
        for (i, b) in positions(21, 60, |_| true).iter().enumerate() {
            let mut s = NetSearcher::new(&net, *b, i as u64);
            s.run(200);
            let mv = s.best_move().unwrap();
            assert!(b.is_legal(mv).is_ok());
        }
    }

    #[test]
    fn never_misses_a_win_in_one() {
        let net = net();
        for b in positions(22, 200, has_game_win) {
            let mut s = NetSearcher::new(&net, b, 1);
            s.run(50);
            assert!(wins_game(&b, s.best_move().unwrap()));
        }
    }

    #[test]
    fn advance_keeps_work_and_stays_legal() {
        let net = net();
        let mut s = NetSearcher::new(&net, Board::new(), 3);
        s.run(3000);
        let mv = s.best_move().unwrap();
        s.advance(mv);
        assert!(s.iterations() > 0);
        let reply = s.best_move().unwrap();
        assert!(s.board().is_legal(reply).is_ok());
    }

    /// Slow: `cargo test -p engine --release -- --ignored`.
    /// Checks the port keeps the research result: net search beats MCTS-Solver
    /// at equal iterations. 40 games, colors swapped, 2 fixed random opening plies.
    #[test]
    #[ignore]
    fn net_beats_solver_at_equal_iterations() {
        let net = net();
        let mut score = 0.0;
        let games = 40u64;
        for g in 0..games {
            let net_is_x = g % 2 == 0;
            let mut rng = Rng::new(1000 + g / 2);
            let mut b = Board::new();
            for _ in 0..2 {
                let m = legal(&b);
                b.apply(m[rng.below(m.len())]);
            }
            while b.outcome() == Outcome::Ongoing {
                let net_turn = (b.turn() == crate::Player::X) == net_is_x;
                let mv = if net_turn {
                    let mut s = NetSearcher::new(&net, b, g);
                    s.run(20_000);
                    s.best_move().unwrap()
                } else {
                    choose_move(&b, Level::Legend, 20_000, g).unwrap()
                };
                b.play(mv).unwrap();
            }
            score += match b.outcome() {
                Outcome::Draw => 0.5,
                Outcome::Win(p) if (p == crate::Player::X) == net_is_x => 1.0,
                _ => 0.0,
            };
        }
        let pct = 100.0 * score / games as f64;
        println!("net search scored {pct:.1}% over {games} games");
        assert!(pct >= 60.0, "net scored only {pct:.1}%");
    }
}
