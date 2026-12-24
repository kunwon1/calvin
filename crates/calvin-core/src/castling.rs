// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Castling rights.
//!
//! In Chess960 the king and the rooks start on any files, so a right says
//! which rook it needs. Where king and rook end up is the same as ever.

use crate::bitboard::Bitboard;
use crate::piece::Colour;
use crate::square::{File, Rank, Square};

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

    /// Where the king of `colour` ends up when it castles on this side.
    pub(crate) const fn king_to(self, colour: Colour) -> Square {
        let file = match self {
            Self::King => File::G,
            Self::Queen => File::C,
        };
        Square::new(file, home_rank(colour))
    }

    /// Where the rook ends up.
    pub(crate) const fn rook_to(self, colour: Colour) -> Square {
        let file = match self {
            Self::King => File::F,
            Self::Queen => File::D,
        };
        Square::new(file, home_rank(colour))
    }
}

/// The rank a player's king and rooks start on.
pub(crate) const fn home_rank(colour: Colour) -> Rank {
    match colour {
        Colour::White => Rank::One,
        Colour::Black => Rank::Eight,
    }
}

/// The castling moves the players have not yet lost the right to.
///
/// Four bits for each: 8 if the right is there, and then the rook's file.
/// While a player has a right, their king has not left its home square.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct CastlingRights(u16);

impl CastlingRights {
    /// No castling by either player.
    pub const NONE: Self = Self(0);

    pub(crate) const ALL: [(Colour, CastlingSide); 4] = [
        (Colour::White, CastlingSide::King),
        (Colour::White, CastlingSide::Queen),
        (Colour::Black, CastlingSide::King),
        (Colour::Black, CastlingSide::Queen),
    ];

    const fn shift(colour: Colour, side: CastlingSide) -> u32 {
        4 * (colour as u32 * 2 + side as u32)
    }

    /// Whether `colour` still has the right to castle on `side`.
    #[must_use]
    pub const fn has(self, colour: Colour, side: CastlingSide) -> bool {
        self.0 >> Self::shift(colour, side) & 8 != 0
    }

    /// The square of the rook that `colour` can still castle with on `side`.
    #[must_use]
    pub const fn rook(self, colour: Colour, side: CastlingSide) -> Option<Square> {
        if self.has(colour, side) {
            let file = File::ALL[(self.0 >> Self::shift(colour, side) & 7) as usize];
            Some(Square::new(file, home_rank(colour)))
        } else {
            None
        }
    }

    /// These rights with one more added, for the rook on `file`.
    #[must_use]
    pub const fn with(self, colour: Colour, side: CastlingSide, file: File) -> Self {
        let shift = Self::shift(colour, side);
        Self(self.0 & !(0xF << shift) | (8 | file as u16) << shift)
    }

    /// What is left of these rights after a move between two squares.
    ///
    /// A right is lost when the king moves, or when anything leaves or arrives
    /// on the home square of the rook it needs. `king` is the player whose
    /// king it was that moved, if it was one.
    pub(crate) fn after_move(self, from: Square, to: Square, king: Option<Colour>) -> Self {
        // Most moves come nowhere near, and this is asked at every one.
        let home = Bitboard::from_rank(Rank::One) | Bitboard::from_rank(Rank::Eight);
        let touched = Bitboard::from(from) | to.into();
        if self == Self::NONE || (touched & home).is_empty() {
            return self;
        }
        Self::ALL.into_iter().fold(self, |rights, (colour, side)| {
            let lost = |rook| king == Some(colour) || touched.contains(rook);
            if rights.rook(colour, side).is_some_and(lost) {
                Self(rights.0 & !(0xF << Self::shift(colour, side)))
            } else {
                rights
            }
        })
    }

    /// A number from 0 to 15, different for each set of rights. It leaves out
    /// which rooks they need, for that never changes during a game.
    pub(crate) const fn index(self) -> usize {
        (self.0 >> 3 & 1 | self.0 >> 6 & 2 | self.0 >> 9 & 4 | self.0 >> 12 & 8) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_king_or_rook_loses_rights() {
        let all = CastlingRights::ALL
            .into_iter()
            .zip([File::G, File::B, File::G, File::B])
            .fold(CastlingRights::NONE, |rights, ((colour, side), file)| {
                rights.with(colour, side, file)
            });
        assert_eq!(all.index(), 15);
        let white = Some(Colour::White);
        assert_eq!(all.after_move(Square::E1, Square::E2, white).index(), 12);
        assert_eq!(all.after_move(Square::B8, Square::B1, None).index(), 5);
        assert_eq!(all.after_move(Square::E2, Square::E4, None), all);
        assert_eq!(all.after_move(Square::A1, Square::H8, None), all);
        assert_eq!(CastlingRights::NONE.index(), 0);
    }

    #[test]
    fn each_right_knows_its_rook() {
        for (number, (colour, side)) in CastlingRights::ALL.into_iter().enumerate() {
            for file in File::ALL {
                let one = CastlingRights::NONE.with(colour, side, file);
                let square = Square::new(file, home_rank(colour));
                assert_eq!(one.rook(colour, side), Some(square));
                assert_eq!(one.index(), 1 << number);
            }
            assert_eq!(CastlingRights::NONE.rook(colour, side), None);
        }
    }
}
