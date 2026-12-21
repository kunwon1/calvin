// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the network is shown, and what it should answer.

use kira_datagen::{GameResult, Record};
use kira_net::{LOGIT, input};

use crate::math::single::{exp, pow};

/// What to teach: how to turn what is known about a position into a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lessons {
    /// How much of the target comes from the search's score, from 0 to 1. The
    /// rest comes from the result of the game.
    pub score_share: f32,
    /// How much of a result is left for each move by either side the game
    /// still went on for. Just below 1, it makes a win soon worth a little
    /// more than a win far off, which is what finishing a game takes. With 1,
    /// all wins are the same.
    pub fade: f32,
}

impl Default for Lessons {
    fn default() -> Self {
        Self {
            score_share: 0.5,
            fade: 0.998,
        }
    }
}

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
    #[must_use]
    pub fn new(record: &Record, lessons: Lessons) -> Self {
        let us = record.side_to_move();
        let mut inputs = [[0; 32]; 2];
        for (view, viewer) in inputs.iter_mut().zip([us, us.opponent()]) {
            for (place, (piece, square)) in view.iter_mut().zip(record.pieces()) {
                *place = u16::try_from(input(piece, square, viewer)).unwrap_or(0);
            }
        }
        let result = match record.result() {
            GameResult::Loss => -0.5,
            GameResult::Draw => 0.0,
            GameResult::Win => 0.5,
        };
        let result = 0.5 + result * pow(lessons.fade, f32::from(record.plies_left()));
        let score = chances(f32::from(record.score()) / f32::from(LOGIT));
        Self {
            inputs,
            count: record.pieces().count(),
            target: lessons.score_share * score + (1.0 - lessons.score_share) * result,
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
    1.0 / (1.0 + exp(-logit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::Position;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    fn target(result: GameResult, plies_left: u16, score_share: f32, fade: f32) -> f32 {
        let record = Record::new(&Position::start(), LOGIT, result, plies_left);
        Example::new(&record, Lessons { score_share, fade }).target
    }

    #[test]
    fn targets_mix_score_and_result() {
        assert!(near(target(GameResult::Loss, 80, 0.0, 1.0), 0.0));
        let score = target(GameResult::Loss, 80, 1.0, 1.0);
        assert!(near(score, 0.731_058_6), "{score}");
        assert!(near(target(GameResult::Loss, 80, 0.5, 1.0), score / 2.0));
    }

    #[test]
    fn sooner_wins_are_better_and_later_losses_too() {
        let faded = |result, plies_left| target(result, plies_left, 0.0, 0.99);
        assert!(near(faded(GameResult::Win, 0), 1.0));
        assert!(near(faded(GameResult::Win, 1), 0.995));
        assert!(faded(GameResult::Win, 10) > faded(GameResult::Win, 40));
        assert!(faded(GameResult::Win, 600) > 0.5);
        assert!(faded(GameResult::Loss, 10) < faded(GameResult::Loss, 40));
        assert!(near(faded(GameResult::Draw, 40), 0.5));
    }

    #[test]
    fn every_piece_is_one_input_in_each_view() {
        let position: Position = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1".parse().unwrap();
        let example = Example::new(
            &Record::new(&position, 0, GameResult::Draw, 9),
            Lessons::default(),
        );
        let views: Vec<Vec<usize>> = example.views().map(Iterator::collect).collect();
        assert_eq!(views.len(), 2);
        assert!(views.iter().all(|view| view.len() == 3));
        // White sees its own king on e1 as its first input.
        assert_eq!(views[1][0], 5 * 64 + 4);
    }
}
