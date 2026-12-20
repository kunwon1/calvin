// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes Kira's training data: Calvin plays itself and writes down positions
//! together with how the games ended.
//!
//! A job is a network, a seed and some numbers. The same job gives the same
//! data on any machine, however many threads it uses.

#![deny(clippy::indexing_slicing)]

mod arguments;
mod file;
mod game;
mod generate;
mod record;

pub use arguments::{ArgumentError, Arguments};
pub use file::{DataError, read_records, write_records};
pub use game::GameSettings;
pub use generate::{Data, generate};
pub use record::{GameResult, Record, RecordError};
