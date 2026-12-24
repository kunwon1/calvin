// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Training: showing the network positions until it predicts them well.

use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;

use calvin_core::Rng;
use kira_datagen::{DataError, Record};
use rayon::prelude::*;

use crate::adam::Adam;
use crate::example::{Example, Lessons};
use crate::export::{most_input_weight, most_output_weight};
use crate::math::single::pow;
use crate::model::Model;
use crate::positions::Positions;

/// Into how many parts each batch is split. As many threads as the computer
/// has take them in turn, so more processors than this are no use.
///
/// This is fixed, not the number of processors, because adding fractions in a
/// different order gives slightly different sums.
const PARTS: usize = 32;

/// How many positions that follow each other are read together. They are from
/// a few dozen games.
const PIECE: u64 = 4096;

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
    /// How many positions to put in random order at a time, and so to hold in
    /// memory, twice over, at 32 bytes each. If there are more positions than
    /// this, training learns a little less from them.
    pub pool: u32,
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
            // 4 GB.
            pool: 1 << 27,
            lessons: Lessons::default(),
        }
    }
}

/// How well training is going.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpochReport {
    /// Which time through the positions this was, from 1.
    pub epoch: u16,
    /// The average loss on the positions trained on, each measured just before
    /// the network learnt from it.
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
/// The same data and settings give the same network, on any computer.
///
/// # Errors
///
/// Fails if the positions cannot be read.
pub fn train(
    mut training: impl Positions + Send,
    validation: &[Record],
    settings: &TrainSettings,
    mut report: impl FnMut(&EpochReport),
) -> Result<Model, DataError> {
    let mut model = Model::random(settings.seed);
    let mut adam = Adam::new();
    let mut parts = vec![Model::zero(); PARTS];
    let mut best = (f64::INFINITY, model.clone());
    let steps = f32::from(settings.epochs.saturating_sub(1).max(1));
    // The next pool is read while this one is trained on.
    thread::scope(|scope| {
        let (sender, pools) = sync_channel(0);
        scope.spawn(move || send_pools(&mut training, settings, &sender));
        let mut epoch = 0;
        let (mut total, mut seen) = (0.0, 0);
        for pool in pools {
            let rate = settings.rate * pow(settings.last_rate, f32::from(epoch) / steps);
            let Pool { records, is_last } = pool?;
            for batch in records.chunks(usize::from(settings.batch.max(1))) {
                total += batch_gradient(&model, batch, settings.lessons, &mut parts);
                let share = 1.0 / f32::from(u16::try_from(batch.len()).unwrap_or(u16::MAX));
                adam.step(&mut model, &parts, share, rate);
                keep_exportable(&mut model);
            }
            seen += records.len();
            if !is_last {
                continue;
            }
            epoch += 1;
            let validation_loss = loss(&model, validation, settings.lessons);
            report(&EpochReport {
                epoch,
                training_loss: total / count(seen),
                validation_loss,
            });
            (total, seen) = (0.0, 0);
            if validation_loss < best.0 || validation.is_empty() {
                best = (validation_loss, model.clone());
            }
        }
        Ok(best.1)
    })
}

/// A share of the positions, in random order.
struct Pool {
    records: Vec<Record>,
    /// Whether the epoch ends with it.
    is_last: bool,
}

/// Reads the positions in a new random order for every epoch.
///
/// Memory may not hold them all, so pieces from random places make a pool, and
/// the pool is put in random order. If the pool holds everything, any order is
/// as likely as any other.
fn send_pools(
    training: &mut impl Positions,
    settings: &TrainSettings,
    pools: &SyncSender<Result<Pool, DataError>>,
) {
    let mut rng = Rng::new(settings.seed);
    let mut pieces: Vec<u64> = (0..training.count().div_ceil(PIECE)).collect();
    let at_once = usize::try_from(u64::from(settings.pool) / PIECE).unwrap_or(usize::MAX);
    for _ in 0..settings.epochs {
        shuffle(&mut pieces, &mut rng);
        let mut left = &mut pieces[..];
        loop {
            let (chosen, rest) = left.split_at_mut(at_once.max(1).min(left.len()));
            left = rest;
            // The pool gets its own order below; this one is quicker to read.
            chosen.sort_unstable();
            let pool = read_pool(training, chosen).map(|mut records| {
                shuffle(&mut records, &mut rng);
                let is_last = left.is_empty();
                Pool { records, is_last }
            });
            let failed = pool.is_err();
            // Training may have stopped, and then nobody is listening.
            if pools.send(pool).is_err() || failed {
                return;
            }
            if left.is_empty() {
                break;
            }
        }
    }
}

fn read_pool(training: &mut impl Positions, pieces: &[u64]) -> Result<Vec<Record>, DataError> {
    let count = training.count();
    let mut records = Vec::new();
    for piece in pieces {
        let start = piece * PIECE;
        training.read(start..(start + PIECE).min(count), &mut records)?;
    }
    Ok(records)
}

