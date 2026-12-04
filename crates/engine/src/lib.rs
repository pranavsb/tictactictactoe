//! Ultimate TicTacToe rules.
//!
//! Rule set: your move's cell sends the opponent to the matching small board.
//! If that board is won or full, the opponent may play in any open board.
//!
//! A move is `board * 9 + cell`, both 0..=8, numbered left to right, top to bottom.

pub mod ai;
pub mod nn;

pub(crate) const LINES: [u16; 8] = [0x007, 0x038, 0x1C0, 0x049, 0x092, 0x124, 0x111, 0x054];
pub(crate) const FULL: u16 = 0x1FF;

#[inline]
pub(crate) fn has_line(mask: u16) -> bool {
    LINES.iter().any(|&l| mask & l == l)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    X,
    O,
}

impl Player {
    pub fn other(self) -> Player {
        match self {
            Player::X => Player::O,
            Player::O => Player::X,
        }
    }
    pub(crate) fn idx(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ongoing,
    Win(Player),
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    OutOfRange,
    GameOver,
    WrongBoard,
    CellTaken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    pub(crate) cells: [[u16; 9]; 2],
    pub(crate) won: [u16; 2],
    pub(crate) closed: u16,
    pub(crate) forced: Option<u8>,
    pub(crate) turn: Player,
    pub(crate) outcome: Outcome,
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    pub fn new() -> Self {
        Board { cells: [[0; 9]; 2], won: [0; 2], closed: 0, forced: None, turn: Player::X, outcome: Outcome::Ongoing }
    }

    pub fn turn(&self) -> Player {
        self.turn
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// The small board the next move must go in, or `None` for any open board.
    pub fn forced_board(&self) -> Option<u8> {
        match self.forced {
            Some(b) if self.closed & (1 << b) == 0 => Some(b),
            _ => None,
        }
    }

    pub fn is_legal(&self, mv: u8) -> Result<(), MoveError> {
        if mv >= 81 {
            return Err(MoveError::OutOfRange);
        }
        if self.outcome != Outcome::Ongoing {
            return Err(MoveError::GameOver);
        }
        let (b, c) = (mv / 9, mv % 9);
        let board_ok = match self.forced_board() {
            Some(f) => f == b,
            None => self.closed & (1 << b) == 0,
        };
        if !board_ok {
            return Err(MoveError::WrongBoard);
        }
        if (self.cells[0][b as usize] | self.cells[1][b as usize]) & (1 << c) != 0 {
            return Err(MoveError::CellTaken);
        }
        Ok(())
    }

    /// Checks then applies a move.
    pub fn play(&mut self, mv: u8) -> Result<(), MoveError> {
        self.is_legal(mv)?;
        self.apply(mv);
        Ok(())
    }

    /// Writes every legal move into `out` and returns how many there are.
    pub fn legal_moves(&self, out: &mut [u8; 81]) -> usize {
        if self.outcome != Outcome::Ongoing {
            return 0;
        }
        let boards = match self.forced_board() {
            Some(f) => 1u16 << f,
            None => !self.closed & FULL,
        };
        let mut n = 0;
        let mut bs = boards;
        while bs != 0 {
            let b = bs.trailing_zeros() as usize;
            bs &= bs - 1;
            let mut free = !(self.cells[0][b] | self.cells[1][b]) & FULL;
            while free != 0 {
                out[n] = (b * 9) as u8 + free.trailing_zeros() as u8;
                n += 1;
                free &= free - 1;
            }
        }
        n
    }

    /// Who owns cell `cell` (0..=8) of small board `board`.
    pub fn cell(&self, board: u8, cell: u8) -> Option<Player> {
        let bit = 1u16 << cell;
        if self.cells[0][board as usize] & bit != 0 {
            Some(Player::X)
        } else if self.cells[1][board as usize] & bit != 0 {
            Some(Player::O)
        } else {
            None
        }
    }

    /// State of one small board.
    pub fn small_board(&self, board: u8) -> Outcome {
        let bit = 1u16 << board;
        if self.won[0] & bit != 0 {
            Outcome::Win(Player::X)
        } else if self.won[1] & bit != 0 {
            Outcome::Win(Player::O)
        } else if self.closed & bit != 0 {
            Outcome::Draw
        } else {
            Outcome::Ongoing
        }
    }

    /// Applies a move that is already known to be legal.
    pub(crate) fn apply(&mut self, mv: u8) {
        let (b, c) = ((mv / 9) as usize, mv % 9);
        let p = self.turn.idx();
        self.cells[p][b] |= 1 << c;
        if has_line(self.cells[p][b]) {
            self.won[p] |= 1 << b;
            self.closed |= 1 << b;
            if has_line(self.won[p]) {
                self.outcome = Outcome::Win(self.turn);
            }
        } else if self.cells[0][b] | self.cells[1][b] == FULL {
            self.closed |= 1 << b;
        }
        if self.outcome == Outcome::Ongoing && self.closed == FULL {
            self.outcome = Outcome::Draw;
        }
        self.forced = Some(c);
        self.turn = self.turn.other();
    }

    /// Replays a move list from the start.
    pub fn from_moves(moves: &[u8]) -> Result<Board, (usize, MoveError)> {
        let mut b = Board::new();
        for (i, &m) in moves.iter().enumerate() {
            b.play(m).map_err(|e| (i, e))?;
        }
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_move_anywhere_then_forced() {
        let mut b = Board::new();
        assert_eq!(b.forced_board(), None);
        b.play(4 * 9 + 2).unwrap(); // board 4, cell 2
        assert_eq!(b.forced_board(), Some(2));
        assert_eq!(b.play(5 * 9).unwrap_err(), MoveError::WrongBoard);
        b.play(2 * 9 + 4).unwrap();
        assert_eq!(b.turn(), Player::X);
    }

    #[test]
    fn cell_taken_rejected() {
        let mut b = Board::new();
        b.play(0).unwrap(); // X board 0 cell 0 -> O to board 0
        assert_eq!(b.play(0).unwrap_err(), MoveError::CellTaken);
    }

    #[test]
    fn sent_to_won_board_plays_anywhere() {
        let mut b = Board::new();
        b.play(0 * 9 + 0).unwrap(); // X b0c0 -> O must play board 0
        b.play(0 * 9 + 3).unwrap(); // O b0c3 -> X to board 3
        b.play(3 * 9 + 0).unwrap(); // X b3c0 -> O to board 0
        b.play(0 * 9 + 4).unwrap(); // O b0c4 -> X to board 4
        b.play(4 * 9 + 0).unwrap(); // X b4c0 -> O to board 0
        b.play(0 * 9 + 5).unwrap(); // O b0c5: O wins board 0 (3,4,5) -> X to board 5
        b.play(5 * 9 + 0).unwrap(); // X b5c0 -> O sent to board 0, which is won
        assert_eq!(b.forced_board(), None);
        assert_eq!(b.play(0 * 9 + 8).unwrap_err(), MoveError::WrongBoard); // won board is closed
        b.play(7 * 9 + 7).unwrap(); // any open board is fine
    }

    #[test]
    fn small_board_win_is_recorded() {
        let mut b = Board::new();
        // O ends with cells 6, 7, 8 of board 0.
        let script = [(0, 0), (0, 8), (8, 0), (0, 7), (7, 0), (0, 6)];
        for (bd, c) in script {
            b.play(bd * 9 + c).unwrap();
        }
        assert_eq!(b.won[Player::O.idx()] & 1, 1);
        assert_eq!(b.outcome(), Outcome::Ongoing);
    }

    #[test]
    fn replay_reports_bad_index() {
        let err = Board::from_moves(&[0, 0]).unwrap_err();
        assert_eq!(err, (1, MoveError::CellTaken));
    }

    #[test]
    fn random_games_always_end() {
        let mut seed = 12345u64;
        for _ in 0..2000 {
            let mut b = Board::new();
            let mut n = 0;
            while b.outcome() == Outcome::Ongoing {
                let legal: Vec<u8> = (0..81).filter(|&m| b.is_legal(m).is_ok()).collect();
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                b.play(legal[(seed % legal.len() as u64) as usize]).unwrap();
                n += 1;
                assert!(n <= 81);
            }
        }
    }
}
