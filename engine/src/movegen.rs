//! Move generation.
//!
//! Day 2: precomputed attack tables for the "leapers" (knight, king, pawn
//! captures), plus pseudo-legal moves for those pieces. "Pseudo-legal" means
//! the moves follow how the pieces move, but may leave our own king in check.
//! Sliding pieces come on Day 3. The king-safety filter and castling come on Day 4.

use crate::board::{bit, Bits, Color, Piece, Position};
use crate::moves::{Move, CAPTURE, DOUBLE_PUSH, EP_CAPTURE, QUIET};

// ---------------------------------------------------------------------------
// Attack tables, built at compile time.
// ---------------------------------------------------------------------------

/// (file step, rank step) for each jump a piece can make.
const KNIGHT_STEPS: [(i8, i8); 8] = [
    (1, 2), (2, 1), (2, -1), (1, -2),
    (-1, -2), (-2, -1), (-2, 1), (-1, 2),
];
const KING_STEPS: [(i8, i8); 8] = [
    (0, 1), (1, 1), (1, 0), (1, -1),
    (0, -1), (-1, -1), (-1, 0), (-1, 1),
];
const WHITE_PAWN_CAPTURE_STEPS: [(i8, i8); 2] = [(-1, 1), (1, 1)];
const BLACK_PAWN_CAPTURE_STEPS: [(i8, i8); 2] = [(-1, -1), (1, -1)];

/// For each of the 64 squares, the bitboard of squares reachable with one of `steps`.
///
/// Working with file and rank separately (not `sq + 17` etc.) is what stops a
/// knight on h1 from "wrapping around" to the a-file: we simply skip any step
/// that lands off the board.
///
/// This is a `const fn` so the compiler runs it at build time. Const fns
/// can't use `for` loops yet, which is why these are `while` loops.
const fn leaper_table(steps: &[(i8, i8)]) -> [u64; 64] {
    let mut table = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        let file = (sq % 8) as i8;
        let rank = (sq / 8) as i8;
        let mut i = 0;
        while i < steps.len() {
            let (df, dr) = steps[i];
            let (f, r) = (file + df, rank + dr);
            if f >= 0 && f < 8 && r >= 0 && r < 8 {
                table[sq] |= 1u64 << (r * 8 + f) as u32;
            }
            i += 1;
        }
        sq += 1;
    }
    table
}

/// `KNIGHT_ATTACKS[sq]` = squares a knight on `sq` attacks.
pub static KNIGHT_ATTACKS: [u64; 64] = leaper_table(&KNIGHT_STEPS);

/// `KING_ATTACKS[sq]` = squares a king on `sq` attacks.
pub static KING_ATTACKS: [u64; 64] = leaper_table(&KING_STEPS);

/// `PAWN_ATTACKS[color][sq]` = squares a pawn of `color` on `sq` attacks (diagonally).
pub static PAWN_ATTACKS: [[u64; 64]; 2] = [
    leaper_table(&WHITE_PAWN_CAPTURE_STEPS),
    leaper_table(&BLACK_PAWN_CAPTURE_STEPS),
];

// ---------------------------------------------------------------------------
// Pseudo-legal move generation.
// ---------------------------------------------------------------------------

/// Append the pseudo-legal moves for the side to move to `moves`.
///
/// Takes `&mut Vec` instead of returning a new `Vec` so search can reuse one
/// buffer and skip an allocation per node.
pub fn generate_pseudo_legal(pos: &Position, moves: &mut Vec<Move>) {
    let us = pos.side;
    let own = pos.occupied_by(us);
    let enemy = pos.occupied_by(!us);
    let empty = !(own | enemy);

    gen_pawn_moves(pos, enemy, empty, moves);

    for from in Bits(pos.bb(us, Piece::Knight)) {
        add_moves(from, KNIGHT_ATTACKS[from as usize] & !own, enemy, moves);
    }
    for from in Bits(pos.bb(us, Piece::King)) {
        add_moves(from, KING_ATTACKS[from as usize] & !own, enemy, moves);
    }
    // TODO Day 3: bishops, rooks, queens. TODO Day 4: castling.
}

/// One move per set square in `targets`, flagged as a capture if an enemy piece is there.
fn add_moves(from: u8, targets: u64, enemy: u64, moves: &mut Vec<Move>) {
    for to in Bits(targets) {
        let flags = if enemy & bit(to) != 0 { CAPTURE } else { QUIET };
        moves.push(Move::new(from, to, flags));
    }
}

fn gen_pawn_moves(pos: &Position, enemy: u64, empty: u64, moves: &mut Vec<Move>) {
    let us = pos.side;
    // White pawns move up the board (+8 squares), Black pawns move down (-8).
    let (forward, start_rank, promo_rank): (i8, u8, u8) = match us {
        Color::White => (8, 1, 7),
        Color::Black => (-8, 6, 0),
    };

    for from in Bits(pos.bb(us, Piece::Pawn)) {
        // Pushes. from_fen rejects pawns on the back ranks, so `one` is always on the board.
        let one = (from as i8 + forward) as u8;
        if empty & bit(one) != 0 {
            add_pawn_move(from, one, false, promo_rank, moves);

            let two = (one as i8 + forward) as u8;
            if from / 8 == start_rank && empty & bit(two) != 0 {
                moves.push(Move::new(from, two, DOUBLE_PUSH));
            }
        }

        // Diagonal captures.
        let attacks = PAWN_ATTACKS[us as usize][from as usize];
        for to in Bits(attacks & enemy) {
            add_pawn_move(from, to, true, promo_rank, moves);
        }

        // En passant: the target square is empty, so it isn't in `enemy`. Check it separately.
        if let Some(ep) = pos.ep_square {
            if attacks & bit(ep) != 0 {
                moves.push(Move::new(from, ep, EP_CAPTURE));
            }
        }
    }
}

