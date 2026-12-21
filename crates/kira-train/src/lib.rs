// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trains Kira: finds the weights that best predict how games ended.
//!
//! This is the plain version, on the processor. A faster one for graphics
//! cards will have to agree with it.

#![deny(clippy::indexing_slicing)]

mod adam;
mod example;
mod export;
mod math;
mod model;
mod train;

pub use example::{Example, Lessons};
pub use export::{export, largest_difference};
pub use model::Model;
pub use train::{EpochReport, TrainSettings, loss, train};
