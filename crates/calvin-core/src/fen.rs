// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Positions as text, in Forsyth-Edwards Notation (FEN).
//!
//! This text comes from outside the program, so anything at all may be in it.

#![deny(clippy::indexing_slicing)]

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::bitboard::Bitboard;
use crate::castling::{CastlingRights, CastlingSide, home_rank};
use crate::piece::{Colour, Piece, PieceKind};
use crate::position::Position;
use crate::square::{File, Rank, Square};

/// Why a position's text was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenError {
    /// There are not between four and six fields.
    FieldCount,
    /// The board is not eight ranks of eight squares, or has an unknown piece.
    Board,
    /// A side does not have exactly one king.
    KingCount,
    /// A side has more pieces than a game can give it.
    TooManyPieces,
    /// A pawn stands on the first or last rank.
    PawnRank,
    /// The side to move is not `w` or `b`.
    SideToMove,
    /// The castling field is malformed, or the king or rook has moved.
    Castling,
    /// The en passant field is malformed, or no pawn has just passed there.
    EnPassant,
    /// A move counter is not a number in range.
    Counter,
    /// The side that has just moved left its king in check.
    KingCanBeTaken,
}

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FieldCount => "expected four to six fields",
            Self::Board => "expected eight ranks of eight squares",
            Self::KingCount => "each side needs exactly one king",
            Self::TooManyPieces => "a side has more pieces than a game can give it",
            Self::PawnRank => "a pawn is on the first or last rank",
            Self::SideToMove => "the side to move must be w or b",
            Self::Castling => "the castling rights do not fit the board",
            Self::EnPassant => "the en passant square does not fit the board",
            Self::Counter => "a move counter is not a number in range",
            Self::KingCanBeTaken => "the side that just moved is in check",
        })
    }
}

impl Error for FenError {}

impl FromStr for Position {
    type Err = FenError;

    /// Reads a position. The two move counters may be left out.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut fields = text.split_ascii_whitespace();
        let mut required = || fields.next().ok_or(FenError::FieldCount);
        let (board, side, castling, en_passant) =
            (required()?, required()?, required()?, required()?);
        let (halfmove_clock, move_number) = (fields.next(), fields.next());
        if fields.next().is_some() {
            return Err(FenError::FieldCount);
        }

        let mut position = parse_board(board)?;
        position.side = match side {
            "w" => Colour::White,
            "b" => Colour::Black,
            _ => return Err(FenError::SideToMove),
        };
        position.castling = parse_castling(castling, &position)?;
        position.halfmove_clock = parse_counter(halfmove_clock, 0)?;
        position.move_number = parse_counter(move_number, 1)?.max(1);

        let them = position.side.opponent();
        let attackers = position.attackers(position.king(them), position.side, position.occupied());
        if !attackers.is_empty() {
            return Err(FenError::KingCanBeTaken);
        }
        let en_passant = parse_en_passant(en_passant, &position)?;
        position.set_en_passant(en_passant);
        position.key = position.computed_key();
        Ok(position)
    }
}

fn parse_board(text: &str) -> Result<Position, FenError> {
    let mut pieces = Vec::with_capacity(32);
    let mut ranks = text.split('/');
    for rank in Rank::ALL.into_iter().rev() {
        let mut files = File::ALL.into_iter();
        for letter in ranks.next().ok_or(FenError::Board)?.chars() {
            if let Some(empty @ 1..=8) = letter.to_digit(10) {
                for _ in 0..empty {
                    files.next().ok_or(FenError::Board)?;
                }
            } else {
                let piece = Piece::from_char(letter).ok_or(FenError::Board)?;
                let file = files.next().ok_or(FenError::Board)?;
                pieces.push((piece, Square::new(file, rank)));
            }
        }
        if files.next().is_some() {
            return Err(FenError::Board);
        }
    }
    if ranks.next().is_some() {
        return Err(FenError::Board);
    }

    let find_king = |colour| {
        let mut kings = pieces
            .iter()
            .filter(|(piece, _)| piece.colour == colour && piece.kind == PieceKind::King);
        match (kings.next(), kings.next()) {
            (Some(&(_, square)), None) => Ok(square),
            _ => Err(FenError::KingCount),
        }
    };
    let mut position = Position::empty(find_king(Colour::White)?, find_king(Colour::Black)?);
    for (piece, square) in pieces {
        position.put(piece, square);
    }
    check_material(&position)?;
    Ok(position)
}