/// The average loss over some positions, or 0 if there are none.
#[must_use]
pub fn loss(model: &Model, records: &[Record], lessons: Lessons) -> f64 {
    let parts = records.par_chunks(part_size(records));
    let sums = parts.map(|part| -> f64 {
        let examples = part.iter().map(|record| Example::new(record, lessons));
        examples.map(|example| model.loss(&example)).sum()
    });
    let sums: Vec<f64> = sums.collect();
    sums.iter().sum::<f64>() / count(records.len())
}

/// The gradient of the loss on a batch, spread over `parts`, which must be
/// added up. Returns the loss added up over the batch.
fn batch_gradient(model: &Model, batch: &[Record], lessons: Lessons, parts: &mut [Model]) -> f64 {
    let size = part_size(batch);
    let work = parts.par_iter_mut().enumerate().map(|(place, gradient)| {
        gradient.clear();
        // A small batch may not have enough for every part.
        let part = batch.chunks(size).nth(place).unwrap_or(&[]);
        let examples = part.iter().map(|record| Example::new(record, lessons));
        examples
            .map(|example| model.add_gradient(&example, gradient))
            .sum()
    });
    let losses: Vec<f64> = work.collect();
    losses.iter().sum()
}

fn part_size(records: &[Record]) -> usize {
    records.len().div_ceil(PARTS).max(1)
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
    use std::ops::Range;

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
        let model = train(&lessons(1)[..], &lessons(2), &settings(), |report| {
            reports.push(*report);
        });
        let model = model.unwrap();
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
        assert!(answer(ahead) > 0.2, "{}", answer(ahead));
        assert!(answer(behind) < -0.2, "{}", answer(behind));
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
        let model = model.unwrap();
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
        let run = || train(&lessons[..], &[], &few, |_| {}).unwrap();
        let first = run();
        assert_eq!(first, run());
        // Nor does the number of threads matter.
        let one = rayon::ThreadPoolBuilder::new().num_threads(1);
        assert_eq!(first, one.build().unwrap().install(run));
    }

    /// CI runs this on every system. The number changes only when the training
    /// itself does, or the games in `lessons`.
    #[test]
    fn every_computer_gets_the_same_network() {
        let few = TrainSettings {
            epochs: 2,
            ..settings()
        };
        let model = train(&lessons(3)[..], &[], &few, |_| {}).unwrap();
        let bits = model.layers().flatten().map(|weight| weight.to_bits());
        let mix = |sum: u64, bits| sum.wrapping_mul(31).wrapping_add(u64::from(bits));
        assert_eq!(bits.fold(0, mix), 16_716_613_489_622_883_355);
    }

    #[test]
    fn no_positions_is_not_a_disaster() {
        let model = train(&[][..], &[], &settings(), |report| {
            assert!(report.training_loss.abs() < 1e-12);
        });
        assert_eq!(model.unwrap(), Model::random(1));
    }

    /// Every position comes once an epoch, however small the pools.
    #[test]
    fn small_pools_hold_everything_once() {
        let mut lessons = lessons(6);
        lessons.extend(lessons.clone());
        let count = u64::try_from(lessons.len()).unwrap();
        assert!(count > 2 * PIECE && !count.is_multiple_of(PIECE), "{count}");
        let settings = TrainSettings {
            epochs: 2,
            pool: 1,
            ..settings()
        };
        let (sender, pools) = sync_channel(100);
        send_pools(&mut &lessons[..], &settings, &sender);
        drop(sender);
        let pools: Vec<Pool> = pools.into_iter().map(Result::unwrap).collect();
        let last: Vec<bool> = pools.iter().map(|pool| pool.is_last).collect();
        assert_eq!(last, [false, false, true, false, false, true]);
        let sorted = |mut records: Vec<Record>| {
            records.sort_unstable_by_key(|record| record.to_bytes());
            records
        };
        let together = |pools: &[Pool]| -> Vec<Record> {
            let records = pools.iter().flat_map(|pool| &pool.records);
            records.copied().collect()
        };
        let (first, second) = (together(&pools[..3]), together(&pools[3..]));
        assert_ne!(first, second);
        let all = sorted(lessons);
        assert_eq!(sorted(first), all);
        assert_eq!(sorted(second), all);
    }

    /// Positions that cannot be read after the first piece.
    struct Broken;

    impl Positions for Broken {
        fn count(&self) -> u64 {
            3 * PIECE
        }

        fn read(&mut self, range: Range<u64>, into: &mut Vec<Record>) -> Result<(), DataError> {
            if range.start > 0 {
                return Err(DataError::CutShort);
            }
            into.extend(&lessons(7)[..100]);
            Ok(())
        }
    }

    #[test]
    fn unreadable_positions_stop_training() {
        for pool in [1, 1 << 20] {
            let settings = TrainSettings { pool, ..settings() };
            let trained = train(Broken, &[], &settings, |_| {});
            assert!(matches!(trained, Err(DataError::CutShort)));
        }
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
