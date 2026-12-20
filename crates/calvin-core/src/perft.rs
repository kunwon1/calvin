// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Counting move sequences, to check move generation.

use crate::position::Position;

/// The number of different ways to play `depth` moves from a position.
///
/// The right answers are known for many positions, so a wrong count means a
/// mistake in the rules. The position is unchanged afterwards.
///
/// ```
/// use calvin_core::{Position, perft};
///
/// assert_eq!(perft(&mut Position::start(), 3), 8902);
/// ```
pub fn perft(position: &mut Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    match depth {
        0 => 1,
        // Every move found is legal, so the last ones need only be counted.
        1 => moves.iter().map(|_| 1).sum(),
        _ => moves
            .iter()
            .map(|&mv| {
                let undo = position.make(mv);
                let count = perft(position, depth - 1);
                position.unmake(mv, undo);
                count
            })
            .sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_zero_is_one() {
        assert_eq!(perft(&mut Position::start(), 0), 1);
    }
}
