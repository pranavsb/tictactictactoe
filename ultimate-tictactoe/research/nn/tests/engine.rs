use uttt_nn::game::{Board, Rng};
use uttt_nn::search::{Budget, Tree};

/// Our copied Board must agree with the prototype engine move for move.
#[test]
fn board_matches_prototype() {
    let mut rng = Rng::new(3);
    let mut buf = [0u8; 81];
    let mut pbuf = [0u8; 81];
    for _ in 0..2000 {
        let mut a = Board::new();
        let mut p = uttt_engine_proto::Board::new();
        while !a.is_over() {
            let n = a.moves(&mut buf);
            let pn = p.moves(&mut pbuf);
            assert_eq!(&buf[..n], &pbuf[..pn]);
            let m = buf[rng.below(n)];
            a.play(m);
            p.play(m);
            assert_eq!(a.result, p.outcome());
            assert_eq!(a.turn, p.side());
        }
        assert!(p.is_over());
    }
}

/// Random positions where the side to move can win the game in one move.
pub fn win_in_one_positions(count: usize, seed: u64) -> Vec<Board> {
    let mut rng = Rng::new(seed);
    let mut buf = [0u8; 81];
    let mut out = Vec::new();
    while out.len() < count {
        let mut b = Board::new();
        while !b.is_over() {
            let n = b.moves(&mut buf);
            let wins = buf[..n].iter().any(|&m| {
                let mut c = b;
                c.play(m);
                c.result == b.turn + 1
            });
            if wins {
                out.push(b);
                break;
            }
            b.play(buf[rng.below(n)]);
        }
    }
    out
}

#[test]
fn solver_never_misses_win_in_one() {
    for (i, b) in win_in_one_positions(300, 11).iter().enumerate() {
        let mut t = Tree::new(i as u64, true);
        t.set_root(b);
        let (mv, _) = t.search_solver(Budget::Iters(200));
        let mut c = *b;
        c.play(mv);
        assert_eq!(c.result, b.turn + 1, "missed win in one");
    }
}

/// After reuse, the kept subtree must be self-consistent.
#[test]
fn tree_reuse_keeps_consistent_subtree() {
    let mut b = Board::new();
    let mut t = Tree::new(5, true);
    let mut buf = [0u8; 81];
    for _ in 0..12 {
        t.set_root(&b);
        let (mv, _) = t.search_solver(Budget::Iters(20_000));
        let r = &t.nodes[0];
        let s: u32 = (r.first..r.first + r.kids as u32).map(|k| t.nodes[k as usize].visits).sum();
        assert!(r.visits >= s && r.visits - s <= 1, "{} vs {}", r.visits, s);
        for (i, n) in t.nodes.iter().enumerate().skip(1) {
            let p = &t.nodes[n.parent as usize];
            assert!(p.expanded && (p.first as usize..p.first as usize + p.kids as usize).contains(&i));
        }
        b.play(mv);
        if b.is_over() {
            break;
        }
        let n = b.moves(&mut buf);
        b.play(buf[n / 2]);
        if b.is_over() {
            break;
        }
        // the new root must be found in the old tree (2 plies down) and keep visits
        let old_nodes = t.nodes.len();
        t.set_root(&b);
        assert!(t.nodes.len() < old_nodes);
        assert!(t.nodes[0].visits > 0, "reused subtree lost");
    }
}

/// The net search must take a game-winning move whenever one exists, even
/// with an untrained net and a 1-simulation budget, and also after tree reuse.
#[test]
fn net_search_never_misses_win_in_one() {
    use uttt_nn::search::NetCfg;
    let net = uttt_nn::train::init(99);
    for budget in [Budget::Iters(1), Budget::Iters(50), Budget::Iters(5000)] {
        for (i, b) in win_in_one_positions(500, 21).iter().enumerate() {
            let mut t = Tree::new(i as u64, true);
            t.set_root(b);
            let (mv, _) = t.search_net(&net, budget, &NetCfg::default());
            let mut c = *b;
            c.play(mv);
            assert_eq!(c.result, b.turn + 1, "missed win in one");
        }
    }
    // reused tree: search 2 plies earlier, then reach the win-in-one position
    let mut rng = Rng::new(4);
    let mut buf = [0u8; 81];
    let mut found = 0;
    for g in 0..400u64 {
        let mut b = Board::new();
        let mut t = Tree::new(g, true);
        while !b.is_over() {
            t.set_root(&b);
            let (mv, _) = t.search_net(&net, Budget::Iters(300), &NetCfg::default());
            let wins: Vec<u8> = {
                let n = b.moves(&mut buf);
                buf[..n].iter().copied().filter(|&m| { let mut c = b; c.play(m); c.result == b.turn + 1 }).collect()
            };
            if !wins.is_empty() {
                assert!(wins.contains(&mv), "missed win in one after reuse");
                found += 1;
                break;
            }
            b.play(mv);
            if b.is_over() { break; }
            let n = b.moves(&mut buf);
            b.play(buf[rng.below(n)]);
        }
    }
    assert!(found > 100, "only {found} positions checked");
}