/// Checks that a game could have led to these numbers of pieces.
fn check_material(position: &Position) -> Result<(), FenError> {
    let ends = Bitboard::from_rank(Rank::One) | Bitboard::from_rank(Rank::Eight);
    for colour in Colour::ALL {
        let pawns = position.pieces(colour, PieceKind::Pawn);
        if !(pawns & ends).is_empty() {
            return Err(FenError::PawnRank);
        }
        // Every piece beyond the starting set was once a pawn.
        let promoted: u32 = [
            (PieceKind::Knight, 2),
            (PieceKind::Bishop, 2),
            (PieceKind::Rook, 2),
            (PieceKind::Queen, 1),
        ]
        .into_iter()
        .map(|(kind, start)| position.pieces(colour, kind).count().saturating_sub(start))
        .sum();
        if pawns.count() + promoted > 8 {
            return Err(FenError::TooManyPieces);
        }
    }
    Ok(())
}

fn parse_castling(text: &str, position: &Position) -> Result<CastlingRights, FenError> {
    if text == "-" {
        return Ok(CastlingRights::NONE);
    }
    let mut rights = CastlingRights::NONE;
    for letter in text.chars() {
        let colour = if letter.is_ascii_uppercase() {
            Colour::White
        } else {
            Colour::Black
        };
        let king = position.king(colour);
        let (side, file) = match letter.to_ascii_lowercase() {
            'k' => (CastlingSide::King, None),
            'q' => (CastlingSide::Queen, None),
            letter => {
                let file = File::from_char(letter).ok_or(FenError::Castling)?;
                let side = if file as u8 > king.file() as u8 {
                    CastlingSide::King
                } else {
                    CastlingSide::Queen
                };
                (side, Some(file))
            }
        };
        let file = file.or_else(|| outermost_rook(position, colour, side));
        let file = file.ok_or(FenError::Castling)?;
        let rook = Square::new(file, home_rank(colour));
        let at_home = king.rank() == home_rank(colour)
            && position.pieces(colour, PieceKind::Rook).contains(rook);
        if !at_home || rights.has(colour, side) {
            return Err(FenError::Castling);
        }
        rights = rights.with(colour, side, file);
    }
    Ok(rights)
}

/// The rook that `K` or `Q` means: of those between the king and the edge of
/// the board on that side, the one nearest to the edge.
fn outermost_rook(position: &Position, colour: Colour, side: CastlingSide) -> Option<File> {
    let king = position.king(colour).file() as u8;
    let rooks = position.pieces(colour, PieceKind::Rook);
    let has_rook = |file: &File| rooks.contains(Square::new(*file, home_rank(colour)));
    let mut files = File::ALL.into_iter();
    match side {
        CastlingSide::King => files.rfind(has_rook).filter(|&file| file as u8 > king),
        CastlingSide::Queen => files.find(has_rook).filter(|&file| (file as u8) < king),
    }
}

/// Writes the rights as `KQkq`, or in Chess960 with the rook's file where
/// another rook of that side stands nearer to the edge.
fn write_castling(position: &Position, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if position.castling() == CastlingRights::NONE {
        return f.write_str("-");
    }
    for (colour, side) in CastlingRights::ALL {
        let Some(rook) = position.castling().rook(colour, side) else {
            continue;
        };
        let letter = match side {
            _ if outermost_rook(position, colour, side) != Some(rook.file()) => {
                rook.file().to_char()
            }
            CastlingSide::King => 'k',
            CastlingSide::Queen => 'q',
        };
        let letter = match colour {
            Colour::White => letter.to_ascii_uppercase(),
            Colour::Black => letter,
        };
        write!(f, "{letter}")?;
    }
    Ok(())
}

fn parse_en_passant(text: &str, position: &Position) -> Result<Option<Square>, FenError> {
    if text == "-" {
        return Ok(None);
    }
    let target: Square = text.parse().map_err(|_| FenError::EnPassant)?;
    let (target_rank, origin_rank, pawn_rank) = match position.side {
        Colour::White => (Rank::Six, Rank::Seven, Rank::Five),
        Colour::Black => (Rank::Three, Rank::Two, Rank::Four),
    };
    let pawn = Piece {
        colour: position.side.opponent(),
        kind: PieceKind::Pawn,
    };
    let on = |rank| position.piece_on(Square::new(target.file(), rank));
    let fits = target.rank() == target_rank
        && on(target_rank).is_none()
        && on(origin_rank).is_none()
        && on(pawn_rank) == Some(pawn);
    if fits {
        Ok(Some(target))
    } else {
        Err(FenError::EnPassant)
    }
}

