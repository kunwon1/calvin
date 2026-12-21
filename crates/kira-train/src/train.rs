// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Training: showing the network positions until it predicts them well.

use std::{panic, thread};

use calvin_core::Rng;
use kira_datagen::Record;

use crate::adam::Adam;
use crate::example::{Example, Lessons};
use crate::export::{most_input_weight, most_output_weight};
use crate::math::single::pow;
use crate::model::Model;

/// Into how many parts each batch is split, one thread for each.
///
/// This is fixed, not the number of processors, because adding fractions in a
/// different order gives slightly different sums.
const PARTS: usize = 6;

/// How to train.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainSettings {
    /// Decides the first weights and the order of the positions.
    pub seed: u64,
    /// How many times to go through all the positions.
    pub epochs: u16,
    /// How many positions to look at before changing the weights.
    pub batch: u16,
    /// How far to move the weights at first.
    pub rate: f32,
    /// How far at the end, as a share of `rate`. In between it drops evenly
    /// in proportion.
    pub last_rate: f32,
    /// What to teach.
    pub lessons: Lessons,
}

impl Default for TrainSettings {
    fn default() -> Self {
        Self {
            seed: 1,
            epochs: 20,
            batch: 4096,
            rate: 0.002,
            last_rate: 0.05,
            lessons: Lessons::default(),
        }
    }
}

/// How well training is going.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpochReport {
    /// Which time through the positions this was, from 1.
    pub epoch: u16,
    /// The average loss on the positions trained on, measured afterwards.
    pub training_loss: f64,
    /// The average loss on positions kept aside, which training never sees.
    pub validation_loss: f64,
}

/// Trains a network on `training` from random beginnings, and reports after
/// each epoch how it does, on `validation` too.
///
/// Returns the network from the epoch that did best on `validation`. Training
/// for longer than that only learns the training positions by heart. Without
/// any validation positions, the last epoch counts.
///
/// The same data and settings give the same network.
pub fn train(
    training: &[Record],
    validation: &[Record],
    settings: &TrainSettings,
    mut report: impl FnMut(&EpochReport),
) -> Model {
    let mut model = Model::random(settings.seed);
    let mut adam = Adam::new();
    let mut rng = Rng::new(settings.seed);
    let mut order: Vec<&Record> = training.iter().collect();
    let mut best = (f64::INFINITY, model.clone());
    let steps = f32::from(settings.epochs.saturating_sub(1).max(1));
    for epoch in 0..settings.epochs {
        shuffle(&mut order, &mut rng);
        let rate = settings.rate * pow(settings.last_rate, f32::from(epoch) / steps);
        for batch in order.chunks(usize::from(settings.batch.max(1))) {
            let gradient = batch_gradient(&model, batch, settings.lessons);
            adam.step(&mut model, &gradient, rate);
            keep_exportable(&mut model);
        }
        let validation_loss = loss(&model, validation, settings.lessons);
        report(&EpochReport {
            epoch: epoch + 1,
            training_loss: loss(&model, training, settings.lessons),
            validation_loss,
        });
        if validation_loss < best.0 || validation.is_empty() {
            best = (validation_loss, model.clone());
        }
    }
    best.1
}

/// The average loss over some positions, or 0 if there are none.
#[must_use]
pub fn loss(model: &Model, records: &[Record], lessons: Lessons) -> f64 {
    let sums = in_parts(records, |part| -> f64 {
        let examples = part.iter().map(|record| Example::new(record, lessons));
        examples.map(|example| model.loss(&example)).sum()
    });
    sums.iter().sum::<f64>() / count(records.len())
}

/// The average gradient over a batch.
fn batch_gradient(model: &Model, batch: &[&Record], lessons: Lessons) -> Model {
    let parts = in_parts(batch, |part| {
        let mut gradient = Model::zero();
        for record in part {
            model.add_gradient(&Example::new(record, lessons), &mut gradient);
        }
        gradient
    });
    let mut total = Model::zero();
    let share = 1.0 / f32::from(u16::try_from(batch.len()).unwrap_or(u16::MAX).max(1));
    for part in &parts {
        total.add_share(part, share);
    }
    total
}

/// Does some work on each part of a list at the same time.
fn in_parts<T: Sync, R: Send>(items: &[T], work: impl Fn(&[T]) -> R + Sync) -> Vec<R> {
    let size = items.len().div_ceil(PARTS).max(1);
    thread::scope(|scope| {
        let work = &work;
        let threads: Vec<_> = items
            .chunks(size)
            .map(|part| scope.spawn(move || work(part)))
            .collect();
        threads
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|bug| panic::resume_unwind(bug))
            })
            .collect()
    })
}

