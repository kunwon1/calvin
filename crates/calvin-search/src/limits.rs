// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! When to stop searching.

use std::time::Duration;

/// How many more moves to prepare for when nobody says how many there are.
///
/// Our own first guess. Build step 5 tunes it.
const EXPECTED_MOVES: u32 = 30;

/// How far a move may run past its share of the time, at most, when a depth
/// started in time is still going. Our own guess, to be tested.
const OVERRUN: u32 = 3;

/// No move may use more than one part in this many of the time left, unless
/// more time comes sooner than that. This keeps a reserve for hiccups: with
/// little time left, moves take less than the increment and the clock
/// recovers. Also our own guess.
const RESERVE: u32 = 10;

/// When a search must end. It also ends when told to stop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    /// Look no further ahead than this many moves by either side.
    pub depth: Option<u8>,
    /// Look at no more positions than this.
    pub nodes: Option<u64>,
    /// Take no longer than this.
    pub time: Option<TimeBudget>,
    /// Find this many best moves instead of one. Zero also means one.
    pub lines: usize,
}

impl Limits {
    /// Search to a fixed depth.
    #[must_use]
    pub fn depth(depth: u8) -> Self {
        Self {
            depth: Some(depth),
            ..Self::default()
        }
    }
}

/// How long to think about one move: a share of the clock to aim for, and a
/// hard limit.
///
/// A new depth is started only while the move is within its share and the
/// depth is expected to end within the hard limit; the search stops at the
/// hard limit whatever it is doing. An unfinished depth still counts, so the
/// time between the two is not wasted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeBudget {
    /// The share of the clock this move should use.
    pub target: Duration,
    /// The most this move may use.
    pub limit: Duration,
    /// Whether time left over is of use to later moves.
    pub saves: bool,
}

impl TimeBudget {
    /// Exactly this long for the move, less `overhead` for delivering it.
    #[must_use]
    pub fn fixed(time: Duration, overhead: Duration) -> Self {
        let time = time.saturating_sub(overhead);
        Self {
            target: time,
            limit: time,
            saves: false,
        }
    }

    /// Whether to start another depth after `elapsed`, when it is expected to
    /// take `next`, and the move deserves `share` hundredths of its share.
    ///
    /// Where time can be saved, only within that share, and only if the depth
    /// is expected to end within the hard limit. Where it cannot, part of a
    /// depth is better than none.
    pub(crate) fn allows_another(self, elapsed: Duration, next: Duration, share: u32) -> bool {
        if !self.saves {
            return elapsed < self.limit;
        }
        elapsed < self.target.saturating_mul(share) / 100
            && elapsed.saturating_add(next) < self.limit
    }
}

/// The state of a player's chess clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// The time left.
    pub remaining: Duration,
    /// The time added after each move.
    pub increment: Duration,
    /// Moves until more time is given, if that is ever.
    pub moves_to_go: Option<u32>,
}

