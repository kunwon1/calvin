// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kira, Calvin's learned evaluation.
//!
//! The network sees the board twice, once from each player's side, and turns
//! the two views into one number: how good the position is for the player to
//! move. It is told where the pieces are and nothing about what they are
//! worth.
//!
//! Training does not exist yet, so the only network is one of random numbers.

use std::iter::repeat_with;

use calvin_core::{Colour, Piece, Position, Rank, Rng, Square};

/// The numbers the first layer produces for each view.
const HIDDEN: usize = 32;

/// Inputs to each view: whose piece, which of six kinds, on which square.
const INPUTS: usize = 2 * 6 * 64;

/// The most a first-layer number may contribute.
const CEILING: i16 = 255;

/// Divides the output, so that typical evaluations stay well inside 16 bits.
const OUTPUT_DIVISOR: i32 = 128;

type Layer = [i16; HIDDEN];

/// A network: two views of the board, one hidden layer each, one output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    /// For each input, what it adds to the first layer.
    input_weights: Vec<Layer>,
    biases: Layer,
    /// Weights for the view of the player to move, then of the opponent.
    output_weights: [Layer; 2],
}

impl Network {
    /// A network of random numbers. The same seed gives the same network.
    #[must_use]
    pub fn random(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut layer = || -> Layer {
            let mut layer = [0; HIDDEN];
            for weight in &mut layer {
                let [byte, ..] = rng.next_u64().to_le_bytes();
                *weight = i16::from(byte.cast_signed());
            }
            layer
        };
        Self {
            biases: layer(),
            output_weights: [layer(), layer()],
            input_weights: repeat_with(layer).take(INPUTS).collect(),
        }
    }

    /// How good the position is for the player to move. Higher is better.
    ///
    /// The scale means nothing in itself; only comparisons do.
    #[must_use]
    pub fn evaluate(&self, position: &Position) -> i32 {
        let us = position.side_to_move();
        let views = [self.view(position, us), self.view(position, us.opponent())];
        let sum: i32 = views
            .iter()
            .flatten()
            .zip(self.output_weights.iter().flatten())
            .map(|(&value, &weight)| i32::from(value.clamp(0, CEILING)) * i32::from(weight))
            .sum();
        sum / OUTPUT_DIVISOR
    }

    /// The first layer's numbers for the board as `viewer` sees it.
    fn view(&self, position: &Position, viewer: Colour) -> Layer {
        let mut layer = self.biases;
        for square in position.occupied() {
            if let Some(piece) = position.piece_on(square) {
                let weights = &self.input_weights[input(piece, square, viewer)];
                for (value, &weight) in layer.iter_mut().zip(weights) {
                    *value += weight;
                }
            }
        }
        layer
    }
}

/// The input that stands for a piece on a square, as `viewer` sees it.
///
/// Both players see their own pieces as "mine" and their own side of the board
/// at the bottom, so one set of weights serves both.
fn input(piece: Piece, square: Square, viewer: Colour) -> usize {
    let theirs = usize::from(piece.colour != viewer);
    let square = match viewer {
        Colour::White => square as usize,
        Colour::Black => {
            let turned = Rank::ALL[7 - square.rank() as usize];
            Square::new(square.file(), turned) as usize
        }
    };
    (theirs * 6 + piece.kind as usize) * 64 + square
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(text: &str) -> i32 {
        Network::random(1).evaluate(&text.parse().unwrap())
    }

    #[test]
    fn seeds_decide_the_network() {
        assert_eq!(Network::random(1), Network::random(1));
        assert_ne!(Network::random(1), Network::random(2));
    }

    #[test]
    fn every_piece_and_square_has_its_own_input() {
        for viewer in Colour::ALL {
            let mut seen = [false; INPUTS];
            for colour in Colour::ALL {
                for kind in calvin_core::PieceKind::ALL {
                    for square in Square::ALL {
                        let index = input(Piece { colour, kind }, square, viewer);
                        assert!(!seen[index]);
                        seen[index] = true;
                    }
                }
            }
        }
    }

    #[test]
    fn both_players_see_the_same_game() {
        // The same position with the colours swapped and the board turned over.
        let white = evaluate("4k3/pp6/8/8/3N4/8/PPP5/4K3 w - - 0 1");
        let black = evaluate("4k3/ppp5/8/3n4/8/8/PP6/4K3 b - - 0 1");
        assert_eq!(white, black);
    }

    #[test]
    fn different_boards_evaluate_differently() {
        let one = evaluate("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1");
        let other = evaluate("4k3/8/8/8/8/4P3/8/4K3 w - - 0 1");
        assert_ne!(one, other);
    }
}
