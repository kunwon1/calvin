// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the network is shown, and what it should answer.

use kira_datagen::{GameResult, Record};
use kira_net::{LOGIT, input};

/// One position to learn from.
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    /// For the view of the player to move, then the opponent's: which inputs
    /// are on. Only the first `count` mean anything.
    inputs: [[u16; 32]; 2],
    count: usize,
    /// What the player to move should expect, from 0 for a loss to 1 for a
    /// win.
    pub target: f32,
}

impl Example {
    /// Prepares a record.
    ///
    /// `score_share` is how much of the target comes from the search's score,
    /// from 0 to 1. The rest comes from the result of the game.
    #[must_use]
    pub fn new(record: &Record, score_share: f32) -> Self {
        let us = record.side_to_move();
        let mut inputs = [[0; 32]; 2];
        for (view, viewer) in inputs.iter_mut().zip([us, us.opponent()]) {
            for (place, (piece, square)) in view.iter_mut().zip(record.pieces()) {
                *place = u16::try_from(input(piece, square, viewer)).unwrap_or(0);
            }
        }
        let result = match record.result() {
            GameResult::Loss => 0.0,
            GameResult::Draw => 0.5,
            GameResult::Win => 1.0,
        };
        let score = chances(f32::from(record.score()) / f32::from(LOGIT));
        Self {
            inputs,
            count: record.pieces().count(),
            target: score_share * score + (1.0 - score_share) * result,
        }
    }

    /// The inputs that are on, for each view.
    pub fn views(&self) -> impl Iterator<Item = impl Iterator<Item = usize>> {
        let on = |view: &'_ [u16; 32]| {
            let view = *view;
            view.into_iter().take(self.count).map(usize::from)
        };
        self.inputs.iter().map(on)
    }
}

/// Turns the network's output into an expected result from 0 to 1.
pub fn chances(logit: f32) -> f32 {
    1.0 / (1.0 + (-logit).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::Position;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn targets_mix_score_and_result() {
        let record = Record::new(&Position::start(), LOGIT, GameResult::Loss);
        assert!(near(Example::new(&record, 0.0).target, 0.0));
        let score = Example::new(&record, 1.0).target;
        assert!(near(score, 0.731_058_6), "{score}");
        assert!(near(Example::new(&record, 0.5).target, score / 2.0));
    }

    #[test]
    fn every_piece_is_one_input_in_each_view() {
        let position: Position = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1".parse().unwrap();
        let example = Example::new(&Record::new(&position, 0, GameResult::Draw), 0.0);
        let views: Vec<Vec<usize>> = example.views().map(Iterator::collect).collect();
        assert_eq!(views.len(), 2);
        assert!(views.iter().all(|view| view.len() == 3));
        // White sees its own king on e1 as its first input.
        assert_eq!(views[1][0], 5 * 64 + 4);
    }
}
