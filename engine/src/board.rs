//! Board representation: bitboards, FEN parsing, printing.
//!
//! Square indexing: a1 = 0, b1 = 1, ..., h1 = 7, a2 = 8, ..., h8 = 63.
//! So `square = rank * 8 + file`, with rank and file both counted from 0.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    White,
    Black,
}

impl Color {
    /// The other side. `!Color::White == Color::Black`, via the `Not` impl below.
    pub fn flip(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

impl std::ops::Not for Color {
    type Output = Color;
    fn not(self) -> Color {
        self.flip()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Piece {
    pub const ALL: [Piece; 6] = [
        Piece::Pawn,
        Piece::Knight,
        Piece::Bishop,
        Piece::Rook,
        Piece::Queen,
        Piece::King,
    ];

    /// FEN letter: uppercase for White, lowercase for Black.
    pub fn to_char(self, color: Color) -> char {
        let c = match self {
            Piece::Pawn => 'p',
            Piece::Knight => 'n',
            Piece::Bishop => 'b',
            Piece::Rook => 'r',
            Piece::Queen => 'q',
            Piece::King => 'k',
        };
        match color {
            Color::White => c.to_ascii_uppercase(),
            Color::Black => c,
        }
    }

    /// Parse a FEN letter into (color, piece). Returns `None` for anything else.
    pub fn from_char(c: char) -> Option<(Color, Piece)> {
        let color = if c.is_ascii_uppercase() { Color::White } else { Color::Black };
        let piece = match c.to_ascii_lowercase() {
            'p' => Piece::Pawn,
            'n' => Piece::Knight,
            'b' => Piece::Bishop,
            'r' => Piece::Rook,
            'q' => Piece::Queen,
            'k' => Piece::King,
            _ => return None,
        };
        Some((color, piece))
    }
}

// Castling-rights bits.
pub const WK: u8 = 0b0001;
pub const WQ: u8 = 0b0010;
pub const BK: u8 = 0b0100;
pub const BQ: u8 = 0b1000;

/// A bitboard with only `sq` set.
pub const fn bit(sq: u8) -> u64 {
    1u64 << sq
}

/// Iterate over the set squares of a bitboard, lowest first:
/// `for sq in Bits(knights) { ... }`.
pub struct Bits(pub u64);

impl Iterator for Bits {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        if self.0 == 0 {
            return None;
        }
        let sq = self.0.trailing_zeros() as u8; // index of the lowest set bit
        self.0 &= self.0 - 1; // clear the lowest set bit
        Some(sq)
    }
}

pub const RANK_1: u64 = 0xFF;
pub const RANK_8: u64 = 0xFF << 56;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    /// `[color][piece]` bitboards; bit i set = a piece on square i.
    pub pieces: [[u64; 6]; 2],
    pub side: Color,
    pub castling: u8,
    pub ep_square: Option<u8>,
    pub halfmove: u16,
    pub fullmove: u16,
}

/// Everything that can go wrong when parsing a FEN string.
#[derive(Debug, PartialEq, Eq)]
pub enum FenError {
    WrongFieldCount(usize),
    BadBoard(String),
    BadSide(String),
    BadCastling(String),
    BadEnPassant(String),
    BadCounter(String),
}

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            FenError::WrongFieldCount(n) => write!(f, "expected 4-6 FEN fields, got {n}"),
            FenError::BadBoard(s) => write!(f, "bad board field: {s}"),
            FenError::BadSide(s) => write!(f, "bad side to move: {s}"),
            FenError::BadCastling(s) => write!(f, "bad castling field: {s}"),
            FenError::BadEnPassant(s) => write!(f, "bad en passant square: {s}"),
            FenError::BadCounter(s) => write!(f, "bad move counter: {s}"),
        }
    }
}

impl std::error::Error for FenError {}

/// "e4" -> Some(28). Returns `None` for anything that isn't a square.
pub fn parse_square(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return None;
    }
    let (file, rank) = (b[0], b[1]);
    if !(b'a'..=b'h').contains(&file) || !(b'1'..=b'8').contains(&rank) {
        return None;
    }
    Some((rank - b'1') * 8 + (file - b'a'))
}

/// 28 -> "e4".
pub fn square_name(sq: u8) -> String {
    let file = (b'a' + sq % 8) as char;
    let rank = (b'1' + sq / 8) as char;
    format!("{file}{rank}")
}

