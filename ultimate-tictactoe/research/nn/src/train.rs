//! Training: dense forward pass, hand-written backprop, AdamW.
//! The forward here is written separately from `Net::eval` (dense input,
//! all 81 logits) so the unit test can check one against the other.

use crate::data::Record;
use crate::game::{sym_board, sym_move, Rng};
use crate::net::{features, Net, H1, H2, H3, MAX_ACTIVE, NIN, NPOL};

pub struct Sample {
    pub feats: Vec<u16>,
    pub legal: Vec<u8>,
    pub pi: [f32; 81], // normalized over legal moves
    pub vt: f32,       // value target, side to move
    pub z: i8,
    pub q: f32,
}

/// Build a training sample from a record under symmetry `s`.
/// Value target: proven result if the label search proved it, else
/// `lambda * q + (1 - lambda) * z`.
pub fn sample(r: &Record, s: usize, lambda: f32) -> Sample {
    let b = sym_board(s, &r.board);
    let mut f = [0u16; MAX_ACTIVE];
    let n = features(&b, &mut f);
    let mut buf = [0u8; 81];
    let nm = b.moves(&mut buf);
    let mut pi = [0f32; 81];
    let mut tot = 0.0;
    for m in 0..81u8 {
        let p = r.pi[m as usize] as f32;
        if p > 0.0 {
            pi[sym_move(s, m) as usize] = p;
            tot += p;
        }
    }
    if tot > 0.0 {
        pi.iter_mut().for_each(|x| *x /= tot);
    } else {
        for &m in &buf[..nm] {
            pi[m as usize] = 1.0 / nm as f32;
        }
    }
    let vt = if r.proven != 0 { r.proven as f32 } else { lambda * r.q + (1.0 - lambda) * r.z as f32 };
    Sample { feats: f[..n].to_vec(), legal: buf[..nm].to_vec(), pi, vt, z: r.z, q: r.q }
}

pub struct Acts {
    pub x: [f32; NIN],
    pub a1: [f32; H1],
    pub a2: [f32; H2],
    pub a3: [f32; H3],
    pub logits: [f32; NPOL],
    pub v: f32,
}

/// Dense training forward pass.
pub fn forward(net: &Net, feats: &[u16]) -> Acts {
    let mut x = [0f32; NIN];
    for &i in feats {
        x[i as usize] = 1.0;
    }
    let mut a1 = [0f32; H1];
    for j in 0..H1 {
        let mut s = net.b1[j];
        for i in 0..NIN {
            s += x[i] * net.w1[i * H1 + j];
        }
        a1[j] = if s > 0.0 { s } else { 0.0 };
    }
    let mut a2 = [0f32; H2];
    for o in 0..H2 {
        let mut s = net.b2[o];
        for j in 0..H1 {
            s += net.w2[o * H1 + j] * a1[j];
        }
        a2[o] = if s > 0.0 { s } else { 0.0 };
    }
    let mut a3 = [0f32; H3];
    for o in 0..H3 {
        let mut s = net.b3[o];
        for j in 0..H2 {
            s += net.w3[o * H2 + j] * a2[j];
        }
        a3[o] = if s > 0.0 { s } else { 0.0 };
    }
    let mut logits = [0f32; NPOL];
    for m in 0..NPOL {
        let mut s = net.bp[m];
        for j in 0..H3 {
            s += net.wp[m * H3 + j] * a3[j];
        }
        logits[m] = s;
    }
    let mut zv = net.bv[0];
    for j in 0..H3 {
        zv += net.wv[j] * a3[j];
    }
    Acts { x, a1, a2, a3, logits, v: zv.tanh() }
}

pub struct LossParts {
    pub vloss: f64,
    pub ploss: f64,
}

