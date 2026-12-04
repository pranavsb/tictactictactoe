//! Browser bindings for the engine. Games cross the boundary as a move list
//! (`Uint8Array`, one byte per move), so the engine stays the only rules code.
use engine::ai::{self, Rng, Searcher};
use engine::nn::{Net, NetSearcher};
use engine::{Board, Outcome, Player};
use wasm_bindgen::prelude::*;

fn outcome_byte(o: Outcome) -> u8 {
    match o {
        Outcome::Ongoing => 0,
        Outcome::Win(Player::X) => 1,
        Outcome::Win(Player::O) => 2,
        Outcome::Draw => 3,
    }
}

/// Game state after `moves`, packed as 13 bytes:
/// `[valid, turn (0 X / 1 O), forced board (0-8, 9 = any), outcome, board0..board8]`.
/// Outcome bytes: 0 ongoing, 1 X won, 2 O won, 3 draw.
/// If `valid` is 0, the move list breaks the rules and the rest is zero.
#[wasm_bindgen]
pub fn state(moves: &[u8]) -> Vec<u8> {
    let Ok(b) = Board::from_moves(moves) else { return vec![0; 13] };
    let mut out = vec![1, b.turn() as u8, b.forced_board().unwrap_or(9), outcome_byte(b.outcome())];
    out.extend((0..9).map(|i| outcome_byte(b.small_board(i))));
    out
}

/// Legal moves after `moves`. Empty if the game is over or the list is invalid.
#[wasm_bindgen]
pub fn legal(moves: &[u8]) -> Vec<u8> {
    let Ok(b) = Board::from_moves(moves) else { return vec![] };
    let mut buf = [0u8; 81];
    let n = b.legal_moves(&mut buf);
    buf[..n].to_vec()
}

/// Easy (level 0) or Medium (level 1) move. Returns -1 if there is none.
#[wasm_bindgen]
pub fn quick_move(moves: &[u8], level: u8, seed: u32) -> i32 {
    let Ok(b) = Board::from_moves(moves) else { return -1 };
    let mut rng = Rng::new(seed as u64);
    let mv = match level {
        0 => ai::easy_move(&b, &mut rng),
        _ => ai::medium_move(&b, &mut rng),
    };
    mv.map_or(-1, i32::from)
}

thread_local! {
    /// Legend's net, loaded once per worker and kept for the page's life.
    static NET: std::cell::Cell<Option<&'static Net>> = const { std::cell::Cell::new(None) };
}

/// Loads Legend's weights (a UTNN file). Returns false if the file is bad.
#[wasm_bindgen]
pub fn load_net(bytes: &[u8]) -> bool {
    match Net::from_bytes(bytes) {
        Ok(n) => {
            // One small net (~250 KB of f32) for the page's life; never freed on purpose.
            NET.with(|c| c.set(Some(Box::leak(Box::new(n)))));
            true
        }
        Err(_) => false,
    }
}

#[wasm_bindgen]
pub fn net_loaded() -> bool {
    NET.with(|c| c.get().is_some())
}

/// Legend's net-guided search. Same chunked API as `Ai`.
#[wasm_bindgen]
pub struct NetAi {
    s: NetSearcher<'static>,
}

#[wasm_bindgen]
impl NetAi {
    /// Fails if `load_net` has not succeeded.
    #[wasm_bindgen(constructor)]
    pub fn new(moves: &[u8], seed: u32) -> Result<NetAi, JsError> {
        let net = NET.with(|c| c.get()).ok_or_else(|| JsError::new("net not loaded"))?;
        let b = Board::from_moves(moves).unwrap_or_default();
        Ok(NetAi { s: NetSearcher::new(net, b, seed as u64) })
    }

    pub fn run(&mut self, iters: u32) {
        self.s.run(iters);
    }

    pub fn proven(&self) -> bool {
        self.s.is_proven()
    }

    pub fn best(&self) -> i32 {
        self.s.best_move().map_or(-1, i32::from)
    }

    pub fn advance(&mut self, mv: u8) -> bool {
        if self.s.board().is_legal(mv).is_err() {
            return false;
        }
        self.s.advance(mv);
        true
    }

    pub fn iterations(&self) -> f64 {
        self.s.iterations() as f64
    }
}

/// A tree search that the worker runs in small chunks until its time is up.
/// `legend = true` gives MCTS-Solver; `false` gives plain MCTS (Hard, hints).
#[wasm_bindgen]
pub struct Ai {
    s: Searcher,
}

#[wasm_bindgen]
impl Ai {
    /// Starts a search at the position after `moves`. Invalid lists start from an empty board.
    #[wasm_bindgen(constructor)]
    pub fn new(moves: &[u8], legend: bool, seed: u32) -> Ai {
        let b = Board::from_moves(moves).unwrap_or_default();
        Ai { s: Searcher::new(b, legend, seed as u64) }
    }

    pub fn run(&mut self, iters: u32) {
        self.s.run(iters);
    }

    /// True once the result is proven; more search won't change the move.
    pub fn proven(&self) -> bool {
        self.s.is_proven()
    }

    /// Best move so far, or -1 if the game is over.
    pub fn best(&self) -> i32 {
        self.s.best_move().map_or(-1, i32::from)
    }

    /// Moves the root forward, keeping the matching subtree. False if illegal.
    pub fn advance(&mut self, mv: u8) -> bool {
        if self.s.board().is_legal(mv).is_err() {
            return false;
        }
        self.s.advance(mv);
        true
    }

    pub fn iterations(&self) -> f64 {
        self.s.iterations() as f64
    }
}
