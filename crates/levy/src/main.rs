// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs learning rounds, or a match between two builds of the engine.
//!
//! `levy match name=NAME new=PROGRAM old=PROGRAM tc=8+0.08 hash=16 threads=1
//! elo0=0 elo1=10 games=N at-once=N seed=N about=TEXT` plays on the clock and
//! writes `results/NAME.txt`. Only the first three are needed. Bounds of 0 and
//! 10 ask whether the new build is better, -5 and 0 whether it is no worse.
//! Nothing else should be running on the computer. Games that both sides see
//! as over are ended early, unless `adjudicate=no`.
//!
//! `levy centipawns name=NAME games=RECORD player=New about=TEXT` finds what
//! the scores of one player in recorded games are worth.
//!
//! Learning rounds:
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
use levy::{Bounds, Build, Contest, Duel, Folders, Plan, Tally, play, run_round};

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1).peekable();
    if arguments.next_if(|first| first == "match").is_some() {
        hold_match(Arguments::new(arguments)?)
    } else if arguments.next_if(|first| first == "centipawns").is_some() {
        find_centipawns(Arguments::new(arguments)?)
    } else {
        learn(Arguments::new(arguments)?)
    }
}

/// Plays one match between two builds and writes down the result.
fn hold_match(mut arguments: Arguments) -> Result<(), Box<dyn Error>> {
    let name = plain_name(&mut arguments)?;
    let root = env::current_dir()?;
    let openings = arguments.take("openings")?;
    let openings = openings.unwrap_or_else(|| "openings/8moves_v3.pgn".to_string());
    let work = root.join("target/levy");
    let duel = Duel {
        runner: runner(),
        new: root.join(arguments.need::<String>("new")?),
        old: root.join(arguments.need::<String>("old")?),
        openings: root.join(&openings),
        clock: arguments
            .take("tc")?
            .unwrap_or_else(|| "8+0.08".to_string()),
        hash: arguments.take("hash")?.unwrap_or(16),
        threads: arguments.take("threads")?.unwrap_or(1),
        bounds: Bounds {
            low: arguments.take("elo0")?.unwrap_or(0.0),
            high: arguments.take("elo1")?.unwrap_or(10.0),
        },
        most_games: arguments.take("games")?.unwrap_or(20_000),
        at_once: arguments.take("at-once")?.unwrap_or_else(games_at_once),
        seed: arguments.take("seed")?.unwrap_or(1),
        adjudicate: match arguments.take::<String>("adjudicate")?.as_deref() {
            None | Some("yes") => true,
            Some("no") => false,
            Some(other) => return Err(format!("adjudicate={other} must be yes or no").into()),
        },
        record: work.join(format!("{name}.pgn")),
    };
    let about: Option<String> = arguments.take("about")?;
    arguments.finish()?;

    let new = Build::examine(&duel.new, duel.hash, duel.threads)?;
    say(&format!("new: {new}"));
    let old = Build::examine(&duel.old, duel.hash, duel.threads)?;
    say(&format!("old: {old}"));
    fs::create_dir_all(&work)?;
    fs::create_dir_all(root.join("results"))?;
    let context = format!(
        "{}computer: {} {}, {} processors\n{}",
        about.map_or(String::new(), |about| format!("about: {about}\n")),
        env::consts::OS,
        env::consts::ARCH,
        processors(),
        context(&duel.runner, &openings)?,
    );
    let result = root.join("results").join(format!("{name}.txt"));
    say(&duel.report([&new, &old], &context, &result, Duel::play)?);
    Ok(())
}

/// What to call a result, which is also the name of its file.
fn plain_name(arguments: &mut Arguments) -> Result<String, Box<dyn Error>> {
    let name: String = arguments.need("name")?;
    if name.contains(['/', '\\', '.']) {
        return Err(format!("name={name} must be a plain name, not a path").into());
    }
    Ok(name)
}

/// Finds the score with an even chance of winning and writes it down, with
/// the table it was found from.
fn find_centipawns(mut arguments: Arguments) -> Result<(), Box<dyn Error>> {
    let name = plain_name(&mut arguments)?;
    let games: String = arguments.need("games")?;
    let player = arguments.take("player")?;
    let player = player.unwrap_or_else(|| "New".to_string());
    let about: Option<String> = arguments.take("about")?;
    arguments.finish()?;

    let tally = Tally::of_games(&fs::read_to_string(&games)?, &player);
    let scale = tally
        .scale()
        .ok_or("these games do not show what a score is worth")?;
    let found = format!(
        "even chance of winning: at a score of {:.1}\n\
         spread: the odds of winning grow e times every {:.1}\n\
         {}games: {}, git blob {}, scores given by {player}",
        scale.even,
        scale.spread,
        about.map_or(String::new(), |about| format!("about: {about}\n")),
        Path::new(&games).file_name().unwrap_or_default().display(),
        said_by(Path::new("git"), &["hash-object", "--no-filters", &games])?,
    );
    say(&found);
    let folder = env::current_dir()?.join("results");
    fs::create_dir_all(&folder)?;
    let mut file = fs::File::create_new(folder.join(format!("{name}.txt")))?;
    write!(
        file,
        "{found}\n\nEvery game counts once, spread over the scores in it.\n\
         score games wins\n{tally}"
    )?;
    Ok(())
}

/// The fastchess program.
fn runner() -> PathBuf {
    env::var_os("FASTCHESS").map_or_else(|| "fastchess".into(), PathBuf::from)
}

fn processors() -> NonZero<usize> {
    thread::available_parallelism().unwrap_or(NonZero::<usize>::MIN)
}

/// One processor is left for fastchess itself.
fn games_at_once() -> usize {
    (processors().get() - 1).max(1)
}

/// Lines for a result that say which runner and openings were used.
fn context(runner: &Path, openings: &str) -> Result<String, Box<dyn Error>> {
    Ok(format!(
        "runner: {}\nopenings: {openings}, git blob {}\n",
        said_by(runner, &["-version"])?,
        said_by(Path::new("git"), &["hash-object", "--no-filters", openings])?,
    ))
}

fn say(line: &str) {
    // Nobody watching is no reason to stop.
    let _ = writeln!(io::stdout(), "{line}");
}

/// Runs learning rounds.
fn learn(mut arguments: Arguments) -> Result<(), Box<dyn Error>> {
    let rounds: u32 = arguments.take("rounds")?.unwrap_or(1);
    let default = TrainSettings::default();
    let mut plan = Plan {
        games: arguments.take("games")?.unwrap_or(6000),
        nodes: arguments.take("nodes")?.unwrap_or(2000),
        threads: arguments.take("threads")?.unwrap_or_else(processors),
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
    let runner = runner();
    plan.context = format!(
        "{}source: git tree {} of crates{}\n",
        context(&runner, &openings)?,
        // This names the exact source code, whether it is committed yet or
        // not: compare with `git rev-parse COMMIT:crates`.
        said_by(Path::new("git"), &["write-tree", "--prefix=crates/"])?,
        if said_by(Path::new("git"), &["diff", "--name-only", "--", "crates"])?.is_empty() {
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
        at_once: games_at_once(),
        seed: number,
        record: folders.work.join(format!("round-{number:03}.pgn")),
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
fn said_by(program: &Path, arguments: &[&str]) -> io::Result<String> {
    let output = Command::new(program).args(arguments).output()?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
