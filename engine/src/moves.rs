//! Move encoding: a whole chess move packed into 16 bits.
//!
//! ```text
//!  15  14  13  12 | 11  10   9   8   7   6 |  5   4   3   2   1   0
//! [   flags (4)  ] [       to (6)          ] [       from (6)        ]
//! ```
//!
//! Flags, following the Chess Programming Wiki layout:
//!
//! | value | binary | meaning                    |
//! |-------|--------|----------------------------|
//! |   0   |  0000  | quiet move                 |
//! |   1   |  0001  | double pawn push           |
//! |   2   |  0010  | king-side castle           |
//! |   3   |  0011  | queen-side castle          |
//! |   4   |  0100  | capture                    |
//! |   5   |  0101  | en passant capture         |
//! |  8-11 |  10xx  | promotion to N, B, R, Q    |
//! | 12-15 |  11xx  | promotion + capture        |
//!
//! Bit 2 of the flag (value 4) means "capture", and bit 3 (value 8) means
//! "promotion". For promotions the low 2 bits pick the piece. Each question
//! the search asks a move is then a single AND.

use crate::board::{square_name, Piece};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Move(u16);

// Flag values.
pub const QUIET: u16 = 0;
pub const DOUBLE_PUSH: u16 = 1;
pub const KING_CASTLE: u16 = 2;
pub const QUEEN_CASTLE: u16 = 3;
pub const CAPTURE: u16 = 4;
pub const EP_CAPTURE: u16 = 5;
pub const PROMO: u16 = 8; // add 0..=3 for N, B, R, Q
pub const PROMO_CAPTURE: u16 = 12; // add 0..=3 for N, B, R, Q

const SQ_MASK: u16 = 0b11_1111; // 6 bits

impl Move {
    /// "No move". a1 to a1 is never legal, so all-zero bits can't clash with a real move.
    pub const NULL: Move = Move(0);

    pub const fn new(from: u8, to: u8, flags: u16) -> Move {
        Move((from as u16) | ((to as u16) << 6) | (flags << 12))
    }

    /// Promotion move. `capture` picks between the 10xx and 11xx flag groups.
    pub fn new_promotion(from: u8, to: u8, piece: Piece, capture: bool) -> Move {
        let offset = match piece {
            Piece::Knight => 0,
            Piece::Bishop => 1,
            Piece::Rook => 2,
            Piece::Queen => 3,
            _ => panic!("cannot promote to {piece:?}"),
        };
        let base = if capture { PROMO_CAPTURE } else { PROMO };
        Move::new(from, to, base + offset)
    }

    pub const fn from(self) -> u8 {
        (self.0 & SQ_MASK) as u8
    }

    pub const fn to(self) -> u8 {
        ((self.0 >> 6) & SQ_MASK) as u8
    }

    pub const fn flags(self) -> u16 {
        self.0 >> 12
    }

    pub const fn is_capture(self) -> bool {
        self.flags() & CAPTURE != 0
    }

    pub const fn is_promotion(self) -> bool {
        self.flags() & PROMO != 0
    }

    pub const fn is_en_passant(self) -> bool {
        self.flags() == EP_CAPTURE
    }

    pub const fn is_double_push(self) -> bool {
        self.flags() == DOUBLE_PUSH
    }

    pub const fn is_castle(self) -> bool {
        self.flags() == KING_CASTLE || self.flags() == QUEEN_CASTLE
    }

    pub fn promotion_piece(self) -> Option<Piece> {
        if !self.is_promotion() {
            return None;
        }
        Some(match self.flags() & 0b11 {
            0 => Piece::Knight,
            1 => Piece::Bishop,
            2 => Piece::Rook,
            _ => Piece::Queen,
        })
    }

    /// UCI long algebraic notation: "e2e4", "e7e8q", "e1g1" (castling is the king's move).
    pub fn to_uci(self) -> String {
        let mut s = format!("{}{}", square_name(self.from()), square_name(self.to()));
        if let Some(p) = self.promotion_piece() {
            s.push(p.to_char(crate::board::Color::Black)); // lowercase letter
        }
        s
    }
}

/// `println!("{mv}")` prints "e2e4".
impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.to_uci())
    }
}

/// `{:?}` shows the flags too, which helps when debugging movegen.
impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Move({} flags={:04b})", self.to_uci(), self.flags())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::parse_square;

    fn sq(s: &str) -> u8 {
        parse_square(s).unwrap()
    }

    #[test]
    fn fits_in_two_bytes() {
        assert_eq!(std::mem::size_of::<Move>(), 2);
    }

    #[test]
    fn packs_and_unpacks_every_square_pair() {
        for from in 0..64 {
            for to in 0..64 {
                for flags in 0..16 {
                    let m = Move::new(from, to, flags);
                    assert_eq!((m.from(), m.to(), m.flags()), (from, to, flags));
                }
            }
        }
    }

    #[test]
    fn exact_bits() {
        // e2 = 12 = 001100, e4 = 28 = 011100, flags = 0001 (double push)
        let m = Move::new(sq("e2"), sq("e4"), DOUBLE_PUSH);
        assert_eq!(m.0, 0b0001_011100_001100);
    }

    #[test]
    fn flag_queries() {
        let quiet = Move::new(sq("g1"), sq("f3"), QUIET);
        assert!(!quiet.is_capture() && !quiet.is_promotion() && !quiet.is_castle());

        let ep = Move::new(sq("e5"), sq("d6"), EP_CAPTURE);
        assert!(ep.is_capture() && ep.is_en_passant());

        let castle = Move::new(sq("e1"), sq("g1"), KING_CASTLE);
        assert!(castle.is_castle() && !castle.is_capture());

        let promo_cap = Move::new_promotion(sq("b7"), sq("a8"), Piece::Rook, true);
        assert!(promo_cap.is_capture() && promo_cap.is_promotion());
        assert_eq!(promo_cap.promotion_piece(), Some(Piece::Rook));
    }

    #[test]
    fn uci_strings() {
        assert_eq!(Move::new(sq("e2"), sq("e4"), DOUBLE_PUSH).to_uci(), "e2e4");
        assert_eq!(Move::new(sq("e1"), sq("g1"), KING_CASTLE).to_uci(), "e1g1");
        for (piece, ch) in [(Piece::Knight, 'n'), (Piece::Bishop, 'b'), (Piece::Rook, 'r'), (Piece::Queen, 'q')] {
            let m = Move::new_promotion(sq("e7"), sq("e8"), piece, false);
            assert_eq!(m.to_uci(), format!("e7e8{ch}"));
        }
    }
}