impl Position {
    pub fn startpos() -> Position {
        Position::from_fen(START_FEN).expect("START_FEN is valid")
    }

    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        // Halfmove/fullmove counters are often omitted (e.g. EPD files); default them.
        if fields.len() < 4 || fields.len() > 6 {
            return Err(FenError::WrongFieldCount(fields.len()));
        }

        let mut pos = Position {
            pieces: [[0; 6]; 2],
            side: Color::White,
            castling: 0,
            ep_square: None,
            halfmove: 0,
            fullmove: 1,
        };

        // 1. Piece placement, from rank 8 down to rank 1.
        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return Err(FenError::BadBoard(fields[0].to_string()));
        }
        for (i, rank_str) in ranks.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file: u8 = 0;
            for c in rank_str.chars() {
                if let Some(d) = c.to_digit(10) {
                    if !(1..=8).contains(&d) {
                        return Err(FenError::BadBoard(fields[0].to_string()));
                    }
                    file += d as u8;
                } else {
                    let (color, piece) = Piece::from_char(c)
                        .ok_or_else(|| FenError::BadBoard(fields[0].to_string()))?;
                    if file >= 8 {
                        return Err(FenError::BadBoard(fields[0].to_string()));
                    }
                    pos.pieces[color as usize][piece as usize] |= 1u64 << (rank * 8 + file);
                    file += 1;
                }
            }
            if file != 8 {
                return Err(FenError::BadBoard(fields[0].to_string()));
            }
        }
        // Pawns can never stand on the first or last rank; movegen relies on this.
        let pawns = pos.bb(Color::White, Piece::Pawn) | pos.bb(Color::Black, Piece::Pawn);
        if pawns & (RANK_1 | RANK_8) != 0 {
            return Err(FenError::BadBoard(fields[0].to_string()));
        }

        // 2. Side to move.
        pos.side = match fields[1] {
            "w" => Color::White,
            "b" => Color::Black,
            s => return Err(FenError::BadSide(s.to_string())),
        };

        // 3. Castling rights.
        if fields[2] != "-" {
            for c in fields[2].chars() {
                pos.castling |= match c {
                    'K' => WK,
                    'Q' => WQ,
                    'k' => BK,
                    'q' => BQ,
                    _ => return Err(FenError::BadCastling(fields[2].to_string())),
                };
            }
        }

        // 4. En passant target square.
        if fields[3] != "-" {
            let sq = parse_square(fields[3])
                .ok_or_else(|| FenError::BadEnPassant(fields[3].to_string()))?;
            pos.ep_square = Some(sq);
        }

        // 5 & 6. Move counters (optional).
        if let Some(s) = fields.get(4) {
            pos.halfmove = s.parse().map_err(|_| FenError::BadCounter(s.to_string()))?;
        }
        if let Some(s) = fields.get(5) {
            pos.fullmove = s.parse().map_err(|_| FenError::BadCounter(s.to_string()))?;
        }

        Ok(pos)
    }

    /// The bitboard for one kind of piece: `pos.bb(Color::White, Piece::Knight)`.
    pub fn bb(&self, color: Color, piece: Piece) -> u64 {
        self.pieces[color as usize][piece as usize]
    }

    /// What's on a square, if anything.
    pub fn piece_at(&self, sq: u8) -> Option<(Color, Piece)> {
        let mask = 1u64 << sq;
        for color in [Color::White, Color::Black] {
            for piece in Piece::ALL {
                if self.pieces[color as usize][piece as usize] & mask != 0 {
                    return Some((color, piece));
                }
            }
        }
        None
    }

    /// All squares occupied by one side.
    pub fn occupied_by(&self, color: Color) -> u64 {
        self.pieces[color as usize].iter().fold(0, |acc, bb| acc | bb)
    }

    /// All occupied squares.
    pub fn occupied(&self) -> u64 {
        self.occupied_by(Color::White) | self.occupied_by(Color::Black)
    }

    pub fn to_fen(&self) -> String {
        let mut s = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.piece_at(rank * 8 + file) {
                    Some((color, piece)) => {
                        if empty > 0 {
                            s.push_str(&empty.to_string());
                            empty = 0;
                        }
                        s.push(piece.to_char(color));
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                s.push_str(&empty.to_string());
            }
            if rank > 0 {
                s.push('/');
            }
        }

        s.push(' ');
        s.push(if self.side == Color::White { 'w' } else { 'b' });

        s.push(' ');
        if self.castling == 0 {
            s.push('-');
        } else {
            for (bit, c) in [(WK, 'K'), (WQ, 'Q'), (BK, 'k'), (BQ, 'q')] {
                if self.castling & bit != 0 {
                    s.push(c);
                }
            }
        }

        s.push(' ');
        match self.ep_square {
            Some(sq) => s.push_str(&square_name(sq)),
            None => s.push('-'),
        }

        s.push_str(&format!(" {} {}", self.halfmove, self.fullmove));
        s
    }
}

