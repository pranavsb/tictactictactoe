//! Training record format (fixed 218 bytes, little-endian).
use crate::game::Board;

pub const REC: usize = 218;

#[derive(Clone)]
pub struct Record {
    pub board: Board,
    pub z: i8,        // final game result, side to move view: +1 / 0 / -1
    pub proven: i8,   // label search proved the root: +1 side to move wins, -1 loses
    pub q: f32,       // label search root value, side to move view, [-1, 1]
    pub pi: [u16; 81], // visit fraction * 65535 per move index
    pub game: u32,
    pub ply: u8,
}

impl Record {
    pub fn write(&self, out: &mut Vec<u8>) {
        let b = &self.board;
        for p in 0..2 {
            for i in 0..9 {
                out.extend_from_slice(&b.cells[p][i].to_le_bytes());
            }
        }
        for p in 0..2 {
            out.extend_from_slice(&b.won[p].to_le_bytes());
        }
        out.extend_from_slice(&b.closed.to_le_bytes());
        out.extend_from_slice(&[b.forced, b.turn, b.result, self.z as u8, self.proven as u8]);
        out.extend_from_slice(&self.q.to_le_bytes());
        for x in self.pi {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out.extend_from_slice(&self.game.to_le_bytes());
        out.push(self.ply);
    }

    pub fn read(d: &[u8]) -> Record {
        let u16at = |i: usize| u16::from_le_bytes([d[i], d[i + 1]]);
        let mut b = Board::new();
        for p in 0..2 {
            for i in 0..9 {
                b.cells[p][i] = u16at(2 * (p * 9 + i));
            }
        }
        b.won = [u16at(36), u16at(38)];
        b.closed = u16at(40);
        b.forced = d[42];
        b.turn = d[43];
        b.result = d[44];
        let mut pi = [0u16; 81];
        for (k, x) in pi.iter_mut().enumerate() {
            *x = u16at(51 + 2 * k);
        }
        Record {
            board: b,
            z: d[45] as i8,
            proven: d[46] as i8,
            q: f32::from_le_bytes(d[47..51].try_into().unwrap()),
            pi,
            game: u32::from_le_bytes(d[213..217].try_into().unwrap()),
            ply: d[217],
        }
    }
}

pub fn load_dir(dir: &str, prefix: &str) -> Vec<Record> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let d = std::fs::read(&f).unwrap();
        let n = d.len() / REC; // ignore a partial trailing record
        for i in 0..n {
            out.push(Record::read(&d[i * REC..(i + 1) * REC]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut b = Board::new();
        b.play(40);
        b.play(37);
        let mut pi = [0u16; 81];
        pi[5] = 1234;
        let r = Record { board: b, z: -1, proven: 1, q: 0.25, pi, game: 77, ply: 2 };
        let mut v = Vec::new();
        r.write(&mut v);
        assert_eq!(v.len(), REC);
        let s = Record::read(&v);
        assert_eq!(s.board, b);
        assert_eq!((s.z, s.proven, s.q, s.pi[5], s.game, s.ply), (-1, 1, 0.25, 1234, 77, 2));
    }
}
