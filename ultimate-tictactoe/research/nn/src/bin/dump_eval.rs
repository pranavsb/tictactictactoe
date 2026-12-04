//! Writes net values for 60 random positions, so the engine crate's port can
//! be checked against this forward pass. Line: "m1,m2,... | value logit_of_first_legal_move".
use uttt_nn::game::{Board, Rng};
use uttt_nn::net::Net;

fn main() {
    let net = Net::load("data/final/legend_r1.i8");
    let mut rng = Rng::new(77);
    let mut buf = [0u8; 81];
    let mut logits = [0f32; 81];
    let mut lines = 0;
    while lines < 60 {
        let mut b = Board::new();
        let mut moves: Vec<u8> = Vec::new();
        let stop = rng.below(50);
        while !b.is_over() && moves.len() < stop {
            let n = b.moves(&mut buf);
            let m = buf[rng.below(n)];
            b.play(m);
            moves.push(m);
        }
        if b.is_over() {
            continue;
        }
        let n = b.moves(&mut buf);
        let v = net.eval(&b, &buf[..n], &mut logits);
        let ms: Vec<String> = moves.iter().map(|m| m.to_string()).collect();
        println!("{} | {:.7} {:.7}", ms.join(","), v, logits[0]);
        lines += 1;
    }
}
