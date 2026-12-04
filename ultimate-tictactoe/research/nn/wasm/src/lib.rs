//! Bare wasm32 module (no bindgen): net forward pass, MCTS-Solver and the
//! net search, for speed tests and WASM-speed matches in Node.
//! The host must provide `env.now_ms() -> f64`.
use uttt_nn::game::Board;
use uttt_nn::net::Net;
use uttt_nn::search::{Budget, NetCfg, Tree};
use std::time::Duration;

static mut NET: Option<Net> = None;
static mut GAME: Option<Game> = None;

struct Game {
    board: Board,
    solver: Tree,
    netp: Tree,
    cfg: NetCfg,
    last_iters: u32,
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn load_net(ptr: *const u8, len: usize) -> usize {
    let d = std::slice::from_raw_parts(ptr, len);
    NET = Some(Net::from_bytes(d));
    len
}

fn net() -> &'static Net {
    unsafe { (*std::ptr::addr_of!(NET)).as_ref().expect("load_net first") }
}

/// Evaluate the net `n` times on a fixed mid-game position; returns a checksum.
#[no_mangle]
pub extern "C" fn bench_eval(n: u32, plies: u32) -> f32 {
    let mut b = Board::new();
    let mut buf = [0u8; 81];
    let mut x = 12345u64;
    for _ in 0..plies {
        let k = b.moves(&mut buf);
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut c = b;
        c.play(buf[(x >> 33) as usize % k]);
        if c.is_over() {
            break;
        }
        b = c;
    }
    let k = b.moves(&mut buf);
    let mut lg = [0f32; 81];
    let mut acc = 0.0;
    for _ in 0..n {
        acc += net().eval(&b, &buf[..k], &mut lg);
    }
    acc
}

#[no_mangle]
pub unsafe extern "C" fn game_new(seed: u32, cpuct: f32, fpu: f32, ptemp: f32) {
    GAME = Some(Game {
        board: Board::new(),
        solver: Tree::new(seed as u64 ^ 0xA, true),
        netp: Tree::new(seed as u64 ^ 0xB, true),
        cfg: NetCfg { c_puct: cpuct, fpu_red: fpu, ptemp },
        last_iters: 0,
    });
}

fn game() -> &'static mut Game {
    unsafe { (*std::ptr::addr_of_mut!(GAME)).as_mut().expect("game_new first") }
}

#[no_mangle]
pub extern "C" fn game_play(mv: u32) {
    game().board.play(mv as u8);
}

/// 0 ongoing, 1 X wins, 2 O wins, 3 draw.
#[no_mangle]
pub extern "C" fn game_result() -> u32 {
    game().board.result as u32
}

#[no_mangle]
pub extern "C" fn game_turn() -> u32 {
    game().board.turn as u32
}

/// Search the current position with `kind` (0 = MCTS-Solver, 1 = net search)
/// for `ms` milliseconds; plays and returns the move.
#[no_mangle]
pub extern "C" fn game_search(kind: u32, ms: f64) -> u32 {
    let g = game();
    let d = Budget::Time(Duration::from_secs_f64(ms / 1000.0));
    let (mv, st) = if kind == 0 {
        g.solver.set_root(&g.board);
        g.solver.search_solver(d)
    } else {
        g.netp.set_root(&g.board);
        g.netp.search_net(net(), d, &g.cfg)
    };
    g.last_iters = st.iters;
    g.board.play(mv);
    mv as u32
}

#[no_mangle]
pub extern "C" fn last_iters() -> u32 {
    game().last_iters
}
