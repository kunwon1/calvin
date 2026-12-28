// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Looking ahead: finding the best move by trying moves and replies.
//!
//! The search knows the rules and nothing about what makes a position good.
//! That comes from an [`Evaluator`], which the caller supplies.
//!
//! ```
//! use calvin_core::Position;
//! use calvin_search::{Game, Limits, Search, StopSignal, TranspositionTable};
//!
//! let position: Position = "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1".parse()?;
//! let table = TranspositionTable::new(1)?;
//! let stop = StopSignal::default();
//! // An evaluator that knows nothing still finds checkmates.
//! let search = Search::new(&|_: &Position| 0, &table, &stop);
//!
//! let found = search.run(&Game::new(position), &Limits::depth(3), |_| {});
//! let best = found.best_move().ok_or("no legal moves")?;
//! assert_eq!(best.to_string(), "a1a8");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod exchange;
mod experience;
mod game;
mod limits;
mod numbers;
mod piece_values;
mod score;
mod search;
mod stop;
mod table;

pub use exchange::exchange;
pub use experience::Experience;
pub use game::Game;
pub use limits::{Clock, Limits, TimeBudget};
pub use numbers::{Numbers, Tunable};
pub use piece_values::PIECE_VALUES;
pub use score::{MAX_PLY, Score};
pub use search::{Evaluator, Line, Outcome, Report, Search};
pub use stop::StopSignal;
pub use table::{TableError, TranspositionTable};
