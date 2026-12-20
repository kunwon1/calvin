// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs learning rounds:
//! `levy rounds=N games=N nodes=N window=N epochs=N rate=X score-share=X
//! fade=X match-nodes=N match-games=N threads=N`.
//!
//! Run it from the top folder of the repository, after building everything
//! with `cargo build --release`. fastchess must be on the `PATH`, or named by
//! the `FASTCHESS` variable.

use std::error::Error;
use std::io::{self, Write};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, thread};

use kira_datagen::Arguments;
use kira_train::{Lessons, TrainSettings};
use levy::{Contest, Folders, Plan, play, run_round};

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = Arguments::new(env::args().skip(1))?;
    let processors = thread::available_parallelism().unwrap_or(NonZero::<usize>::MIN);
    let rounds: u32 = arguments.take("rounds")?.unwrap_or(1);
    let default = TrainSettings::default();
    let mut plan = Plan {
        games: arguments.take("games")?.unwrap_or(6000),
        nodes: arguments.take("nodes")?.unwrap_or(2000),
        threads: arguments.take("threads")?.unwrap_or(processors),
        window: arguments
            .take("window")?
            .unwrap_or(NonZero::<u32>::MIN.saturating_add(3))
            .get(),
        training: TrainSettings {
            epochs: arguments.take("epochs")?.unwrap_or(10),
            rate: arguments.take("rate")?.unwrap_or(0.001),
            lessons: Lessons {
                score_share: arguments
                    .take("score-share")?
                    .unwrap_or(default.lessons.score_share),
                fade: arguments.take("fade")?.unwrap_or(default.lessons.fade),
            },
            ..default
        },
        endgames: 100,
        context: String::new(),
    };
    let match_nodes = arguments.take("match-nodes")?.unwrap_or(10_000);
    let match_games = arguments.take("match-games")?.unwrap_or(4000);
    let openings = arguments.take("openings")?;
    let openings = openings.unwrap_or_else(|| "openings/8moves_v3.pgn".to_string());
    arguments.finish()?;

    let root = env::current_dir()?;
    let folders = Folders {
        networks: root.join("networks"),
        results: root.join("results"),
        work: root.join("target/kira"),
    };
    for folder in [&folders.networks, &folders.results, &folders.work] {
        fs::create_dir_all(folder)?;
    }
    let engine = Path::new("target/release/calvin").with_extension(env::consts::EXE_EXTENSION);
    let runner = env::var_os("FASTCHESS").map_or_else(|| "fastchess".into(), PathBuf::from);
    plan.context = format!(
        "runner: {}\nopenings: {openings}, git blob {}\nsource: git tree {} of crates{}\n",
        output_of(&runner, &["-version"])?,
        output_of(
            Path::new("git"),
            &["hash-object", "--no-filters", &openings]
        )?,
        // This names the exact source code, whether it is committed yet or
        // not: compare with `git rev-parse COMMIT:crates`.
        output_of(Path::new("git"), &["write-tree", "--prefix=crates/"])?,
        if output_of(Path::new("git"), &["diff", "--name-only", "--", "crates"])?.is_empty() {
            ""
        } else {
            ", and changes since"
        },
    );
    let describe = |number: u32, new, old| Contest {
        runner: runner.clone(),
        engine: root.join(&engine),
        new,
        old,
        openings: root.join(&openings),
        nodes: match_nodes,
        most_games: match_games,
        // One processor is left for fastchess itself.
        at_once: (processors.get() - 1).max(1),
        seed: number,
        record: folders.work.join(format!("round-{number:03}.pgn")),
    };
    let say = |line: &str| {
        // Nobody watching is no reason to stop.
        let _ = writeln!(io::stdout(), "{line}");
    };
    for _ in 0..rounds {
        let report = run_round(&folders, &plan, describe, play, say)?;
        for line in &report.verdict.summary {
            say(&format!("  {line}"));
        }
        say(&match report.promoted {
            Some(number) => format!("round {}: kept as kira-{number}", report.number),
            None => format!("round {}: {}", report.number, report.verdict.decision),
        });
    }
    Ok(())
}

/// What a program prints, without the line break at the end.
fn output_of(program: &Path, arguments: &[&str]) -> io::Result<String> {
    let output = Command::new(program).args(arguments).output()?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
