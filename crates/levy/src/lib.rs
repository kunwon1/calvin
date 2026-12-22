// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Levy, the testing harness.
//!
//! Levy sets up matches between versions of Calvin and records the results.
//! It never referees: fastchess plays the games and decides, by a sequential
//! probability ratio test, whether the newcomer is really better.
//!
//! It also runs learning rounds, which are a chain of games, training and
//! such a match. Doing it all in one place means matches and data generation
//! never compete for the processor.

#![deny(clippy::indexing_slicing)]

mod contest;
mod duel;
mod endings;
mod error;
mod finish;
mod round;
mod scale;
mod verdict;

pub use contest::{Contest, play};
pub use duel::{Bounds, Build, Duel, Outcome};
pub use endings::Endings;
pub use error::LevyError;
pub use finish::{Finishing, finishing};
pub use round::{Folders, Plan, RoundReport, best_network, run_round};
pub use scale::{Scale, Tally};
pub use verdict::{Decision, Verdict};