impl Clock {
    /// Shares out the time left. Always leaves some, whatever the increment.
    ///
    /// `overhead` is time that passes between deciding on a move and the
    /// clock stopping.
    #[must_use]
    pub fn budget(self, overhead: Duration) -> TimeBudget {
        let available = self.remaining.saturating_sub(overhead);
        let moves = self.moves_to_go.unwrap_or(EXPECTED_MOVES).max(1);
        let most = available / moves.min(RESERVE);
        // Most of the increment comes back before the next move.
        let share = available / moves + self.increment * 3 / 4;
        let limit = share.saturating_mul(OVERRUN).min(most);
        TimeBudget {
            target: share.min(limit),
            limit,
            saves: moves > 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OVERHEAD: Duration = Duration::from_millis(10);

    fn budget(remaining: u64, increment: u64, moves_to_go: Option<u32>) -> TimeBudget {
        let clock = Clock {
            remaining: Duration::from_millis(remaining),
            increment: Duration::from_millis(increment),
            moves_to_go,
        };
        clock.budget(OVERHEAD)
    }

    #[test]
    fn never_spends_more_than_there_is() {
        for remaining in [0, 1, 5, 10, 11, 50, 1000, 600_000] {
            for increment in [0, 100, 10_000] {
                for moves in [None, Some(0), Some(1), Some(2), Some(40)] {
                    let budget = budget(remaining, increment, moves);
                    let available = Duration::from_millis(remaining).saturating_sub(OVERHEAD);
                    assert!(
                        budget.limit <= available,
                        "{remaining} {increment} {moves:?}"
                    );
                }
            }
        }
    }

    /// Found in fast games: the clock ran down to a few milliseconds, and the
    /// next hiccup of the computer lost the game.
    #[test]
    fn keeps_a_reserve_however_long_the_game() {
        let increment = Duration::from_millis(20);
        let mut remaining = Duration::from_secs(2);
        for _ in 0..500 {
            let clock = Clock {
                remaining,
                increment,
                moves_to_go: None,
            };
            // The worst case: every move takes all it may, and a little more.
            let used = clock.budget(OVERHEAD).limit + Duration::from_millis(5);
            remaining = remaining.saturating_sub(used) + increment;
            assert!(remaining >= Duration::from_millis(100), "{remaining:?}");
        }
    }

    #[test]
    fn shares_the_clock_over_the_game() {
        // A minute and a second a move: a thirtieth of the minute and three
        // quarters of the second to aim for, three times that at most, but
        // never more than a tenth of what is left.
        let budget = budget(60_010, 1000, None);
        assert_eq!(budget.target, Duration::from_millis(2750));
        assert_eq!(budget.limit, Duration::from_secs(6));
        assert!(budget.saves);
    }

    /// Found on 2026-12-20: on a five-minute clock the first move took 37
    /// seconds, and nine moves took two thirds of the time.
    #[test]
    fn the_opening_leaves_time_for_the_rest() {
        // No move may take more than 30 seconds of five minutes, however its
        // depths turn out.
        assert!(budget(300_000, 0, None).limit <= Duration::from_secs(30));
        // Moves that use what they aim for leave most of the clock.
        let mut remaining = 300_000;
        for _ in 0..10 {
            let used = budget(remaining, 0, None).target;
            remaining -= u64::try_from(used.as_millis()).unwrap();
        }
        assert!(remaining >= 200_000, "{remaining}");
    }

    #[test]
    fn starts_only_what_it_expects_to_finish() {
        let second = Duration::from_secs(1);
        let mut budget = TimeBudget {
            target: 4 * second,
            limit: 10 * second,
            saves: true,
        };
        assert!(budget.allows_another(2 * second, 7 * second, 100));
        // Not when the depth is expected to run past the hard limit...
        assert!(!budget.allows_another(2 * second, 8 * second, 100));
        // ...nor once the move has used what it deserves.
        assert!(!budget.allows_another(4 * second, Duration::ZERO, 100));
        assert!(budget.allows_another(4 * second, Duration::ZERO, 101));
        assert!(!budget.allows_another(2 * second, Duration::ZERO, 50));
        // The hard limit holds whatever the move deserves.
        assert!(!budget.allows_another(10 * second, Duration::ZERO, 300));
        // With nothing to save for, it uses what there is.
        budget.saves = false;
        assert!(budget.allows_another(9 * second, 9 * second, 50));
        assert!(!budget.allows_another(10 * second, second, 100));
    }

    #[test]
    fn last_move_before_more_time_may_use_it_all() {
        let budget = budget(1010, 0, Some(1));
        assert_eq!(budget.limit, Duration::from_secs(1));
        assert_eq!(budget.target, Duration::from_secs(1));
        assert!(!budget.saves);
    }

    #[test]
    fn fixed_time_allows_for_delivery() {
        let budget = TimeBudget::fixed(Duration::from_millis(100), OVERHEAD);
        assert_eq!(budget.limit, Duration::from_millis(90));
        assert_eq!(budget.target, budget.limit);
        let short = TimeBudget::fixed(Duration::from_millis(5), OVERHEAD);
        assert_eq!(short.limit, Duration::ZERO);
    }
}
