//! Feature encoding, the 199-256-32-32 MLP (value + policy heads), inference
//! forward pass, and weight files (f32 / f16 / int8).
//!
//! Inputs (199, all 0/1, from the side to move's point of view):
//!   0..81    my stone at move index board*9+cell
//!   81..162  opponent stone at move index
//!   162..172 forced board 0..8, or 171 = any open board
//!   172..199 per small board b: 172+3b mine won, +1 theirs won, +2 drawn
//! Value head: tanh, from the side to move's view (+1 win, 0 draw, -1 loss).
//! Policy head: one logit per move index (81), softmax over legal moves.

use crate::game::Board;

pub const NIN: usize = 199;
pub const H1: usize = 256;
pub const H2: usize = 32;
pub const H3: usize = 32;
pub const NPOL: usize = 81;
pub const MAX_ACTIVE: usize = 100;

/// Active input indices. Returns count.
pub fn features(b: &Board, out: &mut [u16; MAX_ACTIVE]) -> usize {
    let me = b.turn as usize;
    let op = me ^ 1;
    let mut n = 0;
    for (side, base) in [(me, 0u16), (op, 81u16)] {
        for sb in 0..9 {
            let mut m = b.cells[side][sb];
            while m != 0 {
                let c = m.trailing_zeros() as u16;
                out[n] = base + sb as u16 * 9 + c;
                n += 1;
                m &= m - 1;
            }
        }
    }
    out[n] = 162 + b.forced_board().map(|f| f as u16).unwrap_or(9);
    n += 1;
    for sb in 0..9u16 {
        if b.won[me] & (1 << sb) != 0 {
            out[n] = 172 + 3 * sb;
            n += 1;
        } else if b.won[op] & (1 << sb) != 0 {
            out[n] = 172 + 3 * sb + 1;
            n += 1;
        } else if b.closed & (1 << sb) != 0 {
            out[n] = 172 + 3 * sb + 2;
            n += 1;
        }
    }
    n
}

/// Parameters in f32. Layout chosen for the sparse first layer:
/// w1 is [NIN][H1] (one contiguous row per input feature).
#[derive(Clone)]
pub struct Net {
    pub w1: Vec<f32>, // NIN*H1
    pub b1: Vec<f32>, // H1
    pub w2: Vec<f32>, // H2*H1 (row per output)
    pub b2: Vec<f32>,
    pub w3: Vec<f32>, // H3*H2
    pub b3: Vec<f32>,
    pub wv: Vec<f32>, // H3
    pub bv: Vec<f32>, // 1
    pub wp: Vec<f32>, // NPOL*H3
    pub bp: Vec<f32>, // NPOL
}

pub const NPARAMS: usize = NIN * H1 + H1 + H2 * H1 + H2 + H3 * H2 + H3 + H3 + 1 + NPOL * H3 + NPOL;

impl Net {
    pub fn zeros() -> Net {
        Net {
            w1: vec![0.0; NIN * H1],
            b1: vec![0.0; H1],
            w2: vec![0.0; H2 * H1],
            b2: vec![0.0; H2],
            w3: vec![0.0; H3 * H2],
            b3: vec![0.0; H3],
            wv: vec![0.0; H3],
            bv: vec![0.0; 1],
            wp: vec![0.0; NPOL * H3],
            bp: vec![0.0; NPOL],
        }
    }

    pub fn tensors(&self) -> [&Vec<f32>; 10] {
        [&self.w1, &self.b1, &self.w2, &self.b2, &self.w3, &self.b3, &self.wv, &self.bv, &self.wp, &self.bp]
    }
    pub fn tensors_mut(&mut self) -> [&mut Vec<f32>; 10] {
        [
            &mut self.w1, &mut self.b1, &mut self.w2, &mut self.b2, &mut self.w3, &mut self.b3, &mut self.wv,
            &mut self.bv, &mut self.wp, &mut self.bp,
        ]
    }
    /// Row length used for per-row int8 scales.
    fn row_len(t: usize) -> usize {
        [H1, H1, H1, H2, H2, H3, H3, 1, H3, NPOL][t]
    }

    /// Inference forward pass. Returns the value (side to move) and fills
    /// `logits[k]` for each legal move `moves[k]`.
    pub fn eval(&self, b: &Board, moves: &[u8], logits: &mut [f32]) -> f32 {
        let mut f = [0u16; MAX_ACTIVE];
        let n = features(b, &mut f);
        self.eval_features(&f[..n], moves, logits)
    }

