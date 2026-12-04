//! Two searches over one tree type, both with tree reuse between moves:
//! - `Tree::search_solver`: MCTS-Solver with random playouts, a line-by-line
//!   copy of `v2::search` with `Cfg{smart:false, solver:true}` from
//!   research/prototype/engine/src/lib.rs, plus tree reuse (the planned Legend).
//! - `Tree::search_net`: PUCT guided by the MLP (policy prior + value head
//!   instead of playouts), with the same proven-win/loss logic and tree reuse.

use crate::game::{Board, Rng};
use crate::net::Net;
use std::time::Duration;

/// Milliseconds from a fixed start. On wasm32 the host supplies `now_ms`.
#[cfg(target_arch = "wasm32")]
pub fn now_ms() -> f64 {
    #[link(wasm_import_module = "env")]
    extern "C" {
        #[link_name = "now_ms"]
        fn host_now_ms() -> f64;
    }
    unsafe { host_now_ms() }
}
#[cfg(not(target_arch = "wasm32"))]
pub fn now_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
}

#[derive(Clone, Copy)]
pub enum Budget {
    Iters(u32),
    Time(Duration),
}

#[derive(Clone, Copy)]
pub struct Node {
    pub mv: u8,
    pub kids: u8,
    pub expanded: bool,
    pub proven: i8, // +1 win / -1 loss for the player who moved into this node
    pub parent: u32,
    pub first: u32,
    pub visits: u32,
    /// Solver: sum of results in [0,1]. Net: sum of values in [-1,1].
    /// Both from the view of the player who moved into this node.
    pub w: f32,
    pub prior: f32,
}

const NONE: u32 = u32::MAX;

