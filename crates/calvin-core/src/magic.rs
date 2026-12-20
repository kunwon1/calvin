// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bishop and rook attacks by walking along each line, one square at a time.
//!
//! This is the slow, obvious method. The lookup tables in
//! [`attacks`](crate::attacks) are filled from it at compile time, and the
//! project's search for magic numbers uses it to check candidates.

use crate::bitboard::Bitboard;
use crate::square::Square;

/// A piece that moves any distance along a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    /// Moves along diagonals.
    Bishop,
    /// Moves along ranks and files.
    Rook,
}

/// A direction of movement: the change in file, then the change in rank.
pub(crate) type Step = (i8, i8);

/// The eight directions. Diagonals come first.
pub(crate) const STEPS: [Step; 8] = [
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
];

impl Slider {
    /// Where this slider's four directions start in [`STEPS`].
    const fn first_step(self) -> usize {
        match self {
            Self::Bishop => 0,
            Self::Rook => 4,
        }
    }

    /// The squares attacked from `square` when `occupied` squares block.
    ///
    /// The first occupied square in each direction is attacked; anything
    /// beyond it is not.
    #[must_use]
    pub const fn attacks(self, square: Square, occupied: Bitboard) -> Bitboard {
        let blockers = occupied.bits();
        let (start_file, start_rank) = (square.file() as i8, square.rank() as i8);
        let mut attacked = 0;
        let mut direction = self.first_step();
        let end = direction + 4;
        while direction < end {
            let (file_step, rank_step) = STEPS[direction];
            let mut file = start_file + file_step;
            let mut rank = start_rank + rank_step;
            // Both numbers are from 0 to 7 exactly when no other bit is set.
            while (file | rank) & !7 == 0 {
                let here = 1_u64 << (rank * 8 + file);
                attacked |= here;
                if blockers & here != 0 {
                    break;
                }
                file += file_step;
                rank += rank_step;
            }
            direction += 1;
        }
        Bitboard::from_bits(attacked)
    }

    /// The squares whose occupancy can change the attacks from `square`.
    ///
    /// The last square in each direction is left out: it is attacked whether
    /// or not something stands there.
    #[must_use]
    pub const fn relevant_squares(self, square: Square) -> Bitboard {
        let mut relevant = 0;
        let mut direction = self.first_step();
        let end = direction + 4;
        while direction < end {
            let (file_step, rank_step) = STEPS[direction];
            let mut file = square.file() as i8 + file_step;
            let mut rank = square.rank() as i8 + rank_step;
            while ((file + file_step) | (rank + rank_step)) & !7 == 0 {
                relevant |= 1_u64 << (rank * 8 + file);
                file += file_step;
                rank += rank_step;
            }
            direction += 1;
        }
        Bitboard::from_bits(relevant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_board() {
        let rook = Slider::Rook.attacks(Square::E4, Bitboard::EMPTY);
        assert_eq!(rook.count(), 14);
        let bishop = Slider::Bishop.attacks(Square::E4, Bitboard::EMPTY);
        assert_eq!(bishop.count(), 13);
        assert!((rook & bishop).is_empty());
    }

    #[test]
    fn blockers_stop_the_walk() {
        let occupied = [Square::A3, Square::A5, Square::C1].into_iter().collect();
        let expected = [Square::A2, Square::A3, Square::B1, Square::C1];
        assert_eq!(
            Slider::Rook.attacks(Square::A1, occupied),
            expected.into_iter().collect()
        );
    }

    #[test]
    fn relevant_squares_leave_out_the_far_edge() {
        assert_eq!(Slider::Rook.relevant_squares(Square::A1).count(), 12);
        assert_eq!(Slider::Rook.relevant_squares(Square::E4).count(), 10);
        assert_eq!(Slider::Bishop.relevant_squares(Square::E4).count(), 9);
        assert_eq!(Slider::Bishop.relevant_squares(Square::A1).count(), 6);
    }
}
