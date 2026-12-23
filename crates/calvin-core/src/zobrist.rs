// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Position keys, by Zobrist's method.

use crate::castling::CastlingRights;
use crate::piece::Piece;
use crate::rng::Rng;
use crate::square::{File, Square};

/// A 64-bit fingerprint of a position.
///
/// Equal positions have equal keys. Different positions almost always have
/// different keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Key(u64);

impl Key {
    /// The key before any fact about the position is added.
    pub(crate) const ZERO: Self = Self(0);

    /// The key as an integer.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// The key to use for the same position once it has come up before in the
    /// game. Positions are equal on the board, but the second time round a
    /// draw by repetition is closer, so what is true of one may not be of the
    /// other.
    #[must_use]
    pub fn recurring(self) -> Self {
        Self(self.0 ^ NUMBERS.recurring)
    }

    pub(crate) fn toggle_piece(&mut self, piece: Piece, square: Square) {
        self.0 ^= NUMBERS.pieces[piece.colour as usize][piece.kind as usize][square as usize];
    }

    pub(crate) fn toggle_castling(&mut self, rights: CastlingRights) {
        self.0 ^= NUMBERS.castling[rights.index()];
    }

    pub(crate) fn toggle_en_passant(&mut self, file: File) {
        self.0 ^= NUMBERS.en_passant[file as usize];
    }

    pub(crate) fn toggle_side(&mut self) {
        self.0 ^= NUMBERS.black_to_move;
    }
}

/// One random number for each fact about a position.
struct Numbers {
    pieces: [[[u64; 64]; 6]; 2],
    castling: [u64; 16],
    en_passant: [u64; 8],
    black_to_move: u64,
    recurring: u64,
}

/// Computed at compile time from a fixed seed by our own generator.
static NUMBERS: Numbers = Numbers::generate(Rng::new(1));

impl Numbers {
    const fn generate(mut rng: Rng) -> Self {
        let mut numbers = Self {
            pieces: [[[0; 64]; 6]; 2],
            castling: [0; 16],
            en_passant: [0; 8],
            black_to_move: rng.next_u64(),
            recurring: 0,
        };
        let mut index = 0;
        while index < 2 * 6 * 64 {
            numbers.pieces[index / 384][index / 64 % 6][index % 64] = rng.next_u64();
            index += 1;
        }
        index = 0;
        while index < 16 {
            numbers.castling[index] = rng.next_u64();
            index += 1;
        }
        index = 0;
        while index < 8 {
            numbers.en_passant[index] = rng.next_u64();
            index += 1;
        }
        numbers.recurring = rng.next_u64();
        numbers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_the_same_when_computed_now() {
        let now = Numbers::generate(Rng::new(1));
        assert_eq!(now.pieces, NUMBERS.pieces);
        assert_eq!(now.castling, NUMBERS.castling);
        assert_eq!(now.en_passant, NUMBERS.en_passant);
        assert_eq!(now.black_to_move, NUMBERS.black_to_move);
        assert_eq!(now.recurring, NUMBERS.recurring);
    }

    #[test]
    fn a_position_that_came_up_before_has_another_key() {
        let key = crate::Position::start().key();
        assert_ne!(key.recurring(), key);
        assert_eq!(key.recurring().value(), key.value() ^ NUMBERS.recurring);
        assert_eq!(key.recurring().recurring(), key);
    }

    #[test]
    fn all_numbers_differ() {
        let mut all: Vec<u64> = NUMBERS
            .pieces
            .iter()
            .flatten()
            .flatten()
            .chain(&NUMBERS.castling)
            .chain(&NUMBERS.en_passant)
            .chain([&NUMBERS.black_to_move, &NUMBERS.recurring])
            .copied()
            .collect();
        let expected = 2 * 6 * 64 + 16 + 8 + 2;
        assert_eq!(all.len(), expected);
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), expected);
        assert!(!all.contains(&0));
    }
}
