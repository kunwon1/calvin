// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Who comes out ahead if both sides keep capturing on one square.

use calvin_core::{Bitboard, Colour, Move, MoveKind, PieceKind, Position, Rank, Square};

use crate::PIECE_VALUES;

/// The most captures there can be on one square: every piece but one.
const LONGEST: usize = 32;

/// What a move wins or loses in pieces, if both sides then keep capturing on
/// the square it lands on for as long as that pays, always with the least
/// valuable piece that can.
///
/// The unit is that of [`PIECE_VALUES`]. Only the attacks on that one square
/// are looked at, so this is much quicker than searching, and sometimes wrong:
/// it does not see pins, checks, or what the captures do elsewhere.
///
/// The move must be legal in this position. It need not be a capture.
///
/// ```
/// use calvin_core::Position;
/// use calvin_search::{PIECE_VALUES, exchange};
///
/// // The rook can take a pawn, but another pawn protects it.
/// let position: Position = "4k3/8/2p5/3p4/8/8/8/3RK3 w - - 0 1".parse()?;
/// let mv = position.find_move("d1d5".parse()?).ok_or("no such move")?;
/// let [pawn, _, _, rook, _] = PIECE_VALUES.map(i32::from);
/// assert_eq!(exchange(&position, mv), pawn - rook);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn exchange(position: &Position, mv: Move) -> i32 {
    let square = mv.to();
    let kind_on = |square| position.piece_on(square).map(|piece| piece.kind);
    let mut occupied = position.occupied() & !Bitboard::from_square(mv.from());
    let (taken, promoted) = match mv.kind() {
        MoveKind::Castle(_) => return 0,
        MoveKind::EnPassant => {
            occupied &= !Bitboard::from_square(mv.from().with_file_of(square));
            (Some(PieceKind::Pawn), None)
        }
        MoveKind::Promotion(piece) => (kind_on(square), Some(piece.kind())),
        _ => (kind_on(square), None),
    };
    let moved = kind_on(mv.from()).map_or(0, value);
    // What stands on the square now, and is lost if it is captured.
    let mut standing = promoted.map_or(moved, value);

    // What each capture leaves its side with, if it is the last.
    let mut balances = [0; LONGEST];
    balances[0] = taken.map_or(0, value) + standing - moved;
    let mut count = 1;
    let mut side = position.side_to_move().opponent();
    while count < LONGEST {
        let attackers = position.attackers(square, side, occupied) & occupied;
        let Some((from, kind)) = least_valuable(position, attackers, side) else {
            break;
        };
        occupied &= !Bitboard::from_square(from);
        if kind == PieceKind::King {
            let answers = position.attackers(square, side.opponent(), occupied) & occupied;
            if !answers.is_empty() {
                // The king would step into an attack.
                break;
            }
        }
        balances[count] = standing - balances[count - 1];
        standing = value(kind);
        if kind == PieceKind::Pawn && matches!(square.rank(), Rank::One | Rank::Eight) {
            balances[count] += value(PieceKind::Queen) - standing;
            standing = value(PieceKind::Queen);
        }
        count += 1;
        side = side.opponent();
    }
    // From the last capture back: nobody makes one that does not pay.
    for last in (1..count).rev() {
        balances[last - 1] = -balances[last].max(-balances[last - 1]);
    }
    balances[0]
}

/// What a move takes, and what it adds by promoting, before any reply.
pub(crate) fn gain(position: &Position, mv: Move) -> i32 {
    let taken = position
        .piece_on(mv.to())
        .map_or(0, |piece| value(piece.kind));
    match mv.kind() {
        MoveKind::EnPassant => value(PieceKind::Pawn),
        MoveKind::Promotion(to) => taken + value(to.kind()) - value(PieceKind::Pawn),
        MoveKind::Castle(_) => 0,
        _ => taken,
    }
}