/// A pawn move, expanded into four promotions if it reaches the last rank.
fn add_pawn_move(from: u8, to: u8, capture: bool, promo_rank: u8, moves: &mut Vec<Move>) {
    if to / 8 == promo_rank {
        // Queen first: search tries moves in order, and it's almost always best.
        for piece in [Piece::Queen, Piece::Rook, Piece::Bishop, Piece::Knight] {
            moves.push(Move::new_promotion(from, to, piece, capture));
        }
    } else {
        moves.push(Move::new(from, to, if capture { CAPTURE } else { QUIET }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::parse_square;

    fn sq(s: &str) -> u8 {
        parse_square(s).unwrap()
    }

    fn squares(names: &[&str]) -> u64 {
        names.iter().fold(0, |bb, n| bb | bit(sq(n)))
    }

    fn moves_of(fen: &str) -> Vec<String> {
        let mut moves = Vec::new();
        generate_pseudo_legal(&Position::from_fen(fen).unwrap(), &mut moves);
        moves.iter().map(|m| m.to_uci()).collect()
    }

    #[test]
    fn knight_table() {
        assert_eq!(KNIGHT_ATTACKS[sq("a1") as usize], squares(&["b3", "c2"]));
        assert_eq!(KNIGHT_ATTACKS[sq("h1") as usize], squares(&["f2", "g3"])); // no wrap to a-file
        assert_eq!(KNIGHT_ATTACKS[sq("d4") as usize].count_ones(), 8);
        // Known total over all 64 squares.
        assert_eq!(KNIGHT_ATTACKS.iter().map(|b| b.count_ones()).sum::<u32>(), 336);
    }

    #[test]
    fn king_table() {
        assert_eq!(KING_ATTACKS[sq("a1") as usize], squares(&["a2", "b1", "b2"]));
        assert_eq!(KING_ATTACKS[sq("h8") as usize], squares(&["g8", "g7", "h7"]));
        assert_eq!(KING_ATTACKS[sq("e4") as usize].count_ones(), 8);
        assert_eq!(KING_ATTACKS.iter().map(|b| b.count_ones()).sum::<u32>(), 420);
    }

    #[test]
    fn pawn_tables() {
        let (w, b) = (Color::White as usize, Color::Black as usize);
        assert_eq!(PAWN_ATTACKS[w][sq("e4") as usize], squares(&["d5", "f5"]));
        assert_eq!(PAWN_ATTACKS[w][sq("a2") as usize], squares(&["b3"]));
        assert_eq!(PAWN_ATTACKS[b][sq("e4") as usize], squares(&["d3", "f3"]));
        assert_eq!(PAWN_ATTACKS[b][sq("h7") as usize], squares(&["g6"]));
    }

    #[test]
    fn startpos_has_20_moves() {
        // Sliders have no moves at the start, so this already matches perft(1).
        let moves = moves_of(crate::board::START_FEN);
        assert_eq!(moves.len(), 20);
        assert!(moves.contains(&"e2e4".to_string()));
        assert!(moves.contains(&"g1f3".to_string()));
    }

    #[test]
    fn blocked_pawns() {
        // Knight on e3 blocks both pushes; king a1 has 3 moves.
        assert_eq!(moves_of("8/8/8/8/8/4n3/4P3/K6k w - - 0 1").len(), 3);
        // Knight on e4 blocks only the double push.
        let m = moves_of("8/8/8/8/4n3/8/4P3/K6k w - - 0 1");
        assert!(m.contains(&"e2e3".to_string()) && !m.contains(&"e2e4".to_string()));
    }

    #[test]
    fn promotions() {
        // a7-a8: 4 promotions + 3 king moves.
        let m = moves_of("8/P7/8/8/8/8/8/k6K w - - 0 1");
        assert_eq!(m.len(), 7);
        for p in ["a7a8q", "a7a8r", "a7a8b", "a7a8n"] {
            assert!(m.contains(&p.to_string()));
        }
        // Plus capturing on b8: 4 more.
        assert_eq!(moves_of("1n6/P7/8/8/8/8/8/k6K w - - 0 1").len(), 11);
        // Black promotes downward.
        assert_eq!(moves_of("k6K/8/8/8/8/8/p7/8 b - - 0 1").len(), 7);
    }

    #[test]
    fn en_passant() {
        // 1.e4 d5 2.e5 f5: exf6 e.p. is available, but exd6 is not.
        let pos = Position::from_fen("rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3").unwrap();
        let mut moves = Vec::new();
        generate_pseudo_legal(&pos, &mut moves);
        let ep: Vec<&Move> = moves.iter().filter(|m| m.is_en_passant()).collect();
        assert_eq!(ep.len(), 1);
        assert_eq!(ep[0].to_uci(), "e5f6");
        assert!(!moves.iter().any(|m| m.to_uci() == "e5d6"));
    }

    #[test]
    fn captures_are_flagged() {
        // Knight on d4 can take the pawn on e6; it can't land on its own pawn on c2.
        let pos = Position::from_fen("k7/8/4p3/8/3N4/8/2P5/K7 w - - 0 1").unwrap();
        let mut moves = Vec::new();
        generate_pseudo_legal(&pos, &mut moves);
        let nxe6 = moves.iter().find(|m| m.to_uci() == "d4e6").unwrap();
        assert!(nxe6.is_capture());
        assert!(!moves.iter().any(|m| m.to_uci() == "d4c2"));
    }
}
