// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Generates training data:
//! `kira-datagen out=FILE games=N seed=N nodes=N threads=N network=FILE`.
//!
//! Only `out` and `games` are needed. Without a network, a random one plays.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::num::NonZero;
use std::time::Instant;
use std::{env, thread};

use kira_datagen::{Arguments, GameSettings, generate, write_records};
use kira_net::Network;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = Arguments::new(env::args().skip(1))?;
    let out: String = arguments.need("out")?;
    let games = arguments.need("games")?;
    let seed = arguments.take("seed")?.unwrap_or(1);
    let nodes = arguments.take("nodes")?.unwrap_or(2000);
    let processors = thread::available_parallelism().unwrap_or(NonZero::<usize>::MIN);
    let threads = arguments.take("threads")?.unwrap_or(processors);
    let network = match arguments.take::<String>("network")? {
        Some(path) => Network::from_bytes(&fs::read(path)?)?,
        None => Network::random(1),
    };
    arguments.finish()?;

    let start = Instant::now();
    let data = generate(&network, GameSettings { nodes }, seed, games, threads)?;
    write_records(BufWriter::new(File::create(&out)?), &data.records)?;
    let (count, decided) = (data.records.len(), data.decided);
    writeln!(
        io::stdout(),
        "{games} games, {decided} decided, {count} positions in {:.1} s, written to {out}",
        start.elapsed().as_secs_f64(),
    )?;
    Ok(())
}
