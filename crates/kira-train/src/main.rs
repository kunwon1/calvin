// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trains a network. `kira-train --help` lists what it takes.

use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Instant;

use clap::Parser;
use kira_datagen::RecordFiles;
use kira_train::{Lessons, TrainSettings, export, largest_difference, train};

/// One position in this many is kept aside to check against, but no more than
/// so many. That is enough to tell epochs apart, and they stay in memory.
const KEPT_ASIDE: u64 = 20;
const MOST_KEPT_ASIDE: u64 = 2_000_000;

/// Trains Kira on the processor.
#[derive(Parser)]
struct Options {
    /// The training data. Several files can have commas between them.
    #[arg(long, value_name = "FILES", required = true, value_delimiter = ',')]
    data: Vec<PathBuf>,
    /// The network to write.
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    /// Decides the numbers training starts from and the order of positions.
    #[arg(long, value_name = "N", default_value_t = TrainSettings::default().seed)]
    seed: u64,
    /// How many times to go through the data.
    #[arg(long, value_name = "N", default_value_t = TrainSettings::default().epochs)]
    epochs: u16,
    /// How many positions to look at before changing the weights.
    #[arg(long, value_name = "N", default_value_t = TrainSettings::default().batch)]
    batch: u16,
    /// How far to move the weights at first.
    #[arg(long, value_name = "X", default_value_t = TrainSettings::default().rate)]
    rate: f32,
    /// How far at the end, as a share of the rate at first.
    #[arg(long, value_name = "X", default_value_t = TrainSettings::default().last_rate)]
    last_rate: f32,
    /// How many positions to put in random order at a time. Memory holds twice
    /// as many, at 32 bytes each. Fewer than there are teaches a little less.
    #[arg(long, value_name = "N", default_value_t = TrainSettings::default().pool)]
    pool: u32,
    /// How much to learn from the search's score rather than from the result,
    /// from 0 to 1.
    #[arg(long, value_name = "X", default_value_t = Lessons::default().score_share)]
    score_share: f32,
    /// How much of a result is left for each move the game still went on for.
    #[arg(long, value_name = "X", default_value_t = Lessons::default().fade)]
    fade: f32,
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = Options::parse();
    let settings = TrainSettings {
        seed: options.seed,
        epochs: options.epochs,
        batch: options.batch,
        rate: options.rate,
        last_rate: options.last_rate,
        pool: options.pool,
        lessons: Lessons {
            score_share: options.score_share,
            fade: options.fade,
        },
    };

    let mut training = RecordFiles::default();
    for path in &options.data {
        let added = training.add(path);
        added.map_err(|error| format!("{}: {error}", path.display()))?;
    }
    // The last games go aside, not random positions: positions from one game
    // are so alike that seeing some would give away the others.
    let kept = (training.count() / KEPT_ASIDE).min(MOST_KEPT_ASIDE);
    let validation = training.take_last(kept)?;
    let mut output = io::stdout();
    writeln!(
        output,
        "{} positions to train on, {kept} kept aside",
        training.count()
    )?;

    let start = Instant::now();
    let model = train(training, &validation, &settings, |report| {
        // Nobody watching is no reason to stop training.
        let _ = writeln!(
            io::stdout(),
            "epoch {}: loss {:.5}, on positions kept aside {:.5}, {:.0} s",
            report.epoch,
            report.training_loss,
            report.validation_loss,
            start.elapsed().as_secs_f64(),
        );
    })?;
    let network = export(&model)?;
    let sample = validation.get(..1000).unwrap_or(&validation);
    let difference = largest_difference(&model, &network, sample);
    fs::write(&options.out, network.to_bytes())?;
    writeln!(
        output,
        "written to {}; rounding changes evaluations by at most {difference:.1}",
        options.out.display(),
    )?;
    Ok(())
}
