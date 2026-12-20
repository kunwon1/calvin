// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trains a network:
//! `kira-train data=FILE out=FILE seed=N epochs=N batch=N rate=X last-rate=X
//! score-share=X fade=X`.
//!
//! Only `data` and `out` are needed. Several data files can be given with
//! commas between them.

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::time::Instant;

use kira_datagen::{Arguments, read_records};
use kira_train::{Lessons, TrainSettings, export, largest_difference, train};

/// One position in this many is kept aside to check against.
const KEPT_ASIDE: usize = 20;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = Arguments::new(env::args().skip(1))?;
    let data: String = arguments.need("data")?;
    let out: String = arguments.need("out")?;
    let default = TrainSettings::default();
    let settings = TrainSettings {
        seed: arguments.take("seed")?.unwrap_or(default.seed),
        epochs: arguments.take("epochs")?.unwrap_or(default.epochs),
        batch: arguments.take("batch")?.unwrap_or(default.batch),
        rate: arguments.take("rate")?.unwrap_or(default.rate),
        last_rate: arguments.take("last-rate")?.unwrap_or(default.last_rate),
        lessons: Lessons {
            score_share: arguments
                .take("score-share")?
                .unwrap_or(default.lessons.score_share),
            fade: arguments.take("fade")?.unwrap_or(default.lessons.fade),
        },
    };
    arguments.finish()?;

    let mut records = Vec::new();
    for path in data.split(',') {
        records.extend(read_records(File::open(path)?)?);
    }
    // The last games go aside, not random positions: positions from one game
    // are so alike that seeing some would give away the others.
    let kept = records.len() / KEPT_ASIDE;
    let (training, validation) = records.split_at(records.len() - kept);
    let mut output = io::stdout();
    writeln!(
        output,
        "{} positions to train on, {kept} kept aside",
        training.len()
    )?;

    let start = Instant::now();
    let model = train(training, validation, &settings, |report| {
        // Nobody watching is no reason to stop training.
        let _ = writeln!(
            io::stdout(),
            "epoch {}: loss {:.5}, on positions kept aside {:.5}, {:.0} s",
            report.epoch,
            report.training_loss,
            report.validation_loss,
            start.elapsed().as_secs_f64(),
        );
    });
    let network = export(&model)?;
    let sample = validation.get(..1000).unwrap_or(validation);
    let difference = largest_difference(&model, &network, sample);
    fs::write(&out, network.to_bytes())?;
    writeln!(
        output,
        "written to {out}; rounding changes evaluations by at most {difference:.1}"
    )?;
    Ok(())
}
