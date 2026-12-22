// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moves and lists of moves.

use std::error::Error;
use std::fmt;
use std::ops::Deref;
use std::str::FromStr;

use crate::castling::CastlingSide;
use crate::piece::PromotionPiece;
use crate::square::Square;

/// What a move does besides taking a piece from one square to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveKind {
    /// A move to an empty square with no special effect.
    Quiet,
    /// A pawn's first move of two squares.
    DoublePush,
    /// A capture on the destination square.
    Capture,
    /// A pawn captures the pawn that has just passed it.
    EnPassant,
    /// The king castles. The move is the king's.
    Castle(CastlingSide),
    /// A pawn reaches the last rank, capturing or not.
    Promotion(PromotionPiece),
}

/// A move of one piece, meaningful only in the position it was generated for.
///
/// Packed into 16 bits: six for each square, then four for the kind. Lists of
/// moves are made and copied at every position of a search, so their size
/// counts.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move(u16);

impl Move {
    pub(crate) const fn new(from: Square, to: Square, kind: MoveKind) -> Self {
        let kind = match kind {
            MoveKind::Quiet => 0,
            MoveKind::DoublePush => 1,
            MoveKind::Capture => 2,
            MoveKind::EnPassant => 3,
            MoveKind::Castle(CastlingSide::King) => 4,
            MoveKind::Castle(CastlingSide::Queen) => 5,
            MoveKind::Promotion(PromotionPiece::Knight) => 6,
            MoveKind::Promotion(PromotionPiece::Bishop) => 7,
            MoveKind::Promotion(PromotionPiece::Rook) => 8,
            MoveKind::Promotion(PromotionPiece::Queen) => 9,
        };
        Self(from as u16 | (to as u16) << 6 | kind << 12)
    }

    /// The square the piece leaves.
    #[must_use]
    pub const fn from(self) -> Square {
        Square::ALL[(self.0 & 63) as usize]
    }

    /// The square the piece arrives on.
    #[must_use]
    pub const fn to(self) -> Square {
        Square::ALL[(self.0 >> 6 & 63) as usize]
    }

    /// What kind of move this is.
    #[must_use]
    pub const fn kind(self) -> MoveKind {
        match self.0 >> 12 {
            0 => MoveKind::Quiet,
            1 => MoveKind::DoublePush,
            2 => MoveKind::Capture,
            3 => MoveKind::EnPassant,
            4 => MoveKind::Castle(CastlingSide::King),
            5 => MoveKind::Castle(CastlingSide::Queen),
            6 => MoveKind::Promotion(PromotionPiece::Knight),
            7 => MoveKind::Promotion(PromotionPiece::Bishop),
            8 => MoveKind::Promotion(PromotionPiece::Rook),
            _ => MoveKind::Promotion(PromotionPiece::Queen),
        }
    }

    /// The move as a chess program would write it.
    #[must_use]
    pub const fn text(self) -> MoveText {
        MoveText {
            from: self.from(),
            to: self.to(),
            promotion: match self.kind() {
                MoveKind::Promotion(piece) => Some(piece),
                _ => None,
            },
        }
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text().fmt(f)
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self} ({:?})", self.kind())
    }
}

/// A move as UCI writes it, such as `e2e4` or `e7e8q`.
///
/// This is only the text. Whether it names a legal move depends on the
/// position: see [`Position::find_move`](crate::Position::find_move).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MoveText {
    /// The square the piece leaves.
    pub from: Square,
    /// The square the piece arrives on.
    pub to: Square,
    /// What a pawn becomes, if the move is a promotion.
    pub promotion: Option<PromotionPiece>,
}

impl fmt::Display for MoveText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.from, self.to)?;
        match self.promotion {
            Some(piece) => write!(f, "{}", piece.kind().to_char()),
            None => Ok(()),
        }
    }
}

/// The text was not a move in UCI form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseMoveError;

impl fmt::Display for ParseMoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected a move such as e2e4 or e7e8q")
    }
}

impl Error for ParseMoveError {}

impl FromStr for MoveText {
    type Err = ParseMoveError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let square = |start: usize| {
            text.get(start..start + 2)
                .and_then(|name| name.parse().ok())
                .ok_or(ParseMoveError)
        };
        let (from, to) = (square(0)?, square(2)?);
        let mut rest = text.chars().skip(4);
        let promotion = match rest.next() {
            Some(letter) => Some(PromotionPiece::from_char(letter).ok_or(ParseMoveError)?),
            None => None,
        };
        match rest.next() {
            Some(_) => Err(ParseMoveError),
            None => Ok(Self {
                from,
                to,
                promotion,
            }),
        }
    }
}

/// More moves than any position can have.
///
/// Positions are limited to the pieces a game can produce: 8 promoted pawns
/// besides the 8 starting pieces. A queen never has more than 27 moves, a rook
/// 14, a bishop 13, a knight 8 and a king 8 with 2 castling moves, so the
/// limit is 9 * 27 + 2 * 14 + 2 * 13 + 2 * 8 + 10. A pawn never has more than
/// 12, fewer than the queen it could have become.
const CAPACITY: usize = 323;

/// A list of moves, stored without allocating memory.
#[derive(Clone)]
pub struct MoveList {
    moves: [Move; CAPACITY],
    len: usize,
}

impl MoveList {
    pub(crate) const fn new() -> Self {
        Self {
            moves: [Move::new(Square::A1, Square::A1, MoveKind::Quiet); CAPACITY],
            len: 0,
        }
    }

    pub(crate) fn push(&mut self, mv: Move) {
        self.moves[self.len] = mv;
        self.len += 1;
    }
}

impl Deref for MoveList {
    type Target = [Move];

    fn deref(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

impl fmt::Debug for MoveList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.iter().map(ToString::to_string))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips() {
        for text in ["e2e4", "a7a8q", "h2h1n", "e1g1"] {
            let parsed: MoveText = text.parse().unwrap();
            assert_eq!(parsed.to_string(), text);
        }
    }

    #[test]
    fn bad_text_is_rejected() {
        for text in [
            "",
            "e2",
            "e2e",
            "e2e9",
            "e7e8k",
            "e7e8qq",
            "e7e8Q",
            "0000",
            "e2\u{e9}4",
            "\u{1f600}",
        ] {
            assert_eq!(text.parse::<MoveText>(), Err(ParseMoveError), "{text}");
        }
        assert!(ParseMoveError.to_string().contains("e2e4"));
    }

    #[test]
    fn moves_are_small() {
        assert_eq!(size_of::<Move>(), 2);
    }

    #[test]
    fn nothing_is_lost_in_packing() {
        let mut kinds = vec![
            MoveKind::Quiet,
            MoveKind::DoublePush,
            MoveKind::Capture,
            MoveKind::EnPassant,
        ];
        kinds.extend(CastlingSide::ALL.map(MoveKind::Castle));
        kinds.extend(PromotionPiece::ALL.map(MoveKind::Promotion));
        for from in Square::ALL {
            for to in Square::ALL {
                for &kind in &kinds {
                    let mv = Move::new(from, to, kind);
                    assert_eq!((mv.from(), mv.to(), mv.kind()), (from, to, kind));
                }
            }
        }
        let mv = Move::new(Square::E1, Square::G1, kinds[4]);
        assert_eq!(format!("{mv:?}"), "e1g1 (Castle(King))");
    }

    #[test]
    fn list_shows_its_moves() {
        let mut list = MoveList::new();
        assert!(list.is_empty());
        list.push(Move::new(Square::E2, Square::E4, MoveKind::DoublePush));
        assert_eq!(format!("{list:?}"), "[\"e2e4\"]");
    }
}