/// Pretty-print the board with rank 8 at the top. Lets you write `println!("{pos}")`.
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for rank in (0..8u8).rev() {
            write!(f, "{} ", rank + 1)?;
            for file in 0..8u8 {
                let c = match self.piece_at(rank * 8 + file) {
                    Some((color, piece)) => piece.to_char(color),
                    None => '.',
                };
                write!(f, " {c}")?;
            }
            writeln!(f)?;
        }
        writeln!(f, "\n   a b c d e f g h")?;
        write!(f, "\nFEN: {}", self.to_fen())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    #[test]
    fn startpos_roundtrip() {
        assert_eq!(Position::startpos().to_fen(), START_FEN);
    }

    #[test]
    fn kiwipete_roundtrip() {
        assert_eq!(Position::from_fen(KIWIPETE).unwrap().to_fen(), KIWIPETE);
    }

    #[test]
    fn ep_and_black_to_move_roundtrip() {
        let fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        let pos = Position::from_fen(fen).unwrap();
        assert_eq!(pos.side, Color::Black);
        assert_eq!(pos.ep_square, Some(20)); // e3
        assert_eq!(pos.to_fen(), fen);
    }

    #[test]
    fn startpos_piece_locations() {
        let pos = Position::startpos();
        assert_eq!(pos.piece_at(0), Some((Color::White, Piece::Rook))); // a1
        assert_eq!(pos.piece_at(4), Some((Color::White, Piece::King))); // e1
        assert_eq!(pos.piece_at(59), Some((Color::Black, Piece::Queen))); // d8
        assert_eq!(pos.piece_at(28), None); // e4
        assert_eq!(pos.pieces[Color::White as usize][Piece::Pawn as usize], 0xFF00);
        assert_eq!(pos.occupied().count_ones(), 32);
    }

    #[test]
    fn counters_are_optional() {
        let pos = Position::from_fen("8/8/8/8/8/8/8/K6k w - -").unwrap();
        assert_eq!((pos.halfmove, pos.fullmove), (0, 1));
    }

    #[test]
    fn squares() {
        assert_eq!(parse_square("a1"), Some(0));
        assert_eq!(parse_square("e4"), Some(28));
        assert_eq!(parse_square("h8"), Some(63));
        assert_eq!(parse_square("i1"), None);
        assert_eq!(square_name(28), "e4");
    }

    #[test]
    fn rejects_bad_fens() {
        assert!(Position::from_fen("").is_err());
        assert!(Position::from_fen("8/8/8/8/8/8/8 w - - 0 1").is_err()); // 7 ranks
        assert!(Position::from_fen("9/8/8/8/8/8/8/8 w - - 0 1").is_err());
        assert!(Position::from_fen("ppppppppp/8/8/8/8/8/8/8 w - - 0 1").is_err()); // 9 files
        assert!(Position::from_fen("8/8/8/8/8/8/8/8 x - - 0 1").is_err());
        assert!(Position::from_fen("8/8/8/8/8/8/8/8 w X - 0 1").is_err());
        assert!(Position::from_fen("8/8/8/8/8/8/8/8 w - z9 0 1").is_err());
        assert!(Position::from_fen("P7/8/8/8/8/8/8/K6k w - - 0 1").is_err()); // pawn on rank 8
        assert!(Position::from_fen("8/8/8/8/8/8/8/K5pk w - - 0 1").is_err()); // pawn on rank 1
    }

    #[test]
    fn bits_iterates_set_squares() {
        let squares: Vec<u8> = Bits(bit(0) | bit(28) | bit(63)).collect();
        assert_eq!(squares, vec![0, 28, 63]);
        assert_eq!(Bits(0).count(), 0);
    }
}
