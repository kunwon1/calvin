// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The network and how to run it.

use std::iter::repeat_with;

use calvin_core::{Colour, Move, Piece, Position, Rank, Rng, Square};
use calvin_search::Evaluator;

use crate::file::NetworkError;

/// How many numbers the hidden layer has for each view.
pub const HIDDEN: usize = 128;

/// Inputs to each view: whose piece, which of six kinds, on which square.
pub const INPUTS: usize = 2 * 6 * 64;

/// The integer that stands for 1 in the hidden layer. Values are cut off below
/// 0 and above this.
pub const VALUE_ONE: i16 = 255;

/// The integer that stands for 1 in the output weights.
pub const OUTPUT_ONE: i16 = 256;

/// How far an evaluation moves when the network's output moves by 1.
///
/// The output is a logit: 0 means even chances, and each step of 1 multiplies
/// the odds of winning by about 2.7.
pub const LOGIT: i16 = VALUE_ONE;

/// The largest first-layer weight or bias allowed, either way.
///
/// A view adds up at most 32 pieces and the bias, so 33 of these must fit in
/// 16 bits.
pub const MOST_INPUT_WEIGHT: i16 = i16::MAX / 33;

/// The largest output weight allowed, either way. All of them together, times
/// the largest values, must fit in 32 bits with room for the bias.
pub const MOST_OUTPUT_WEIGHT: i16 = 16 * OUTPUT_ONE;

/// One hidden layer's worth of numbers.
pub type Layer = [i16; HIDDEN];

/// The numbers that make up a network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weights {
    /// For each input, what it adds to the hidden layer.
    pub inputs: Vec<Layer>,
    /// What the hidden layer starts from.
    pub biases: Layer,
    /// Output weights for the view of the player to move, then the opponent's.
    pub outputs: [Layer; 2],
    /// What the output starts from.
    pub output_bias: i32,
}

/// A network that is ready to use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network(Weights);

/// The hidden layer for a position, before the cut-off: what White sees, then
/// what Black sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Views([Layer; 2]);

impl Network {
    /// A network of these weights.
    ///
    /// # Errors
    ///
    /// Fails if there are not [`INPUTS`] input layers, or if a weight is so
    /// large that adding up could go wrong.
    pub fn new(weights: Weights) -> Result<Self, NetworkError> {
        let first = weights.inputs.iter().flatten().chain(&weights.biases);
        let last = weights.outputs.iter().flatten();
        let fits = |weight: &i16, most: i16| (-most..=most).contains(weight);
        if weights.inputs.len() != INPUTS {
            Err(NetworkError::Size)
        } else if first
            .copied()
            .all(|weight| fits(&weight, MOST_INPUT_WEIGHT))
            && last
                .copied()
                .all(|weight| fits(&weight, MOST_OUTPUT_WEIGHT))
            && weights.output_bias.unsigned_abs() <= 1 << 30
        {
            Ok(Self(weights))
        } else {
            Err(NetworkError::WeightTooLarge)
        }
    }

    /// The network's numbers.
    #[must_use]
    pub const fn weights(&self) -> &Weights {
        &self.0
    }

    /// A network of random numbers. The same seed gives the same network.
    #[must_use]
    pub fn random(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // One byte each, so every weight is well within the limits.
        let mut layer = || -> Layer {
            let mut layer = [0; HIDDEN];
            for weight in &mut layer {
                let [byte, ..] = rng.next_u64().to_le_bytes();
                *weight = i16::from(byte.cast_signed());
            }
            layer
        };
        Self(Weights {
            biases: layer(),
            outputs: [layer(), layer()],
            output_bias: 0,
            inputs: repeat_with(layer).take(INPUTS).collect(),
        })
    }

    /// Works out both views of a position from nothing.
    #[must_use]
    pub fn look(&self, position: &Position) -> Views {
        let mut views = Views([self.0.biases; 2]);
        for square in position.occupied() {
            if let Some(piece) = position.piece_on(square) {
                self.change(&mut views, piece, square, i16::wrapping_add);
            }
        }
        views
    }

    /// The views after a move, given those before it. `position` is the one
    /// the move is about to be played in.
    ///
    /// A move changes at most four inputs, so this is much quicker than
    /// looking at the whole board again.
    #[must_use]
    pub fn follow(&self, views: &Views, position: &Position, mv: Move) -> Views {
        let mut views = views.clone();
        for change in position.changes(mv) {
            // Two separate calls, so that each becomes its own quick loop.
            if change.appears {
                self.change(&mut views, change.piece, change.square, i16::wrapping_add);
            } else {
                self.change(&mut views, change.piece, change.square, i16::wrapping_sub);
            }
        }
        views
    }

    /// The views with a piece taken off its square, to ask what it was worth.
    #[must_use]
    pub fn without(&self, views: &Views, piece: Piece, square: Square) -> Views {
        let mut views = views.clone();
        self.change(&mut views, piece, square, i16::wrapping_sub);
        views
    }

    /// Puts a piece into both views or takes it out.
    fn change(
        &self,
        views: &mut Views,
        piece: Piece,
        square: Square,
        step: impl Fn(i16, i16) -> i16,
    ) {
        for (view, viewer) in views.0.iter_mut().zip(Colour::ALL) {
            let weights = &self.0.inputs[input(piece, square, viewer)];
            // The limit on weights means this never really wraps. Saying that
            // it may lets the compiler use vector instructions.
            for (value, &weight) in view.iter_mut().zip(weights) {
                *value = step(*value, weight);
            }
        }
    }