fn count(number: usize) -> f64 {
    f64::from(u32::try_from(number).unwrap_or(u32::MAX).max(1))
}

/// Keeps every weight within what the exported integers can hold.
fn keep_exportable(model: &mut Model) {
    let (inputs, outputs) = (most_input_weight(), most_output_weight());
    let first = model.inputs.iter_mut().chain([&mut model.biases]);
    for weight in first.flatten() {
        *weight = weight.clamp(-inputs, inputs);
    }
    for weight in model.outputs.iter_mut().flatten() {
        *weight = weight.clamp(-outputs, outputs);
    }
}

/// Puts a list in random order: each place in turn gets one of the items that
/// are left.
fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for end in (1..=items.len()).rev() {
        let left = u64::try_from(end).unwrap_or(u64::MAX);
        if let Ok(chosen) = usize::try_from(rng.next_u64() % left) {
            items.swap(chosen, end - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::{Colour, PieceKind, Position};
    use kira_datagen::GameResult;

    /// Positions from random games in which whoever has more queens "wins".
    fn lessons(seed: u64) -> Vec<Record> {
        let mut rng = Rng::new(seed);
        let mut records = Vec::new();
        for _ in 0..60 {
            let mut position = Position::start();
            for _ in 0..100 {
                let moves = position.legal_moves();
                let Some(&mv) = rng.choose(&moves) else {
                    break;
                };
                position.make(mv);
                let queens = |colour: Colour| position.pieces(colour, PieceKind::Queen).count();
                let us = position.side_to_move();
                let result = match queens(us).cmp(&queens(us.opponent())) {
                    std::cmp::Ordering::Less => GameResult::Loss,
                    std::cmp::Ordering::Equal => GameResult::Draw,
                    std::cmp::Ordering::Greater => GameResult::Win,
                };
                records.push(Record::new(&position, 0, result, 0));
            }
        }
        records
    }

    fn settings() -> TrainSettings {
        TrainSettings {
            epochs: 8,
            batch: 128,
            rate: 0.01,
            lessons: Lessons {
                score_share: 0.0,
                fade: 1.0,
            },
            ..TrainSettings::default()
        }
    }

    #[test]
    fn learns_a_rule_it_was_never_told() {
        let mut reports = Vec::new();
        let model = train(&lessons(1), &lessons(2), &settings(), |report| {
            reports.push(*report);
        });
        let (first, last) = (reports[0], reports[7]);
        assert_eq!(last.epoch, 8);
        assert!(last.training_loss < first.training_loss);
        assert!(last.validation_loss < first.validation_loss, "{reports:?}");

        let answer = |text: &str| {
            let position: Position = text.parse().unwrap();
            let record = Record::new(&position, 0, GameResult::Draw, 0);
            model.answer(&Example::new(&record, Lessons::default()))
        };
        let ahead = "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let behind = "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1";
        assert!(answer(ahead) > 0.3, "{}", answer(ahead));
        assert!(answer(behind) < -0.3, "{}", answer(behind));
    }

    #[test]
    fn keeps_the_best_epoch() {
        // So few positions, and so large steps, that it soon overfits.
        let (few, others) = (&lessons(4)[..200], lessons(5));
        let settings = TrainSettings {
            epochs: 12,
            batch: 32,
            rate: 0.05,
            ..settings()
        };
        let mut losses = Vec::new();
        let model = train(few, &others, &settings, |report| {
            losses.push(report.validation_loss);
        });
        let best = losses.iter().copied().fold(f64::INFINITY, f64::min);
        assert!((loss(&model, &others, settings.lessons) - best).abs() < 1e-12);
        assert!(losses[11] > best, "{losses:?}");
    }

    #[test]
    fn training_repeats_exactly() {
        let lessons = lessons(3);
        let few = TrainSettings {
            epochs: 2,
            ..settings()
        };
        let run = || train(&lessons, &[], &few, |_| {});
        assert_eq!(run(), run());
    }

    #[test]
    fn no_positions_is_not_a_disaster() {
        let model = train(&[], &[], &settings(), |report| {
            assert!(report.training_loss.abs() < 1e-12);
        });
        assert_eq!(model, Model::random(1));
    }

    #[test]
    fn weights_stay_exportable() {
        let mut model = Model::zero();
        model.biases[3] = 1000.0;
        model.outputs[0][3] = -1000.0;
        keep_exportable(&mut model);
        assert!(crate::export(&model).is_ok());
    }

    #[test]
    fn shuffling_keeps_everything() {
        let mut items: Vec<u32> = (0..100).collect();
        shuffle(&mut items, &mut Rng::new(1));
        assert!(!items.is_sorted());
        items.sort_unstable();
        assert_eq!(items, (0..100).collect::<Vec<_>>());
    }
}