/// Softmax over legal moves (returns probabilities indexed by move).
pub fn legal_softmax(logits: &[f32; NPOL], legal: &[u8]) -> [f32; NPOL] {
    let mx = legal.iter().map(|&m| logits[m as usize]).fold(f32::MIN, f32::max);
    let mut p = [0f32; NPOL];
    let mut s = 0.0;
    for &m in legal {
        let e = (logits[m as usize] - mx).exp();
        p[m as usize] = e;
        s += e;
    }
    for &m in legal {
        p[m as usize] /= s;
    }
    p
}

/// Accumulate gradients of `vcoef * (v - vt)^2 + CE(pi, softmax)` into `g`.
pub fn backward(net: &Net, s: &Sample, vcoef: f32, g: &mut Net) -> LossParts {
    let a = forward(net, &s.feats);
    let p = legal_softmax(&a.logits, &s.legal);
    let mut ploss = 0.0f64;
    let mut dl = [0f32; NPOL];
    for &m in &s.legal {
        let m = m as usize;
        if s.pi[m] > 0.0 {
            ploss -= s.pi[m] as f64 * (p[m].max(1e-12) as f64).ln();
        }
        dl[m] = p[m] - s.pi[m];
    }
    let err = a.v - s.vt;
    let dz = 2.0 * vcoef * err * (1.0 - a.v * a.v);
    // heads
    let mut d3 = [0f32; H3];
    for j in 0..H3 {
        g.wv[j] += dz * a.a3[j];
        d3[j] += dz * net.wv[j];
    }
    g.bv[0] += dz;
    for &m in &s.legal {
        let m = m as usize;
        let d = dl[m];
        if d == 0.0 {
            continue;
        }
        g.bp[m] += d;
        for j in 0..H3 {
            g.wp[m * H3 + j] += d * a.a3[j];
            d3[j] += d * net.wp[m * H3 + j];
        }
    }
    // layer 3
    let mut d2 = [0f32; H2];
    for o in 0..H3 {
        if a.a3[o] <= 0.0 {
            continue;
        }
        let d = d3[o];
        g.b3[o] += d;
        for j in 0..H2 {
            g.w3[o * H2 + j] += d * a.a2[j];
            d2[j] += d * net.w3[o * H2 + j];
        }
    }
    // layer 2
    let mut d1 = [0f32; H1];
    for o in 0..H2 {
        if a.a2[o] <= 0.0 {
            continue;
        }
        let d = d2[o];
        g.b2[o] += d;
        let w = &net.w2[o * H1..(o + 1) * H1];
        let gw = &mut g.w2[o * H1..(o + 1) * H1];
        for j in 0..H1 {
            gw[j] += d * a.a1[j];
            d1[j] += d * w[j];
        }
    }
    // layer 1 (sparse input)
    for j in 0..H1 {
        if a.a1[j] <= 0.0 {
            d1[j] = 0.0;
        }
        g.b1[j] += d1[j];
    }
    for &i in &s.feats {
        let gw = &mut g.w1[i as usize * H1..(i as usize + 1) * H1];
        for j in 0..H1 {
            gw[j] += d1[j];
        }
    }
    LossParts { vloss: (err * err) as f64, ploss }
}

