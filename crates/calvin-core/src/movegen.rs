// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Generation of legal moves.
//!
//! Only legal moves are produced, so nothing has to be played and taken back
//! to find out whether it was allowed. Two facts make that possible: which
//! pieces give check, and which of the mover's pieces are pinned to their king.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::castling::CastlingSide;
use crate::moves::{Move, MoveKind, MoveList};
use crate::piece::{Colour, PieceKind, PromotionPiece};
use crate::position::Position;
use crate::square::{Rank, Square};

impl Position {
    /// Every legal move. Empty means checkmate or stalemate.
    #[must_use]
    pub fn legal_moves(&self) -> MoveList {
        // Filled in where it is, because copying a list takes time.
        let mut moves = MoveList::new();
        let mut generator = Generator::new(self, &mut moves);
        generator.king_moves();
        // Against two checks at once, only the king can help.
        if !generator.checkers.has_several() {
            generator.piece_moves();
            generator.pawn_moves();
            generator.en_passant();
            if generator.checkers.is_empty() {
                generator.castling();
            }
        }
        moves
    }

    /// Every legal capture and promotion, in the order `legal_moves` has them.
    /// Empty says nothing about checkmate or stalemate.
    #[must_use]
    pub fn legal_captures(&self) -> MoveList {
        let mut moves = MoveList::new();
        let mut generator = Generator::new(self, &mut moves);
        generator.wanted = self.pieces_of(self.side_to_move().opponent());
        generator.king_moves();
        if !generator.checkers.has_several() {
            generator.piece_moves();
            generator.pawn_moves();
            generator.en_passant();
        }
        moves
    }

    /// The pieces of the side to move that stand alone between their king and
    /// an enemy slider.
    fn pinned(&self) -> Bitboard {
        let us = self.side_to_move();
        let them = us.opponent();
        let king = self.king(us);
        let queens = self.pieces(them, PieceKind::Queen);
        let diagonal = self.pieces(them, PieceKind::Bishop) | queens;
        let straight = self.pieces(them, PieceKind::Rook) | queens;
        let snipers = attacks::bishop(king, Bitboard::EMPTY) & diagonal
            | attacks::rook(king, Bitboard::EMPTY) & straight;
        snipers
            .into_iter()
            .map(|sniper| attacks::between(king, sniper) & self.occupied())
            .filter(|blockers| !blockers.has_several())
            .fold(Bitboard::EMPTY, |pinned, blocker| pinned | blocker)
            & self.pieces_of(us)
    }
}

struct Generator<'a> {
    position: &'a Position,
    us: Colour,
    king: Square,
    occupied: Bitboard,
    checkers: Bitboard,
    pinned: Bitboard,
    /// Where a piece other than the king may arrive: anywhere not held by its
    /// own side, or when in check, only where it stops the check.
    targets: Bitboard,
    /// Where moves are asked for: everywhere, or only onto enemy pieces.
    /// Promotions are always asked for.
    wanted: Bitboard,
    moves: &'a mut MoveList,
}

impl<'a> Generator<'a> {
    fn new(position: &'a Position, moves: &'a mut MoveList) -> Self {
        let us = position.side_to_move();
        let king = position.king(us);
        let checkers = position.checkers();
        let stops_check = match checkers.first() {
            None => Bitboard::FULL,
            Some(checker) => attacks::between(king, checker) | checker.into(),
        };
        Self {
            position,
            us,
            king,
            occupied: position.occupied(),
            checkers,
            pinned: position.pinned(),
            targets: stops_check & !position.pieces_of(us),
            wanted: Bitboard::FULL,
            moves,
        }
    }

    /// Where the piece on `from` may arrive without exposing its king.
    fn targets_from(&self, from: Square) -> Bitboard {
        if self.pinned.contains(from) {
            self.targets & attacks::line(self.king, from)
        } else {
            self.targets
        }
    }

    /// Adds a move to each target, as a capture where there is a piece.
    fn add(&mut self, from: Square, targets: Bitboard) {
        for to in targets & self.wanted {
            let kind = if self.occupied.contains(to) {
                MoveKind::Capture
            } else {
                MoveKind::Quiet
            };
            self.moves.push(Move::new(from, to, kind));
        }
    }

