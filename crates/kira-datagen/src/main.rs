// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Generates training data. `kira-datagen --help` lists what it takes.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::num::NonZero;
use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use clap::Parser;
use kira_datagen::{GameSettings, generate, write_records};
use kira_net::Network;

/// Generates training data by playing Calvin against itself.
#[derive(Parser)]
struct Options {
    /// The file to write.
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    /// How many games to play.
    #[arg(long, value_name = "N")]
    games: u32,
    /// Decides how the games begin.
    #[arg(long, value_name = "N", default_value_t = 1)]
    seed: u64,
    /// How many positions to look at for each move.
    #[arg(long, value_name = "N", default_value_t = 2000)]
    nodes: u64,
    /// How many games to play at once.
    #[arg(long, value_name = "N", default_value_t = processors())]
    threads: NonZero<usize>,
    /// The network that plays. Without one, a random one does.
    #[arg(long, value_name = "FILE")]
    network: Option<PathBuf>,
}

fn processors() -> NonZero<usize> {
    thread::available_parallelism().unwrap_or(NonZero::<usize>::MIN)
}

fn main() -> Result<(), Box<dyn Error>> {
    let Options {
        out,
        games,
        seed,
        nodes,
        threads,
        network,
    } = Options::parse();
    let network = match network {
        Some(path) => Network::from_bytes(&fs::read(path)?)?,
        None => Network::random(1),
    };

    let start = Instant::now();
    let data = generate(&network, GameSettings { nodes }, seed, games, threads)?;
    write_records(BufWriter::new(File::create(&out)?), &data.records)?;
    let (count, decided) = (data.records.len(), data.decided);
    writeln!(
        io::stdout(),
        "{games} games, {decided} decided, {count} positions in {:.1} s, written to {}",
        start.elapsed().as_secs_f64(),
        out.display(),
    )?;
    Ok(())
}
