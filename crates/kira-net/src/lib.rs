// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kira, Calvin's learned evaluation.
//!
//! The network sees the board twice, once from each player's side, and turns
//! the two views into one number: how good the position is for the player to
//! move. It is told where the pieces are and nothing about what they are
//! worth.
//!
//! ```
//! use calvin_core::Position;
//! use kira_net::Network;
//!
//! let network = Network::random(1);
//! let position = Position::start();
//! let views = network.look(&position);
//! let opinion = network.judge(&views, position.side_to_move());
//!
//! // A network survives being written to a file and read back.
//! assert_eq!(Network::from_bytes(&network.to_bytes())?, network);
//! # assert_eq!(opinion, network.judge(&views, position.side_to_move()));
//! # Ok::<(), kira_net::NetworkError>(())
//! ```

mod file;
mod network;

pub use file::NetworkError;
pub use network::{
    HIDDEN, INPUTS, LOGIT, Layer, MOST_INPUT_WEIGHT, MOST_OUTPUT_WEIGHT, Network, OUTPUT_ONE,
    VALUE_ONE, Views, Weights, input,
};