    fn king_moves(&mut self) {
        // The king does not shelter squares behind it from a slider.
        let without_king = self.occupied ^ self.king.into();
        let near = attacks::king(self.king) & self.wanted;
        let safe = (near & !self.position.pieces_of(self.us))
            .into_iter()
            .filter(|&to| !self.attacked(to, without_king))
            .collect();
        self.add(self.king, safe);
    }

    fn attacked(&self, square: Square, occupied: Bitboard) -> bool {
        !self
            .position
            .attackers(square, self.us.opponent(), occupied)
            .is_empty()
    }

    fn piece_moves(&mut self) {
        // A pinned knight can never stay on the line of its pin.
        for from in self.position.pieces(self.us, PieceKind::Knight) & !self.pinned {
            self.add(from, attacks::knight(from) & self.targets);
        }
        let queens = self.position.pieces(self.us, PieceKind::Queen);
        for from in self.position.pieces(self.us, PieceKind::Bishop) | queens {
            let reach = attacks::bishop(from, self.occupied);
            self.add(from, reach & self.targets_from(from));
        }
        for from in self.position.pieces(self.us, PieceKind::Rook) | queens {
            let reach = attacks::rook(from, self.occupied);
            self.add(from, reach & self.targets_from(from));
        }
    }

    fn pawn_moves(&mut self) {
        let enemies = self.position.pieces_of(self.us.opponent());
        let (first_rank, last_rank) = match self.us {
            Colour::White => (Rank::Two, Rank::Eight),
            Colour::Black => (Rank::Seven, Rank::One),
        };
        for from in self.position.pieces(self.us, PieceKind::Pawn) {
            let targets = self.targets_from(from);
            let one = self.pushed(from.into());
            let captures = attacks::pawn(self.us, from) & enemies;
            for to in (one | captures) & targets {
                if to.rank() == last_rank {
                    for piece in PromotionPiece::ALL {
                        self.moves
                            .push(Move::new(from, to, MoveKind::Promotion(piece)));
                    }
                } else {
                    self.add(from, to.into());
                }
            }
            if from.rank() == first_rank {
                for to in self.pushed(one) & targets & self.wanted {
                    self.moves.push(Move::new(from, to, MoveKind::DoublePush));
                }
            }
        }
    }

    /// The empty squares one step ahead of a set of pawns.
    fn pushed(&self, pawns: Bitboard) -> Bitboard {
        let ahead = match self.us {
            Colour::White => pawns.bits() << 8,
            Colour::Black => pawns.bits() >> 8,
        };
        Bitboard::from_bits(ahead) & !self.occupied
    }

    fn en_passant(&mut self) {
        if let Some(to) = self.position.en_passant() {
            for from in self.position.en_passant_capturers(to) {
                if self.position.en_passant_is_legal(from, to) {
                    self.moves.push(Move::new(from, to, MoveKind::EnPassant));
                }
            }
        }
    }

