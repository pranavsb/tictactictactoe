//! Ultimate TicTacToe rules, copied from `research/prototype/engine/src/lib.rs`
//! (same bit layout and the same rule) with public fields so the feature
//! encoder and symmetry code can read them.
//! Rule: your cell sends the opponent to that small board; if it is won or
//! full, the opponent may play in any open board.

pub const LINES: [u16; 8] = [0x007, 0x038, 0x1C0, 0x049, 0x092, 0x124, 0x111, 0x054];
pub const FULL: u16 = 0x1FF;

#[inline]
pub fn has_line(m: u16) -> bool {
    LINES.iter().any(|&l| m & l == l)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Board {
    pub cells: [[u16; 9]; 2], // per player, per small board, 9-bit masks
    pub won: [u16; 2],        // small boards won per player
    pub closed: u16,          // won or full small boards
    pub forced: u8,           // 0..8, or 9 = anywhere (raw: last cell played)
    pub turn: u8,             // 0 = X, 1 = O
    pub result: u8,           // 0 ongoing, 1 X wins, 2 O wins, 3 draw
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    pub fn new() -> Self {
        Board { cells: [[0; 9]; 2], won: [0; 2], closed: 0, forced: 9, turn: 0, result: 0 }
    }

    /// The board the next move must go in, or None for any open board.
    #[inline]
    pub fn forced_board(&self) -> Option<usize> {
        if self.forced < 9 && self.closed & (1 << self.forced) == 0 {
            Some(self.forced as usize)
        } else {
            None
        }
    }

    /// Legal moves as (board*9 + cell). Returns count.
    pub fn moves(&self, out: &mut [u8; 81]) -> usize {
        let mut n = 0;
        let mut push_board = |b: usize, out: &mut [u8; 81]| {
            let mut free = !(self.cells[0][b] | self.cells[1][b]) & FULL;
            while free != 0 {
                let c = free.trailing_zeros() as usize;
                out[n] = (b * 9 + c) as u8;
                n += 1;
                free &= free - 1;
            }
        };
        if let Some(f) = self.forced_board() {
            push_board(f, out);
        } else {
            for b in 0..9 {
                if self.closed & (1 << b) == 0 {
                    push_board(b, out);
                }
            }
        }
        n
    }

    #[inline]
    pub fn is_over(&self) -> bool {
        self.result != 0
    }

    pub fn play(&mut self, mv: u8) {
        let (b, c) = ((mv / 9) as usize, (mv % 9) as usize);
        let p = self.turn as usize;
        self.cells[p][b] |= 1 << c;
        if has_line(self.cells[p][b]) {
            self.won[p] |= 1 << b;
            self.closed |= 1 << b;
            if has_line(self.won[p]) {
                self.result = 1 + p as u8;
            }
        } else if (self.cells[0][b] | self.cells[1][b]) == FULL {
            self.closed |= 1 << b;
        }
        if self.result == 0 && self.closed == FULL {
            self.result = 3;
        }
        self.forced = c as u8;
        self.turn ^= 1;
    }

    /// Number of stones on the board.
    pub fn ply(&self) -> u32 {
        self.cells.iter().flatten().map(|m| m.count_ones()).sum()
    }
}

/// xorshift64, as in the prototype.
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        for _ in 0..4 {
            r.next();
        }
        r
    }
    #[inline]
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    #[inline]
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

// ---- The 8 symmetries of the square, applied to both the big and small boards ----

/// SYM[s][i] = where cell i (row*3+col) goes under symmetry s.
pub const SYM: [[u8; 9]; 8] = {
    let mut t = [[0u8; 9]; 8];
    let mut s = 0;
    while s < 8 {
        let mut i = 0;
        while i < 9 {
            let (r, c) = (i / 3, i % 3);
            // rotate k times by 90 degrees, then optionally mirror columns
            let (mut rr, mut cc) = (r, c);
            let mut k = 0;
            while k < s % 4 {
                let nr = cc;
                let nc = 2 - rr;
                rr = nr;
                cc = nc;
                k += 1;
            }
            if s >= 4 {
                cc = 2 - cc;
            }
            t[s][i] = (rr * 3 + cc) as u8;
            i += 1;
        }
        s += 1;
    }
    t
};

#[inline]
pub fn sym_mask(s: usize, m: u16) -> u16 {
    let mut out = 0u16;
    let mut x = m;
    while x != 0 {
        let i = x.trailing_zeros() as usize;
        out |= 1 << SYM[s][i];
        x &= x - 1;
    }
    out
}

#[inline]
pub fn sym_move(s: usize, mv: u8) -> u8 {
    let (b, c) = ((mv / 9) as usize, (mv % 9) as usize);
    SYM[s][b] * 9 + SYM[s][c]
}

pub fn sym_board(s: usize, b: &Board) -> Board {
    let mut o = *b;
    for p in 0..2 {
        for i in 0..9 {
            o.cells[p][SYM[s][i] as usize] = sym_mask(s, b.cells[p][i]);
        }
        o.won[p] = sym_mask(s, b.won[p]);
    }
    o.closed = sym_mask(s, b.closed);
    o.forced = if b.forced < 9 { SYM[s][b.forced as usize] } else { 9 };
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symmetries_are_distinct_permutations_preserving_lines() {
        let mut seen = std::collections::HashSet::new();
        for s in 0..8 {
            let mut p = SYM[s];
            seen.insert(p);
            p.sort();
            assert_eq!(p, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
            for &l in LINES.iter() {
                assert!(LINES.contains(&sym_mask(s, l)), "line not preserved");
            }
        }
        assert_eq!(seen.len(), 8);
    }

    #[test]
    fn symmetry_commutes_with_play() {
        let mut rng = Rng::new(7);
        let mut buf = [0u8; 81];
        for g in 0..200 {
            let mut b = Board::new();
            let s = g % 8;
            while !b.is_over() {
                let n = b.moves(&mut buf);
                let mut sb = sym_board(s, &b);
                let mut sbuf = [0u8; 81];
                let sn = sb.moves(&mut sbuf);
                assert_eq!(n, sn);
                let mut a: Vec<u8> = buf[..n].iter().map(|&m| sym_move(s, m)).collect();
                a.sort();
                let mut c: Vec<u8> = sbuf[..sn].to_vec();
                c.sort();
                assert_eq!(a, c);
                let m = buf[rng.below(n)];
                b.play(m);
                sb.play(sym_move(s, m));
                assert_eq!(sb, sym_board(s, &b));
            }
        }
    }
}