    pub fn eval_features(&self, f: &[u16], moves: &[u8], logits: &mut [f32]) -> f32 {
        let mut a1 = [0f32; H1];
        a1.copy_from_slice(&self.b1);
        for &i in f {
            let row = &self.w1[i as usize * H1..(i as usize + 1) * H1];
            for (a, w) in a1.iter_mut().zip(row) {
                *a += *w;
            }
        }
        for a in a1.iter_mut() {
            *a = a.max(0.0);
        }
        let mut a2 = [0f32; H2];
        for o in 0..H2 {
            a2[o] = (dot(&self.w2[o * H1..(o + 1) * H1], &a1) + self.b2[o]).max(0.0);
        }
        let mut a3 = [0f32; H3];
        for o in 0..H3 {
            a3[o] = (dot(&self.w3[o * H2..(o + 1) * H2], &a2) + self.b3[o]).max(0.0);
        }
        for (k, &m) in moves.iter().enumerate() {
            let m = m as usize;
            logits[k] = dot(&self.wp[m * H3..(m + 1) * H3], &a3) + self.bp[m];
        }
        (dot(&self.wv, &a3) + self.bv[0]).tanh()
    }

    // ---- weight files ----
    // Header: b"UTNN", version u8 = 1, format u8 (0 f32, 1 f16, 2 int8), then
    // the 10 tensors in order. f32/f16: raw little-endian values. int8: per row,
    // an f32 scale then the int8 values (value = q * scale).

    pub fn to_bytes(&self, format: u8) -> Vec<u8> {
        let mut out = b"UTNN".to_vec();
        out.push(1);
        out.push(format);
        for (t, v) in self.tensors().iter().enumerate() {
            match format {
                0 => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
                1 => v.iter().for_each(|x| out.extend_from_slice(&f32_to_f16(*x).to_le_bytes())),
                2 => {
                    for row in v.chunks(Self::row_len(t)) {
                        let mx = row.iter().fold(0f32, |m, x| m.max(x.abs()));
                        let scale = if mx > 0.0 { mx / 127.0 } else { 1.0 };
                        out.extend_from_slice(&scale.to_le_bytes());
                        for x in row {
                            out.push(((x / scale).round().clamp(-127.0, 127.0) as i8) as u8);
                        }
                    }
                }
                _ => panic!("bad format"),
            }
        }
        out
    }

    pub fn from_bytes(data: &[u8]) -> Net {
        assert_eq!(&data[..4], b"UTNN", "not a UTNN file");
        assert_eq!(data[4], 1, "version");
        let format = data[5];
        let mut p = 6;
        let mut net = Net::zeros();
        for (t, v) in net.tensors_mut().into_iter().enumerate() {
            let rl = Self::row_len(t);
            match format {
                0 => {
                    for x in v.iter_mut() {
                        *x = f32::from_le_bytes(data[p..p + 4].try_into().unwrap());
                        p += 4;
                    }
                }
                1 => {
                    for x in v.iter_mut() {
                        *x = f16_to_f32(u16::from_le_bytes([data[p], data[p + 1]]));
                        p += 2;
                    }
                }
                2 => {
                    for row in v.chunks_mut(rl) {
                        let scale = f32::from_le_bytes(data[p..p + 4].try_into().unwrap());
                        p += 4;
                        for x in row.iter_mut() {
                            *x = (data[p] as i8) as f32 * scale;
                            p += 1;
                        }
                    }
                }
                _ => panic!("bad format"),
            }
        }
        assert_eq!(p, data.len(), "trailing bytes");
        net
    }

    pub fn load(path: &str) -> Net {
        Net::from_bytes(&std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}")))
    }
}

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    // 8 independent accumulators so the compiler can vectorize without reassociation.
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

pub fn f32_to_f16(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32;
    let man = b & 0x7f_ffff;
    if exp == 0xff {
        return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 31 {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = man | 0x80_0000;
        let shift = (14 - e) as u32;
        let half = 1u32 << (shift - 1);
        let mut r = m >> shift;
        let rem = m & ((1 << shift) - 1);
        if rem > half || (rem == half && r & 1 == 1) {
            r += 1;
        }
        return sign | r as u16;
    }
    let mut r = ((e as u32) << 10) | (man >> 13);
    let rem = man & 0x1fff;
    if rem > 0x1000 || (rem == 0x1000 && r & 1 == 1) {
        r += 1;
    }
    sign | r as u16
}

pub fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let man = (h & 0x3ff) as u32;
    let bits = if exp == 0 {
        if man == 0 {
            sign
        } else {
            let mut e = 127 - 15 + 1;
            let mut m = man;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | ((e as u32) << 23) | ((m & 0x3ff) << 13)
        }
    } else if exp == 31 {
        sign | 0x7f80_0000 | (man << 13)
    } else {
        sign | ((exp + 127 - 15) << 23) | (man << 13)
    };
    f32::from_bits(bits)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn param_count_matches_study() {
        assert_eq!(NPARAMS, 63_186);
    }
    #[test]
    fn f16_roundtrip() {
        for &x in &[0.0f32, 1.0, -2.5, 0.1, 1e-5, 65504.0, -0.333] {
            let y = f16_to_f32(f32_to_f16(x));
            assert!((x - y).abs() <= x.abs() * 1e-3 + 1e-7, "{x} -> {y}");
        }
    }
}
