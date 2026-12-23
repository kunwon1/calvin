// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trains Kira: finds the weights that best predict how games ended.
//!
//! It works on the processor, on as many threads as there are, and reads the
//! positions from disk in pieces when memory does not hold them all.

#![deny(clippy::indexing_slicing)]

mod adam;
mod example;
mod export;
mod math;
mod model;
mod positions;
mod train;

pub use example::{Example, Lessons};
pub use export::{export, largest_difference};
pub use model::Model;
pub use positions::Positions;
pub use train::{EpochReport, TrainSettings, loss, train};
