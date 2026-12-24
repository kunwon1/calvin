// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pieces are worth, as Kira learned it.
//!
//! Written by `cargo xtask find-piece-values`, from the network the engine
//! plays with. Do not edit by hand.

/// The values of a pawn, knight, bishop, rook and queen, in the unit of
/// [`Score::evaluation`](crate::Score::evaluation).
pub const PIECE_VALUES: [i16; 5] = [105, 348, 384, 511, 809];