pub fn init(seed: u64) -> Net {
    let mut rng = Rng::new(seed);
    let mut gauss = move || {
        // Box-Muller
        let u1 = rng.unit().max(1e-7);
        let u2 = rng.unit();
        (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
    };
    let mut n = Net::zeros();
    // ~40 active inputs per position
    n.w1.iter_mut().for_each(|w| *w = gauss() * (2.0f32 / 40.0).sqrt());
    n.w2.iter_mut().for_each(|w| *w = gauss() * (2.0 / H1 as f32).sqrt());
    n.w3.iter_mut().for_each(|w| *w = gauss() * (2.0 / H2 as f32).sqrt());
    n.wv.iter_mut().for_each(|w| *w = gauss() * 0.05);
    n.wp.iter_mut().for_each(|w| *w = gauss() * 0.05);
    n
}

pub struct Adam {
    m: Net,
    v: Net,
    t: i32,
}

impl Adam {
    pub fn new() -> Adam {
        Adam { m: Net::zeros(), v: Net::zeros(), t: 0 }
    }
    /// AdamW step with gradient `g` (already averaged over the batch).
    pub fn step(&mut self, net: &mut Net, g: &Net, lr: f32, wd: f32) {
        self.t += 1;
        let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
        let c1 = 1.0 - b1.powi(self.t);
        let c2 = 1.0 - b2.powi(self.t);
        let ms = self.m.tensors_mut();
        let vs = self.v.tensors_mut();
        let gs = g.tensors();
        for (ti, ((w, m), v)) in net.tensors_mut().into_iter().zip(ms).zip(vs).enumerate() {
            let decay = if ti % 2 == 0 { wd } else { 0.0 }; // no decay on biases
            let gt = gs[ti];
            for k in 0..w.len() {
                let gk = gt[k];
                m[k] = b1 * m[k] + (1.0 - b1) * gk;
                v[k] = b2 * v[k] + (1.0 - b2) * gk * gk;
                let mh = m[k] / c1;
                let vh = v[k] / c2;
                w[k] -= lr * (mh / (vh.sqrt() + eps) + decay * w[k]);
            }
        }
    }
}

impl Default for Adam {
    fn default() -> Self {
        Self::new()
    }
}

/// Add `b` into `a`, scaled.
pub fn add_scaled(a: &mut Net, b: &Net, k: f32) {
    for (x, y) in a.tensors_mut().into_iter().zip(b.tensors()) {
        for (p, q) in x.iter_mut().zip(y.iter()) {
            *p += k * q;
        }
    }
}

pub fn zero(a: &mut Net) {
    for x in a.tensors_mut() {
        x.iter_mut().for_each(|v| *v = 0.0);
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Metrics {
    pub n: usize,
    pub vmse: f64,     // vs value target
    pub vmse_z: f64,   // vs final game result
    pub ploss: f64,    // policy cross-entropy
    pub top1: f64,     // argmax policy == argmax search visits
    pub vacc_z: f64,   // sign(v) == z on decisive games
    pub vacc_q: f64,   // sign(v) == sign(target) where |target| >= 0.2
    pub entropy: f64,  // entropy of the search policy target (floor for ploss)
}

pub fn evaluate(net: &Net, samples: &[Sample]) -> Metrics {
    let mut m = Metrics::default();
    let (mut nz, mut nq) = (0usize, 0usize);
    for s in samples {
        let a = forward(net, &s.feats);
        let p = legal_softmax(&a.logits, &s.legal);
        m.vmse += ((a.v - s.vt) as f64).powi(2);
        m.vmse_z += ((a.v - s.z as f32) as f64).powi(2);
        let mut best_net = s.legal[0] as usize;
        let mut best_pi = s.legal[0] as usize;
        for &mv in &s.legal {
            let mv = mv as usize;
            if s.pi[mv] > 0.0 {
                m.ploss -= s.pi[mv] as f64 * (p[mv].max(1e-12) as f64).ln();
                m.entropy -= s.pi[mv] as f64 * (s.pi[mv] as f64).ln();
            }
            if p[mv] > p[best_net] {
                best_net = mv;
            }
            if s.pi[mv] > s.pi[best_pi] {
                best_pi = mv;
            }
        }
        if best_net == best_pi {
            m.top1 += 1.0;
        }
        if s.z != 0 {
            nz += 1;
            if (a.v > 0.0) == (s.z > 0) {
                m.vacc_z += 1.0;
            }
        }
        if s.vt.abs() >= 0.2 {
            nq += 1;
            if (a.v > 0.0) == (s.vt > 0.0) {
                m.vacc_q += 1.0;
            }
        }
    }
    let n = samples.len().max(1) as f64;
    m.n = samples.len();
    m.vmse /= n;
    m.vmse_z /= n;
    m.ploss /= n;
    m.top1 /= n;
    m.entropy /= n;
    m.vacc_z /= nz.max(1) as f64;
    m.vacc_q /= nq.max(1) as f64;
    m
}
