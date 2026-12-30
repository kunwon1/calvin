// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers of the search that matches can tune.

use std::ops::RangeInclusive;

/// A number of the search that can be tuned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tunable {
    /// Its name.
    pub name: &'static str,
    /// Its value in [`Numbers::default`].
    pub value: i32,
    /// The values worth trying.
    pub range: RangeInclusive<i32>,
}

/// Writes the struct, its default and its list from one table, so that they
/// cannot disagree.
macro_rules! numbers {
    ($($(#[doc = $doc:literal])+ $name:ident = $value:literal, $low:literal to $high:literal;)+) => {
        /// The numbers that steer the search, each found by matches.
        ///
        /// ```
        /// use calvin_search::Numbers;
        ///
        /// let mut numbers = Numbers::default();
        /// assert!(numbers.set("far_ahead", 80));
        /// assert!(!numbers.set("no_such_number", 80));
        /// ```
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Numbers {
            $($(#[doc = $doc])+ pub(crate) $name: i32,)+
        }

        impl Numbers {
            /// The numbers Calvin plays with.
            pub(crate) const BEST: Self = Self { $($name: $value,)+ };

            /// All of them, with the values worth trying.
            #[must_use]
            pub fn list() -> Vec<Tunable> {
                vec![$(Tunable {
                    name: stringify!($name),
                    value: $value,
                    range: $low..=$high,
                },)+]
            }

            /// Changes the number of that name. Returns whether there is one
            /// and the value is in its range.
            pub fn set(&mut self, name: &str, value: i32) -> bool {
                match name {
                    $(stringify!($name) if ($low..=$high).contains(&value) => self.$name = value,)+
                    _ => return false,
                }
                true
            }
        }
    };
}

numbers! {
    /// How far from the last depth's score the next one is looked for at
    /// first, in the network's units.
    near = 24, 10 to 150;
    /// How far above the target an evaluation must be for each ply left for a
    /// position to be passed over, in the network's units.
    far_ahead = 62, 25 to 200;
    /// How much less that is, all plies together, if the position is improving.
    better_ahead = 40, 0 to 120;
    /// How far below the target an evaluation must be for each ply left, and
    /// one more, for quiet moves to be left out, in the network's units.
    far_behind = 41, 30 to 300;
    /// How many quiet moves are asked at least near the end of the depth.
    late_moves = 8, 1 to 12;
    /// How many of them are asked if the position is not improving, in
    /// hundredths.
    worse_moves = 50, 10 to 100;
    /// How much a capture may lose for each ply left, in hundredths of a pawn.
    capture_loss = 67, 30 to 300;
    /// The same for a quiet move.
    quiet_loss = 41, 10 to 200;
    /// How much less deeply every late move is asked, in 256ths of a ply.
    late_less = 194, 0 to 600;
    /// How much that grows with the logarithms of the depth and of the place
    /// in the order, in thousandths.
    late_growth = 223, 50 to 500;
    /// How much less deeply still if the position is not improving, in 256ths
    /// of a ply.
    worse_less = 64, 0 to 400;
    /// The least depth at which it is asked whether the remembered move stands
    /// out.
    standing_depth = 4, 3 to 12;
    /// How far all other moves must stay below the remembered one for it to be
    /// searched deeper, in sixteenths of the network's units for each ply left.
    stands_out = 16, 0 to 160;
    /// How much a quiet move's history changes at depth one; it grows with the
    /// square of the depth.
    lesson = 15, 2 to 64;
    /// How many times as long as the last depth the next one is expected to
    /// take, in tenths.
    growth = 30, 10 to 80;
    /// How much of its share of the clock a move may use when the best move
    /// has just changed, in hundredths.
    unsettled = 140, 100 to 300;
    /// How much less that is for each depth the best move has held.
    settling = 8, 0 to 20;
    /// How much more it is for each unit of the network's the score has
    /// fallen by, in hundredths of a hundredth.
    falling = 100, 0 to 400;
}

impl Default for Numbers {
    fn default() -> Self {
        Self::BEST
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_can_be_set_within_its_range() {
        for Tunable { name, value, range } in Numbers::list() {
            assert!(range.contains(&value), "{name}");
            let mut numbers = Numbers::default();
            assert!(numbers.set(name, value));
            assert_eq!(numbers, Numbers::default(), "{name}");
            for edge in [*range.start(), *range.end()] {
                assert!(numbers.set(name, edge), "{name}");
                assert_ne!(numbers, Numbers::default(), "{name}");
            }
            let before = numbers;
            assert!(!numbers.set(name, range.start() - 1), "{name}");
            assert!(!numbers.set(name, range.end() + 1), "{name}");
            assert_eq!(numbers, before, "{name}");
        }
        assert!(!Numbers::default().set("", 0));
    }
}
