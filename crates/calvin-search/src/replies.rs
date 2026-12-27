// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! How well quiet moves have done after the moves before them.
//!
//! A move that is good in general may be a poor answer to the move just
//! played, and the other way round. So moves are counted here in pairs: what
//! was played, and what was played one or two plies later (continuation
//! history).

use calvin_core::{Colour, Move, Position};

/// How many steps there are: kinds of piece of both sides, and squares.
const STEPS: usize = 2 * 6 * 64;

/// The furthest a count goes, either way.
pub const MOST: i32 = 1 << 14;

/// A piece and the square it goes to: as much of a move as is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step(usize);

impl Step {
    /// The step a move is, in the position it is about to be played in.
    pub fn new(position: &Position, mv: Move) -> Self {
        let kind = position.piece_on(mv.from()).map_or(0, |p| p.kind as usize);
        let side = usize::from(position.side_to_move() == Colour::Black);
        Self((side * 6 + kind) * 64 + mv.to() as usize)
    }
}

/// A count for each pair of steps, the earlier one first.
///
/// One table serves for answers to the other side's step and for sequels to
/// one's own, because the earlier step says whose it was.
#[derive(Debug)]
pub struct Replies(Vec<i16>);

impl Replies {
    /// Counts that say nothing yet.
    pub fn new() -> Self {
        Self(vec![0; STEPS * STEPS])
    }

    /// How well `step` has done after `before`, from `-MOST` to `MOST`.
    /// Nothing is known if nothing came before.
    pub fn count(&self, before: Option<Step>, step: Step) -> i32 {
        before.map_or(0, |before| i32::from(self.0[index(before, step)]))
    }

    /// Moves the count of `step` after `before` up or down.
    pub fn adjust(&mut self, before: Option<Step>, step: Step, by: i32) {
        if let Some(before) = before {
            let count = &mut self.0[index(before, step)];
            let mut wide = i32::from(*count);
            adjust(&mut wide, by);
            *count = i16::try_from(wide).unwrap_or(*count);
        }
    }
}

const fn index(before: Step, step: Step) -> usize {
    before.0 * STEPS + step.0
}

/// Moves a count up or down, less the further it already is that way, so it
/// never passes `MOST` and old experience fades.
pub const fn adjust(count: &mut i32, by: i32) {
    *count += by - *count * by.abs() / MOST;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step of the legal move written `text`.
    fn step(position: &Position, text: &str) -> Step {
        let moves = position.legal_moves();
        let mv = moves.iter().find(|mv| mv.to_string() == text).unwrap();
        Step::new(position, *mv)
    }

    #[test]
    fn steps_tell_sides_pieces_and_squares_apart() {
        let white: Position = "4k3/8/8/8/8/8/8/R3K2R w - - 0 1".parse().unwrap();
        let black: Position = "r3k2r/8/8/8/8/8/8/4K3 b - - 0 1".parse().unwrap();
        // Two rooks that go to the same square are one step.
        assert_eq!(step(&white, "a1d1"), Step(3 * 64 + 3));
        assert_ne!(step(&white, "a1d1"), step(&white, "a1c1"));
        assert_ne!(step(&white, "e1d1"), step(&white, "a1d1"));
        assert_ne!(step(&white, "a1a5"), step(&black, "a8a5"));
        let last = Step(STEPS - 1);
        assert_eq!(index(last, last), STEPS * STEPS - 1);
    }

    #[test]
    fn a_step_is_counted_only_after_the_one_before() {
        let mut replies = Replies::new();
        let [one, two, three] = [Step(1), Step(2), Step(3)];
        replies.adjust(Some(one), two, 100);
        replies.adjust(None, two, 100);
        assert_eq!(replies.count(Some(one), two), 100);
        assert_eq!(replies.count(Some(two), one), 0);
        assert_eq!(replies.count(Some(three), two), 0);
        assert_eq!(replies.count(None, two), 0);
        assert_eq!(replies.0.iter().filter(|&&count| count != 0).count(), 1);
    }

    #[test]
    fn counts_stay_within_bounds() {
        let mut replies = Replies::new();
        for by in [MOST / 8, -MOST / 8] {
            for _ in 0..1000 {
                replies.adjust(Some(Step(0)), Step(0), by);
                assert!(replies.count(Some(Step(0)), Step(0)).abs() <= MOST);
            }
            let count = replies.count(Some(Step(0)), Step(0));
            assert!(count * by.signum() > MOST * 9 / 10);
        }
    }
}
