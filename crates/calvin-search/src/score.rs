// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scores: how good a position is for the player to move.

use std::ops::Neg;

/// The furthest from the starting position a search may look, in moves by
/// either side.
pub const MAX_PLY: u8 = 200;

/// How good a position is for the player to move.
///
/// A score is either an evaluation, which is an opinion, or a forced
/// checkmate, which is a fact. Every checkmate outranks every evaluation, and
/// a quick checkmate outranks a slow one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Score(i16);

impl Score {
    /// A drawn game.
    pub const DRAW: Self = Self(0);
    /// Better than any score a position can have.
    pub const INFINITE: Self = Self(32_001);

    /// The evaluation from which Calvin wins half of its games, which is what
    /// a score of one pawn means by convention.
    ///
    /// Found by `levy centipawns` from games of kira-18 against itself on
    /// 2026-12-24; the numbers are in `results/centipawns-kira-18-2026-12-24.txt`.
    /// A new network needs a new one.
    pub const PAWN: i16 = 126;

    /// The player to move has been checkmated.
    const MATED_NOW: i16 = -32_000;
    /// Anything below this is a checkmate, anything from here up is not.
    const LOWEST_EVALUATION: i16 = -30_000;

    /// An evaluation, brought into the range evaluations may have.
    #[must_use]
    pub fn evaluation(value: i32) -> Self {
        let highest = i32::from(-Self::LOWEST_EVALUATION);
        Self(i16::try_from(value.clamp(-highest, highest)).unwrap_or(0))
    }

    /// The player to move is checkmated, this many moves by either side after
    /// the position the search began from.
    #[must_use]
    pub fn mated_at(ply: u8) -> Self {
        Self(Self::MATED_NOW + i16::from(ply))
    }

    /// The next score up: a window from a score to this one only asks
    /// whether something is better.
    #[must_use]
    pub(crate) const fn just_above(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    /// The next score down.
    #[must_use]
    pub(crate) const fn just_below(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    /// The score as a number.
    #[must_use]
    pub const fn value(self) -> i16 {
        self.0
    }

    /// The score in hundredths of a pawn, for showing to others. The search
    /// never uses it.
    #[must_use]
    pub fn centipawns(self) -> i32 {
        let pawn = i32::from(Self::PAWN);
        // Rounded to the nearest, halves away from zero.
        let half = pawn / 2 * i32::from(self.0.signum());
        (i32::from(self.0) * 100 + half) / pawn
    }

    /// The score that [`value`](Self::value) gave this number for.
    #[must_use]
    pub(crate) const fn from_value(value: i16) -> Self {
        Self(value)
    }

    /// If this is a forced checkmate, how many moves by either side away it is.
    #[must_use]
    pub const fn plies_to_mate(self) -> Option<u16> {
        let distance = self.0.abs_diff(0);
        if distance > Self::LOWEST_EVALUATION.unsigned_abs() {
            Some(Self::MATED_NOW.unsigned_abs().saturating_sub(distance))
        } else {
            None
        }
    }

    /// Whether the player to move is being checkmated, or nothing is known yet.
    pub(crate) const fn is_lost(self) -> bool {
        self.0 < Self::LOWEST_EVALUATION
    }

    /// The score as it should be stored with a position `ply` moves into the
    /// search: a checkmate is then counted from that position.
    pub(crate) fn relative_to(self, ply: u8) -> Self {
        self.shifted(i16::from(ply))
    }

    /// Undoes [`relative_to`](Self::relative_to) for a position found `ply`
    /// moves into the search.
    pub(crate) fn seen_from(self, ply: u8) -> Self {
        self.shifted(-i16::from(ply))
    }

    /// Moves a checkmate closer by some plies. Evaluations do not change.
    const fn shifted(self, plies: i16) -> Self {
        if self.plies_to_mate().is_none() {
            self
        } else if self.0 > 0 {
            Self(self.0 + plies)
        } else {
            Self(self.0 - plies)
        }
    }
}

impl Neg for Score {
    type Output = Self;

    fn neg(self) -> Self {
        Self(-self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkmates_outrank_evaluations() {
        let best = Score::evaluation(i32::MAX);
        assert!(-Score::mated_at(MAX_PLY) > best);
        assert!(Score::mated_at(MAX_PLY) < -best);
        assert!(Score::INFINITE > -Score::mated_at(0));
        assert_eq!(best.plies_to_mate(), None);
        assert_eq!(Score::evaluation(i32::MIN), -best);
        assert_eq!(Score::evaluation(12).value(), 12);
    }

    #[test]
    fn a_pawn_is_a_hundred_centipawns() {
        let shown = |value| Score::evaluation(value).centipawns();
        let pawn = i32::from(Score::PAWN);
        assert_eq!([0, pawn, -2 * pawn].map(shown), [0, 100, -200]);
        for value in -1000..1000 {
            let exact = f64::from(value) * 100.0 / f64::from(pawn);
            assert!((f64::from(shown(value)) - exact).abs() <= 0.5, "{value}");
            assert_eq!(shown(-value), -shown(value));
        }
    }

    #[test]
    fn nothing_fits_between_a_score_and_its_neighbours() {
        let score = Score::evaluation(12);
        assert!(score.just_above() > score);
        assert_eq!(score.just_above().value(), 13);
        assert!(score.just_below() < score);
        assert_eq!(score.just_below().just_above(), score);
    }

    #[test]
    fn quick_checkmates_outrank_slow_ones() {
        assert!(-Score::mated_at(1) > -Score::mated_at(3));
        assert!(Score::mated_at(2) < Score::mated_at(4));
        assert_eq!(Score::mated_at(4).plies_to_mate(), Some(4));
        assert_eq!((-Score::mated_at(3)).plies_to_mate(), Some(3));
    }

    #[test]
    fn stored_checkmates_count_from_their_own_position() {
        for score in [Score::mated_at(7), -Score::mated_at(7)] {
            let stored = score.relative_to(5);
            assert_eq!(stored.plies_to_mate(), Some(2));
            assert_eq!(stored.seen_from(5), score);
            assert_eq!(stored.seen_from(1).plies_to_mate(), Some(3));
        }
        assert_eq!(Score::evaluation(9).relative_to(5), Score::evaluation(9));
    }
}
