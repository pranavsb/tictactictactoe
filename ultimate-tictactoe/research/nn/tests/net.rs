use uttt_nn::data::Record;
use uttt_nn::game::{Board, Rng};
use uttt_nn::net::{features, Net, MAX_ACTIVE};
use uttt_nn::train::{backward, forward, init, legal_softmax, sample};

fn positions(n: usize, seed: u64) -> Vec<Board> {
    let mut rng = Rng::new(seed);
    let mut buf = [0u8; 81];
    let mut out = Vec::new();
    while out.len() < n {
        let mut b = Board::new();
        let stop = rng.below(60);
        for _ in 0..stop {
            let k = b.moves(&mut buf);
            let mut c = b;
            c.play(buf[rng.below(k)]);
            if c.is_over() {
                break;
            }
            b = c;
        }
        out.push(b);
    }
    out
}

/// Inference forward (sparse, legal logits only) == training forward (dense).
#[test]
fn inference_forward_matches_training_forward() {
    let net = init(42);
    let mut buf = [0u8; 81];
    let mut lg = [0f32; 81];
    for b in positions(500, 1) {
        let n = b.moves(&mut buf);
        let v = net.eval(&b, &buf[..n], &mut lg);
        let mut f = [0u16; MAX_ACTIVE];
        let nf = features(&b, &mut f);
        let a = forward(&net, &f[..nf]);
        assert!((v - a.v).abs() < 1e-4, "value {v} vs {}", a.v);
        for k in 0..n {
            let t = a.logits[buf[k] as usize];
            assert!((lg[k] - t).abs() < 1e-4 * (1.0 + t.abs()), "logit {} vs {t}", lg[k]);
        }
    }
}

/// Fixed-input golden check: the same net after a save/load round trip in f32
/// gives identical outputs, and f16 stays within 1e-2.
#[test]
fn weight_files_roundtrip() {
    let net = init(7);
    let f32n = Net::from_bytes(&net.to_bytes(0));
    let f16n = Net::from_bytes(&net.to_bytes(1));
    let i8n = Net::from_bytes(&net.to_bytes(2));
    let mut buf = [0u8; 81];
    let mut lg = [0f32; 81];
    let mut lg2 = [0f32; 81];
    for b in positions(100, 2) {
        let n = b.moves(&mut buf);
        let v = net.eval(&b, &buf[..n], &mut lg);
        assert_eq!(v, f32n.eval(&b, &buf[..n], &mut lg2));
        assert_eq!(&lg[..n], &lg2[..n]);
        assert!((v - f16n.eval(&b, &buf[..n], &mut lg2)).abs() < 1e-2);
        assert!((v - i8n.eval(&b, &buf[..n], &mut lg2)).abs() < 0.1);
    }
    assert_eq!(net.to_bytes(1).len(), 6 + 2 * uttt_nn::net::NPARAMS);
}

/// Backprop gradient matches a finite difference on sampled weights.
#[test]
fn gradient_check() {
    let mut net = init(3);
    // make biases nonzero so no unit sits exactly at the ReLU kink
    net.b1.iter_mut().enumerate().for_each(|(i, b)| *b = 0.05 * ((i % 7) as f32 - 3.0));
    let b = positions(1, 9)[0];
    let mut pi = [0u16; 81];
    let mut buf = [0u8; 81];
    let n = b.moves(&mut buf);
    for k in 0..n {
        pi[buf[k] as usize] = (1000 * (k + 1)) as u16;
    }
    let r = Record { board: b, z: 1, proven: 0, q: 0.3, pi, game: 0, ply: 0 };
    let s = sample(&r, 3, 0.75);
    let loss = |net: &Net| -> f64 {
        let a = forward(net, &s.feats);
        let p = legal_softmax(&a.logits, &s.legal);
        let mut l = ((a.v - s.vt) as f64).powi(2);
        for &m in &s.legal {
            if s.pi[m as usize] > 0.0 {
                l -= s.pi[m as usize] as f64 * (p[m as usize] as f64).ln();
            }
        }
        l
    };
    let mut g = Net::zeros();
    backward(&net, &s, 1.0, &mut g);
    let mut rng = Rng::new(5);
    let mut checked = 0;
    for t in 0..10 {
        for _ in 0..20 {
            let len = net.tensors()[t].len();
            let k = if t == 0 {
                // pick an active input row
                let i = s.feats[rng.below(s.feats.len())] as usize;
                i * 256 + rng.below(256)
            } else {
                rng.below(len)
            };
            let an = g.tensors()[t][k] as f64;
            let h = 1e-3f32;
            let mut p = net.clone();
            p.tensors_mut()[t][k] += h;
            let mut m = net.clone();
            m.tensors_mut()[t][k] -= h;
            let num = (loss(&p) - loss(&m)) / (2.0 * h as f64);
            assert!((an - num).abs() < 2e-3 + 2e-2 * num.abs(), "tensor {t} idx {k}: analytic {an} numeric {num}");
            checked += 1;
        }
    }
    assert_eq!(checked, 200);
}
