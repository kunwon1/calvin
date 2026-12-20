// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours and pieces.

use std::fmt;

/// One of the two players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Colour {
    /// The player who moves first.
    White,
    /// The player who moves second.
    Black,
}

impl Colour {
    /// Both colours, White first.
    pub const ALL: [Self; 2] = [Self::White, Self::Black];

    /// The other player.
    #[must_use]
    pub const fn opponent(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }
}

/// A type of piece, without its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PieceKind {
    /// A pawn.
    Pawn,
    /// A knight.
    Knight,
    /// A bishop.
    Bishop,
    /// A rook.
    Rook,
    /// A queen.
    Queen,
    /// A king.
    King,
}

impl PieceKind {
    /// Every type of piece.
    pub const ALL: [Self; 6] = [
        Self::Pawn,
        Self::Knight,
        Self::Bishop,
        Self::Rook,
        Self::Queen,
        Self::King,
    ];

    /// The letter for this piece, in lower case.
    #[must_use]
    pub const fn to_char(self) -> char {
        match self {
            Self::Pawn => 'p',
            Self::Knight => 'n',
            Self::Bishop => 'b',
            Self::Rook => 'r',
            Self::Queen => 'q',
            Self::King => 'k',
        }
    }
}

/// A piece a pawn may become on the last rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PromotionPiece {
    /// Become a knight.
    Knight,
    /// Become a bishop.
    Bishop,
    /// Become a rook.
    Rook,
    /// Become a queen.
    Queen,
}

impl PromotionPiece {
    /// Every choice of promotion.
    pub const ALL: [Self; 4] = [Self::Knight, Self::Bishop, Self::Rook, Self::Queen];

    /// The type of piece the pawn becomes.
    #[must_use]
    pub const fn kind(self) -> PieceKind {
        match self {
            Self::Knight => PieceKind::Knight,
            Self::Bishop => PieceKind::Bishop,
            Self::Rook => PieceKind::Rook,
            Self::Queen => PieceKind::Queen,
        }
    }

    /// The promotion named by a lower-case letter.
    #[must_use]
    pub fn from_char(letter: char) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|piece| piece.kind().to_char() == letter)
    }
}

/// A piece and its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Piece {
    /// Who owns the piece.
    pub colour: Colour,
    /// What type of piece it is.
    pub kind: PieceKind,
}

impl Piece {
    /// The piece named by a letter: upper case for White, lower for Black.
    #[must_use]
    pub fn from_char(letter: char) -> Option<Self> {
        let kind = PieceKind::ALL
            .into_iter()
            .find(|kind| kind.to_char() == letter.to_ascii_lowercase())?;
        let colour = if letter.is_ascii_uppercase() {
            Colour::White
        } else {
            Colour::Black
        };
        Some(Self { colour, kind })
    }
}

impl fmt::Display for Piece {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letter = self.kind.to_char();
        let letter = match self.colour {
            Colour::White => letter.to_ascii_uppercase(),
            Colour::Black => letter,
        };
        write!(f, "{letter}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piece_letters_round_trip() {
        for colour in Colour::ALL {
            for kind in PieceKind::ALL {
                let piece = Piece { colour, kind };
                let text = piece.to_string();
                assert_eq!(text.chars().next().and_then(Piece::from_char), Some(piece));
            }
        }
        assert_eq!(Piece::from_char('x'), None);
    }

    #[test]
    fn promotion_letters() {
        for piece in PromotionPiece::ALL {
            let letter = piece.kind().to_char();
            assert_eq!(PromotionPiece::from_char(letter), Some(piece));
        }
        assert_eq!(PromotionPiece::from_char('k'), None);
        assert_eq!(PromotionPiece::from_char('p'), None);
    }

    #[test]
    fn opponents() {
        assert_eq!(Colour::White.opponent(), Colour::Black);
        assert_eq!(Colour::Black.opponent(), Colour::White);
    }
}
