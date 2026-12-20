// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Castling rights.

use std::fmt;

use crate::bitboard::Bitboard;
use crate::piece::Colour;
use crate::square::Square;

/// Which rook the king castles with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CastlingSide {
    /// Towards the h-file.
    King,
    /// Towards the a-file.
    Queen,
}

impl CastlingSide {
    /// Both sides, king's side first.
    pub const ALL: [Self; 2] = [Self::King, Self::Queen];

    /// The squares involved when `colour` castles on this side.
    pub(crate) const fn path(self, colour: Colour) -> CastlingPath {
        match (colour, self) {
            (Colour::White, Self::King) => CastlingPath {
                king_from: Square::E1,
                king_over: Square::F1,
                king_to: Square::G1,
                rook_from: Square::H1,
            },
            (Colour::White, Self::Queen) => CastlingPath {
                king_from: Square::E1,
                king_over: Square::D1,
                king_to: Square::C1,
                rook_from: Square::A1,
            },
            (Colour::Black, Self::King) => CastlingPath {
                king_from: Square::E8,
                king_over: Square::F8,
                king_to: Square::G8,
                rook_from: Square::H8,
            },
            (Colour::Black, Self::Queen) => CastlingPath {
                king_from: Square::E8,
                king_over: Square::D8,
                king_to: Square::C8,
                rook_from: Square::A8,
            },
        }
    }
}

/// The squares involved in one castling move.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CastlingPath {
    /// Where the king starts.
    pub(crate) king_from: Square,
    /// The square the king passes over, where the rook ends up.
    pub(crate) king_over: Square,
    /// Where the king ends up.
    pub(crate) king_to: Square,
    /// Where the rook starts.
    pub(crate) rook_from: Square,
}

/// The castling moves the players have not yet lost the right to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct CastlingRights(u8);

impl CastlingRights {
    /// No castling by either player.
    pub const NONE: Self = Self(0);

    const ALL: [(Colour, CastlingSide, char); 4] = [
        (Colour::White, CastlingSide::King, 'K'),
        (Colour::White, CastlingSide::Queen, 'Q'),
        (Colour::Black, CastlingSide::King, 'k'),
        (Colour::Black, CastlingSide::Queen, 'q'),
    ];

    const fn flag(colour: Colour, side: CastlingSide) -> u8 {
        1 << (colour as u8 * 2 + side as u8)
    }

    /// Whether `colour` still has the right to castle on `side`.
    #[must_use]
    pub const fn has(self, colour: Colour, side: CastlingSide) -> bool {
        self.0 & Self::flag(colour, side) != 0
    }

    /// These rights with one more added.
    #[must_use]
    pub const fn with(self, colour: Colour, side: CastlingSide) -> Self {
        Self(self.0 | Self::flag(colour, side))
    }

    /// What is left of these rights after a move between two squares.
    ///
    /// A right is lost when anything leaves or arrives on the home square of
    /// the king or the rook it needs.
    pub(crate) fn after_move(self, from: Square, to: Square) -> Self {
        let touched = Bitboard::from(from) | to.into();
        Self::ALL
            .into_iter()
            .fold(self, |rights, (colour, side, _)| {
                let path = side.path(colour);
                if touched.contains(path.king_from) || touched.contains(path.rook_from) {
                    Self(rights.0 & !Self::flag(colour, side))
                } else {
                    rights
                }
            })
    }

    /// A number from 0 to 15, different for each set of rights.
    pub(crate) const fn index(self) -> usize {
        (self.0 & 0xF) as usize
    }

    /// The right named by one letter of a position's text form.
    pub(crate) fn from_char(letter: char) -> Option<(Colour, CastlingSide)> {
        Self::ALL
            .into_iter()
            .find(|&(_, _, name)| name == letter)
            .map(|(colour, side, _)| (colour, side))
    }
}

impl fmt::Display for CastlingRights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::NONE {
            return f.write_str("-");
        }
        for (colour, side, letter) in Self::ALL {
            if self.has(colour, side) {
                write!(f, "{letter}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_king_or_rook_loses_rights() {
        let all = CastlingRights::ALL
            .into_iter()
            .fold(CastlingRights::NONE, |rights, (colour, side, _)| {
                rights.with(colour, side)
            });
        assert_eq!(all.to_string(), "KQkq");
        assert_eq!(all.after_move(Square::E1, Square::E2).to_string(), "kq");
        assert_eq!(all.after_move(Square::A8, Square::A1).to_string(), "Kk");
        assert_eq!(all.after_move(Square::E2, Square::E4), all);
        assert_eq!(CastlingRights::NONE.to_string(), "-");
    }

    #[test]
    fn letters() {
        assert_eq!(
            CastlingRights::from_char('q'),
            Some((Colour::Black, CastlingSide::Queen))
        );
        assert_eq!(CastlingRights::from_char('-'), None);
    }
}