    fn castling(&mut self) {
        for side in CastlingSide::ALL {
            let Some(rook) = self.position.castling().rook(self.us, side) else {
                continue;
            };
            let (king_to, rook_to) = (side.king_to(self.us), side.rook_to(self.us));
            let king_path = attacks::between(self.king, king_to) | king_to.into();
            let rook_path = attacks::between(rook, rook_to) | rook_to.into();
            // King and rook do not stand in each other's way.
            let others = self.occupied & !(Bitboard::from(self.king) | rook.into());
            if !((king_path | rook_path) & others).is_empty() {
                continue;
            }
            // In Chess960 the rook may have shielded the square the king
            // ends up on, so that one is looked at with the move made.
            let after = others | king_to.into() | rook_to.into();
            let over = king_path & !Bitboard::from(king_to);
            if !over
                .into_iter()
                .any(|square| self.attacked(square, self.occupied))
                && !self.attacked(king_to, after)
            {
                let kind = MoveKind::Castle(side);
                self.moves.push(Move::new(self.king, king_to, kind));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(text: &str) -> Vec<String> {
        let position: Position = text.parse().unwrap();
        let mut moves: Vec<String> = position
            .legal_moves()
            .iter()
            .map(ToString::to_string)
            .collect();
        moves.sort();
        moves
    }

    #[test]
    fn checkmate_and_stalemate_have_no_moves() {
        let mate: Position = "R5k1/5ppp/8/8/8/8/8/4K3 b - - 0 1".parse().unwrap();
        assert!(mate.legal_moves().is_empty());
        assert!(mate.in_check());
        let stalemate: Position = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1".parse().unwrap();
        assert!(stalemate.legal_moves().is_empty());
        assert!(!stalemate.in_check());
    }

    #[test]
    fn captures_are_the_captures_among_all_moves_in_random_games() {
        let mut rng = crate::Rng::new(5);
        let (mut promotions, mut in_check) = (0, 0);
        for _ in 0..200 {
            let mut position = Position::start();
            for _ in 0..200 {
                let all = position.legal_moves();
                let is_quiet = |mv: &Move| {
                    matches!(
                        mv.kind(),
                        MoveKind::Quiet | MoveKind::DoublePush | MoveKind::Castle(_)
                    )
                };
                let expected: Vec<Move> = all.iter().copied().filter(|mv| !is_quiet(mv)).collect();
                assert_eq!(position.legal_captures().to_vec(), expected, "{position}");
                let promotes = |mv: &Move| matches!(mv.kind(), MoveKind::Promotion(_));
                promotions += usize::from(expected.iter().any(promotes));
                in_check += usize::from(position.in_check() && !expected.is_empty());
                let Some(&mv) = rng.choose(&all) else {
                    break;
                };
                position.make(mv);
            }
        }
        assert!(promotions > 50 && in_check > 50, "{promotions} {in_check}");
    }

    #[test]
    fn pinned_pieces_stay_on_the_line() {
        // The rook is pinned along the e-file, the knight along the diagonal.
        let moves = moves("4r1k1/8/8/b7/8/2N5/4R3/4K3 w - - 0 1");
        assert!(moves.contains(&"e2e8".to_string()));
        assert!(!moves.contains(&"e2d2".to_string()));
        assert!(!moves.iter().any(|mv| mv.starts_with("c3")));
    }

    #[test]
    fn a_pinned_pawn_cannot_capture_en_passant() {
        // Both pawns stand beside e5, but the one on d5 shields its king.
        let moves = moves("3r2k1/8/8/3PpP2/8/8/8/3K4 w - e6 0 1");
        assert!(moves.contains(&"f5e6".to_string()));
        assert!(!moves.contains(&"d5e6".to_string()));
    }

    #[test]
    fn double_check_allows_only_king_moves() {
        let moves = moves("4r1k1/8/8/8/8/3n4/8/R2QK3 w - - 0 1");
        assert_eq!(moves.len(), 2);
        assert!(moves.iter().all(|mv| mv.starts_with("e1")), "{moves:?}");
    }

    #[test]
    fn castling_needs_a_safe_clear_path() {
        // Nothing in the way: both sides.
        let free = moves("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert!(free.contains(&"e1g1".to_string()) && free.contains(&"e1c1".to_string()));
        // An attack on f1 stops one side; an attack on b1 does not matter.
        let attacked = moves("1r2kr2/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert!(!attacked.contains(&"e1g1".to_string()));
        assert!(attacked.contains(&"e1c1".to_string()));
        // A piece on b1 does.
        let blocked = moves("4k3/8/8/8/8/8/8/RN2K2R w KQ - 0 1");
        assert!(!blocked.contains(&"e1c1".to_string()));
        // Castling out of check is not allowed.
        let checked = moves("4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert!(!checked.contains(&"e1g1".to_string()));
    }

    #[test]
    fn a_rook_that_shields_the_king_cannot_leave_to_castle() {
        // With the rook gone from b1, the queen would attack c1.
        let shielded = "4k3/8/8/8/8/8/8/qRK5 w B - 0 1";
        let castles = |text: &str| {
            let position: Position = text.parse().unwrap();
            let moves = position.legal_moves();
            moves
                .iter()
                .any(|mv| matches!(mv.kind(), MoveKind::Castle(_)))
        };
        assert!(!castles(shielded));
        assert!(castles("q3k3/8/8/8/8/8/8/1RK5 w B - 0 1"));
        // A piece beyond the rook but on its way is in the way.
        assert!(!castles("4k3/8/8/8/8/8/8/1R1N1K2 w B - 0 1"));
        assert!(!castles("4k3/8/8/8/8/8/8/RN1K4 w A - 0 1"));
    }

    #[test]
    fn most_moves_known_in_one_position() {
        // A well-known composed position with 218 legal moves.
        let text = "R6R/3Q4/1Q4Q1/4Q3/2Q4Q/Q4Q2/pp1Q4/kBNN1KB1 w - - 0 1";
        assert_eq!(moves(text).len(), 218);
    }
}