    /// How good a position is for the player to move, given its views. Higher
    /// is better. [`LOGIT`] gives the scale.
    #[must_use]
    pub fn judge(&self, views: &Views, to_move: Colour) -> i32 {
        let own = &views.0[to_move as usize];
        let other = &views.0[to_move.opponent() as usize];
        let sum = weigh(own, &self.0.outputs[0])
            .wrapping_add(weigh(other, &self.0.outputs[1]))
            .wrapping_add(self.0.output_bias);
        sum / i32::from(OUTPUT_ONE)
    }
}

/// Adds up a view's values, cut off at both ends, each times its weight.
fn weigh(view: &Layer, weights: &Layer) -> i32 {
    view.iter()
        .zip(weights)
        .map(|(&value, &weight)| {
            let value = value.clamp(0, VALUE_ONE);
            i32::from(value).wrapping_mul(i32::from(weight))
        })
        // The limit on weights means this never really wraps either.
        .fold(0, i32::wrapping_add)
}

/// The input that stands for a piece on a square, as `viewer` sees it.
///
/// Both players see their own pieces as "mine" and their own side of the board
/// at the bottom, so one set of weights serves both.
#[must_use]
pub fn input(piece: Piece, square: Square, viewer: Colour) -> usize {
    let theirs = usize::from(piece.colour != viewer);
    let square = match viewer {
        Colour::White => square,
        Colour::Black => Square::new(square.file(), Rank::ALL[7 - square.rank() as usize]),
    };
    (theirs * 6 + piece.kind as usize) * 64 + square as usize
}

impl Evaluator for Network {
    type State = Views;

    fn start(&self, position: &Position) -> Views {
        self.look(position)
    }

    fn play(&self, state: &Views, position: &Position, mv: Move) -> Views {
        self.follow(state, position, mv)
    }

    fn evaluate(&self, state: &Views, position: &Position) -> i32 {
        self.judge(state, position.side_to_move())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(text: &str) -> i32 {
        let network = Network::random(1);
        let position: Position = text.parse().unwrap();
        network.judge(&network.look(&position), position.side_to_move())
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

    #[test]
    fn following_moves_equals_looking_again() {
        let network = Network::random(1);
        let mut rng = Rng::new(12);
        for _ in 0..60 {
            let mut position = Position::start();
            let mut views = network.look(&position);
            for _ in 0..200 {
                let moves = position.legal_moves();
                let Some(&mv) = rng.choose(&moves) else {
                    break;
                };
                views = network.follow(&views, &position, mv);
                position.make(mv);
                assert_eq!(views, network.look(&position), "{mv} to {position}");
            }
        }
    }

    #[test]
    fn taking_a_piece_off_equals_looking_without_it() {
        let network = Network::random(1);
        let with: Position = "4k3/8/8/3n4/8/8/4P3/4K3 w - - 0 1".parse().unwrap();
        let bare: Position = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1".parse().unwrap();
        for square in with.occupied() {
            let piece = with.piece_on(square).unwrap();
            let views = network.without(&network.look(&with), piece, square);
            let is_knight = piece.kind == calvin_core::PieceKind::Knight;
            assert_eq!(views == network.look(&bare), is_knight);
        }
    }

    #[test]
    fn largest_weights_allowed_do_not_overflow() {
        let extreme = |sign: i16| Weights {
            inputs: vec![[MOST_INPUT_WEIGHT; HIDDEN]; INPUTS],
            biases: [MOST_INPUT_WEIGHT; HIDDEN],
            outputs: [[sign * MOST_OUTPUT_WEIGHT; HIDDEN]; 2],
            output_bias: i32::from(sign) << 30,
        };
        let position = Position::start();
        for sign in [1, -1] {
            let network = Network::new(extreme(sign)).unwrap();
            let views = network.look(&position);
            assert_eq!(views.0[0][0], MOST_INPUT_WEIGHT * 33);
            let numbers = 2 * i64::try_from(HIDDEN).unwrap();
            let exact = numbers * i64::from(VALUE_ONE) * i64::from(MOST_OUTPUT_WEIGHT) + (1 << 30);
            let expected = i64::from(sign) * exact / i64::from(OUTPUT_ONE);
            assert_eq!(i64::from(network.judge(&views, Colour::White)), expected);
        }
    }

    #[test]
    fn larger_weights_are_refused() {
        let spoiled = |spoil: fn(&mut Weights)| {
            let mut weights = Network::random(1).weights().clone();
            spoil(&mut weights);
            Network::new(weights).unwrap_err()
        };
        let too_large = NetworkError::WeightTooLarge;
        assert_eq!(spoiled(|w| w.biases[3] = MOST_INPUT_WEIGHT + 1), too_large);
        assert_eq!(spoiled(|w| w.inputs[9][0] = i16::MIN), too_large);
        assert_eq!(spoiled(|w| w.outputs[1][0] = i16::MIN), too_large);
        assert_eq!(spoiled(|w| w.output_bias = i32::MIN), too_large);
        assert_eq!(spoiled(|w| w.inputs.truncate(5)), NetworkError::Size);
    }
}