fn parse_counter(text: Option<&str>, default: u16) -> Result<u16, FenError> {
    text.map_or(Ok(default), |digits| {
        digits.parse().map_err(|_| FenError::Counter)
    })
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for rank in Rank::ALL.into_iter().rev() {
            let mut empty = 0;
            for file in File::ALL {
                if let Some(piece) = self.piece_on(Square::new(file, rank)) {
                    if empty > 0 {
                        write!(f, "{empty}")?;
                        empty = 0;
                    }
                    write!(f, "{piece}")?;
                } else {
                    empty += 1;
                }
            }
            if empty > 0 {
                write!(f, "{empty}")?;
            }
            if rank != Rank::One {
                f.write_str("/")?;
            }
        }
        let side = match self.side_to_move() {
            Colour::White => 'w',
            Colour::Black => 'b',
        };
        write!(f, " {side} ")?;
        write_castling(self, f)?;
        match self.en_passant() {
            Some(square) => write!(f, " {square}")?,
            None => f.write_str(" -")?,
        }
        write!(f, " {} {}", self.halfmove_clock(), self.move_number())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn text_round_trips_through_random_games() {
        let mut rng = Rng::new(5);
        for _ in 0..40 {
            let mut position = Position::start();
            for _ in 0..200 {
                let text = position.to_string();
                assert_eq!(text.parse::<Position>().as_ref(), Ok(&position), "{text}");
                let moves = position.legal_moves();
                let Some(&mv) = rng.choose(&moves) else {
                    break;
                };
                position.make(mv);
            }
        }
    }

    #[test]
    fn counters_may_be_left_out() {
        let position: Position = "4k3/8/8/8/8/8/8/4K3 w - -".parse().unwrap();
        assert_eq!(position.to_string(), "4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    }

    #[test]
    fn chess960_rights_are_read_both_ways() {
        // By the rooks' files, or as the outermost rook on each side.
        for (text, written) in [
            ("bqnb1rkr/8/8/8/8/8/8/BQ1BNRKR w HFhf - 2 9", "KQkq"),
            ("4k3/8/8/8/8/8/8/1R1RK1RR w GB - 0 1", "GQ"),
            ("4k3/8/8/8/8/8/8/1R1RK1RR w KD - 0 1", "KD"),
            ("rnbqkbnr/8/8/8/8/8/8/RNBQKBNR w HAha - 0 1", "KQkq"),
        ] {
            let position: Position = text.parse().unwrap();
            let again = position.to_string();
            assert_eq!(again.split(' ').nth(2), Some(written), "{text}");
            assert_eq!(again.parse(), Ok(position));
        }
    }

    #[test]
    fn unusable_en_passant_square_is_dropped() {
        let text = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        let position: Position = text.parse().unwrap();
        assert_eq!(position.en_passant(), None);
    }

    #[test]
    fn bad_positions_are_refused() {
        for (text, error) in [
            ("", FenError::FieldCount),
            ("4k3/8/8/8/8/8/8/4K3 w -", FenError::FieldCount),
            ("4k3/8/8/8/8/8/8/4K3 w - - 0 1 2", FenError::FieldCount),
            ("4k3/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("4k3/8/8/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("4k4/8/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("4k3/7/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("4k3/9/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("4k3/x7/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("4k3/ppppppppp/8/8/8/8/8/4K3 w - - 0 1", FenError::Board),
            ("8/8/8/8/8/8/8/4K3 w - - 0 1", FenError::KingCount),
            ("4k3/8/8/8/8/8/8/3KK3 w - - 0 1", FenError::KingCount),
            ("4k2P/8/8/8/8/8/8/4K3 w - - 0 1", FenError::PawnRank),
            (
                "4k3/8/8/8/8/Q7/PPPPPPPP/3QK3 w - - 0 1",
                FenError::TooManyPieces,
            ),
            ("4k3/8/8/8/8/8/8/4K3 x - - 0 1", FenError::SideToMove),
            ("4k3/8/8/8/8/8/8/4K3 w K - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/8/4K2R w KK - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/8/4K2R w Kx - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/8/4K2R w KH - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/8/4K2R w G - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/8/4K2R w E - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/4K3/7R w K - 0 1", FenError::Castling),
            ("4k3/8/8/8/8/8/8/4K3 w - e6 0 1", FenError::EnPassant),
            ("4k3/8/8/8/8/8/8/4K3 w - e 0 1", FenError::EnPassant),
            ("4k3/8/8/8/8/8/8/4K3 w - - -1 1", FenError::Counter),
            ("4k3/8/8/8/8/8/8/4K3 w - - 0 99999", FenError::Counter),
            ("4k3/8/8/8/8/8/8/4RK2 w - - 0 1", FenError::KingCanBeTaken),
        ] {
            assert_eq!(text.parse::<Position>(), Err(error), "{text}");
            assert!(error.to_string().len() > 10);
        }
    }
}