/// What a piece is worth. A king is never lost, so its value never counts.
pub(crate) fn value(kind: PieceKind) -> i32 {
    PIECE_VALUES
        .get(kind as usize)
        .map_or(0, |&value| i32::from(value))
}

/// The cheapest piece among these of one colour.
fn least_valuable(
    position: &Position,
    among: Bitboard,
    colour: Colour,
) -> Option<(Square, PieceKind)> {
    if among.is_empty() {
        return None;
    }
    PieceKind::ALL.into_iter().find_map(|kind| {
        let square = (position.pieces(colour, kind) & among).first()?;
        Some((square, kind))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the move is worth, and pawn, knight, bishop, rook and queen.
    fn judged(position: &str, mv: &str) -> (i32, [i32; 5]) {
        let position: Position = position.parse().unwrap();
        let mv = position.find_move(mv.parse().unwrap()).unwrap();
        (exchange(&position, mv), PIECE_VALUES.map(i32::from))
    }

    #[test]
    fn values_grow_from_pawn_to_queen() {
        assert!(PIECE_VALUES.is_sorted());
    }

    #[test]
    fn a_free_piece_is_won_whole() {
        let (won, [_, knight, ..]) = judged("4k3/8/8/3n4/8/8/8/3RK3 w - - 0 1", "d1d5");
        assert_eq!(won, knight);
    }

    #[test]
    fn nobody_captures_at_a_loss() {
        // The queen could take the rook back, but a pawn protects it.
        let position = "3qk3/8/8/3n4/4P3/8/8/3RK3 w - - 0 1";
        let (won, [_, knight, ..]) = judged(position, "d1d5");
        assert_eq!(won, knight);
    }

    #[test]
    fn pieces_behind_others_join_in() {
        // Two rooks in line against a rook and a pawn's protection.
        let one = judged("3rk3/8/8/3p4/8/8/8/3RK3 w - - 0 1", "d1d5");
        assert_eq!(one.0, one.1[0] - one.1[3]);
        let two = judged("3rk3/8/8/3p4/8/8/3R4/3RK3 w - - 0 1", "d2d5");
        assert_eq!(two.0, two.1[0]);
    }

    #[test]
    fn kings_do_not_step_into_attacks() {
        let alone = judged("8/8/3k4/3p4/8/8/8/3RK3 w - - 0 1", "d1d5");
        assert_eq!(alone.0, alone.1[0] - alone.1[3]);
        let backed = judged("8/8/3k4/3p4/8/1B6/8/3RK3 w - - 0 1", "d1d5");
        assert_eq!(backed.0, backed.1[0]);
    }

    #[test]
    fn promotions_count() {
        let (won, [pawn, .., rook, queen]) = judged("3r2k1/4P3/8/8/8/8/8/4K3 w - - 0 1", "e7d8q");
        assert_eq!(won, rook + queen - pawn);
        // The black pawn takes the rook on the last rank and becomes a queen.
        let (lost, [pawn, .., rook, queen]) = judged("4k3/8/8/8/8/8/4p3/R5K1 w - - 0 1", "a1d1");
        assert_eq!(lost, -(rook + queen - pawn));
    }

    #[test]
    fn en_passant_opens_the_file_behind() {
        // Once both pawns have gone, the rook on d8 sees the pawn on d6.
        let (won, _) = judged("3r2k1/8/8/3pP3/8/8/8/6K1 w - d6 0 1", "e5d6");
        assert_eq!(won, 0);
        let (won, [pawn, ..]) = judged("6k1/8/8/3pP3/8/8/8/6K1 w - d6 0 1", "e5d6");
        assert_eq!(won, pawn);
    }

    #[test]
    fn quiet_moves_may_lose_what_they_move() {
        let (lost, [_, _, bishop, ..]) = judged("4k3/8/2p5/8/8/8/6B1/4K3 w - - 0 1", "g2d5");
        assert_eq!(lost, -bishop);
        assert_eq!(judged("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1g1").0, 0);
    }
}