impl Node {
    fn root() -> Node {
        Node { mv: 255, kids: 0, expanded: false, proven: 0, parent: NONE, first: 0, visits: 0, w: 0.0, prior: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub iters: u32,
    pub nodes: usize,
    pub reused_visits: u32,
    pub proven_root: i8,
}

#[derive(Clone, Copy, Debug)]
pub struct NetCfg {
    pub c_puct: f32,
    /// First-play urgency: unvisited child Q = parent Q - fpu_red.
    pub fpu_red: f32,
    /// Softmax temperature for the policy prior.
    pub ptemp: f32,
}

impl Default for NetCfg {
    fn default() -> Self {
        NetCfg { c_puct: 1.5, fpu_red: 0.2, ptemp: 1.0 }
    }
}

pub struct Tree {
    pub nodes: Vec<Node>,
    spare: Vec<Node>,
    pub root_board: Board,
    pub reuse: bool,
    rng: Rng,
}

impl Tree {
    pub fn new(seed: u64, reuse: bool) -> Tree {
        Tree {
            nodes: Vec::with_capacity(1 << 20),
            spare: Vec::new(),
            root_board: Board::new(),
            reuse,
            rng: Rng::new(seed),
        }
    }

    /// Point the tree at `b`, keeping the matching subtree (up to 2 plies
    /// below the old root) if reuse is on.
    pub fn set_root(&mut self, b: &Board) {
        if self.reuse && !self.nodes.is_empty() {
            if let Some(i) = self.find(b) {
                self.compact(i);
                self.root_board = *b;
                return;
            }
        }
        self.nodes.clear();
        self.nodes.push(Node::root());
        self.root_board = *b;
    }

    fn find(&self, b: &Board) -> Option<usize> {
        if self.root_board == *b {
            return Some(0);
        }
        let r = &self.nodes[0];
        if !r.expanded {
            return None;
        }
        for k in r.first as usize..(r.first + r.kids as u32) as usize {
            let mut b1 = self.root_board;
            b1.play(self.nodes[k].mv);
            if b1 == *b {
                return Some(k);
            }
            let n1 = &self.nodes[k];
            if n1.expanded && b1.ply() + 1 == b.ply() {
                for j in n1.first as usize..(n1.first + n1.kids as u32) as usize {
                    let mut b2 = b1;
                    b2.play(self.nodes[j].mv);
                    if b2 == *b {
                        return Some(j);
                    }
                }
            }
        }
        None
    }

    /// Copy the subtree under `i` into a fresh arena with `i` as the root.
    fn compact(&mut self, i: usize) {
        if i == 0 {
            return;
        }
        let mut out = std::mem::take(&mut self.spare);
        out.clear();
        let mut r = self.nodes[i];
        r.parent = NONE;
        out.push(r);
        let mut q = 0usize; // out[q] is next to process; its old index is in `old`
        let mut old: Vec<u32> = vec![i as u32];
        while q < out.len() {
            let on = self.nodes[old[q] as usize];
            if on.expanded && on.kids > 0 {
                let nf = out.len() as u32;
                for k in 0..on.kids as u32 {
                    let mut c = self.nodes[(on.first + k) as usize];
                    c.parent = q as u32;
                    out.push(c);
                    old.push(on.first + k);
                }
                out[q].first = nf;
            }
            q += 1;
        }
        self.spare = std::mem::replace(&mut self.nodes, out);
    }

    fn expand(&mut self, idx: usize, b: &Board, buf: &mut [u8; 81]) -> usize {
        let count = b.moves(buf);
        let fc = self.nodes.len() as u32;
        for &m in &buf[..count] {
            let mut c = *b;
            c.play(m);
            let proven = if c.result == 1 || c.result == 2 { 1 } else { 0 };
            self.nodes.push(Node { mv: m, parent: idx as u32, proven, ..Node::root() });
        }
        let n = &mut self.nodes[idx];
        n.first = fc;
        n.kids = count as u8;
        n.expanded = true;
        count
    }

    fn kids(&self, i: usize) -> std::ops::Range<usize> {
        let n = &self.nodes[i];
        n.first as usize..n.first as usize + n.kids as usize
    }

    /// Move choice shared by both searches (same rule as the prototype).
    pub fn best_move(&self) -> u8 {
        let ks = &self.nodes[self.kids(0)];
        ks.iter()
            .find(|c| c.proven == 1)
            .map(|c| c.mv)
            .or_else(|| ks.iter().filter(|c| c.proven != -1).max_by_key(|c| c.visits).map(|c| c.mv))
            .unwrap_or_else(|| ks.iter().max_by_key(|c| c.visits).unwrap().mv)
    }

    /// MCTS-Solver with random playouts (copy of prototype v2::search, solver on,
    /// smart playouts off), on the current root, keeping any reused subtree.
    pub fn search_solver(&mut self, budget: Budget) -> (u8, Stats) {
        let reused = self.nodes[0].visits;
        let mut buf = [0u8; 81];
        let start = now_ms();
        let mut iters = 0u32;
        loop {
            match budget {
                Budget::Time(d) => {
                    if iters & 255 == 0 && iters > 0 && now_ms() - start >= d.as_secs_f64() * 1000.0 {
                        break;
                    }
                }
                Budget::Iters(n) => {
                    if iters >= n {
                        break;
                    }
                }
            }
            iters += 1;
            if self.nodes[0].proven != 0 {
                break;
            }
            let mut idx = 0usize;
            let mut b = self.root_board;
            while self.nodes[idx].expanded && self.nodes[idx].kids > 0 && b.result == 0 {
                let pv = (self.nodes[idx].visits.max(1) as f32).ln();
                let mut best = usize::MAX;
                let mut best_s = f32::MIN;
                for k in self.kids(idx) {
                    let ch = &self.nodes[k];
                    let sc = if ch.proven == 1 {
                        f32::MAX
                    } else if ch.proven == -1 {
                        continue;
                    } else if ch.visits == 0 {
                        f32::MAX / 2.0
                    } else {
                        ch.w / ch.visits as f32 + 1.4 * (pv / ch.visits as f32).sqrt()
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
                b.play(self.nodes[idx].mv);
            }
            if b.result == 0 && !self.nodes[idx].expanded {
                self.expand(idx, &b, &mut buf);
            }
            let mover = b.turn ^ 1;
            let res = if b.result != 0 { b.result } else { playout(b, &mut self.rng) };
            if (res == 1 || res == 2) && b.result != 0 {
                self.nodes[idx].proven = if res == mover + 1 { 1 } else { -1 };
            }
            let mut who = mover;
            let mut i = idx;
            loop {
                let nd = &mut self.nodes[i];
                nd.visits += 1;
                nd.w += match res {
                    3 => 0.5,
                    r if r == who + 1 => 1.0,
                    _ => 0.0,
                };
                if nd.parent == NONE {
                    break;
                }
                let p = nd.parent as usize;
                let ks = self.kids(p);
                if self.nodes[ks.clone()].iter().any(|c| c.proven == 1) {
                    self.nodes[p].proven = -1;
                } else if self.nodes[ks].iter().all(|c| c.proven == -1) {
                    self.nodes[p].proven = 1;
                }
                i = p;
                who ^= 1;
            }
        }
        let st = Stats { iters, nodes: self.nodes.len(), reused_visits: reused, proven_root: self.nodes[0].proven };
        (self.best_move(), st)
    }

    /// Root value for the side to move in [-1, 1] (solver tree).
    pub fn solver_root_value(&self) -> f32 {
        let r = &self.nodes[0];
        match r.proven {
            -1 => 1.0,
            1 => -1.0,
            _ => 1.0 - 2.0 * (r.w / r.visits.max(1) as f32),
        }
    }

    /// Root value for the side to move in [-1, 1] (net tree).
    pub fn net_root_value(&self) -> f32 {
        let r = &self.nodes[0];
        match r.proven {
            -1 => 1.0,
            1 => -1.0,
            _ => -(r.w / r.visits.max(1) as f32),
        }
    }

    /// Policy label from the root: visit fractions; proven-loss moves get 0
    /// (unless every move loses); a proven win gets all the mass.
    pub fn root_policy(&self) -> Vec<(u8, f32)> {
        let ks = &self.nodes[self.kids(0)];
        let wins: Vec<_> = ks.iter().filter(|c| c.proven == 1).collect();
        if !wins.is_empty() {
            let p = 1.0 / wins.len() as f32;
            return ks.iter().map(|c| (c.mv, if c.proven == 1 { p } else { 0.0 })).collect();
        }
        let all_lose = ks.iter().all(|c| c.proven == -1);
        let tot: f32 =
            ks.iter().filter(|c| all_lose || c.proven != -1).map(|c| c.visits as f32).sum::<f32>().max(1e-9);
        ks.iter()
            .map(|c| (c.mv, if all_lose || c.proven != -1 { c.visits as f32 / tot } else { 0.0 }))
            .collect()
    }

    /// PUCT search guided by `net`, with the MCTS-Solver proof logic.
    pub fn search_net(&mut self, net: &Net, budget: Budget, cfg: &NetCfg) -> (u8, Stats) {
        let reused = self.nodes[0].visits;
        let mut buf = [0u8; 81];
        let mut logits = [0f32; 81];
        let start = now_ms();
        let mut iters = 0u32;
        loop {
            match budget {
                Budget::Time(d) => {
                    if iters & 31 == 0 && iters > 0 && now_ms() - start >= d.as_secs_f64() * 1000.0 {
                        break;
                    }
                }
                Budget::Iters(n) => {
                    if iters >= n {
                        break;
                    }
                }
            }
            if self.nodes[0].proven != 0 && self.nodes[0].expanded {
                break;
            }
            iters += 1;
            // select
            let mut idx = 0usize;
            let mut b = self.root_board;
            while self.nodes[idx].expanded && b.result == 0 && self.nodes[idx].proven == 0 {
                let nd = &self.nodes[idx];
                let sq = (nd.visits as f32).sqrt();
                let pq = if nd.visits > 0 { -nd.w / nd.visits as f32 } else { 0.0 };
                let fpu = pq - cfg.fpu_red;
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
                    let sc = q + cfg.c_puct * ch.prior * sq / (1.0 + ch.visits as f32);
                    if sc > best_s {
                        best_s = sc;
                        best = k;
                    }
                }
                if best == usize::MAX {
                    break; // all children lose: node is already proven
                }
                idx = best;
                b.play(self.nodes[idx].mv);
            }
            // evaluate, from the view of the player who moved into idx
            let was_proven = self.nodes[idx].proven;
            let val: f32;
            if b.result != 0 {
                if b.result == 3 {
                    val = 0.0;
                } else {
                    self.nodes[idx].proven = 1; // the mover just won
                    val = 1.0;
                }
            } else if self.nodes[idx].proven != 0 {
                val = self.nodes[idx].proven as f32;
            } else {
                let n = self.expand(idx, &b, &mut buf);
                let ks = self.kids(idx);
                if self.nodes[ks.clone()].iter().any(|c| c.proven == 1) {
                    self.nodes[idx].proven = -1; // side to move wins at once
                    val = -1.0;
                } else {
                    let v = net.eval(&b, &buf[..n], &mut logits);
                    let inv_t = 1.0 / cfg.ptemp;
                    let mx = logits[..n].iter().fold(f32::MIN, |m, &x| m.max(x));
                    let mut s = 0.0;
                    for l in logits[..n].iter_mut() {
                        *l = ((*l - mx) * inv_t).exp();
                        s += *l;
                    }
                    for (k, ci) in ks.enumerate() {
                        self.nodes[ci].prior = logits[k] / s;
                    }
                    val = -v;
                }
            }
            // backup with proof propagation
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
        let st = Stats { iters, nodes: self.nodes.len(), reused_visits: reused, proven_root: self.nodes[0].proven };
        (self.best_move(), st)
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
