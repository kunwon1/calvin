// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs learning rounds, or a match between two builds of the engine or two
//! networks.
//!
//! `levy --help` lists what it does, and `levy match --help` what a match
//! takes. That match plays on the clock and writes `results/NAME.txt`. Nothing
//! else should be running on the computer meanwhile.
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

use clap::{Args, Parser, Subcommand};
use kira_train::{Lessons, TrainSettings};
use levy::{Bounds, Build, Contest, Duel, Folders, Plan, Tally, play, run_round};

/// The published opening set.
const OPENINGS: &str = "openings/8moves_v3.pgn";

/// Tests Calvin by playing matches, and teaches Kira.
#[derive(Parser)]
struct Options {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Plays two builds of the engine against each other on the clock.
    Match(MatchOptions),
    /// Plays two networks against each other in the same engine, at a fixed
    /// number of positions a move.
    Networks(NetworkOptions),
    /// Finds what the scores of one player in recorded games are worth.
    Centipawns(CentipawnOptions),
    /// Runs learning rounds.
    Learn(LearnOptions),
}

#[derive(Args)]
struct MatchOptions {
    /// What to call the result, written to results/NAME.txt.
    #[arg(long, value_parser = plain_name)]
    name: String,
    /// The build being tested.
    #[arg(long, value_name = "PROGRAM")]
    new: PathBuf,
    /// The build it is measured against.
    #[arg(long, value_name = "PROGRAM")]
    old: PathBuf,
    /// What the match is about, for the result.
    #[arg(long, value_name = "TEXT")]
    about: Option<String>,
    /// Seconds for a game, and seconds more for every move.
    #[arg(long, value_name = "CLOCK", default_value = "8+0.08")]
    tc: String,
    /// Megabytes each side may remember positions in.
    #[arg(long, value_name = "N", default_value_t = 16)]
    hash: u32,
    /// Threads each side searches with.
    #[arg(long, value_name = "N", default_value_t = 1)]
    threads: u32,
    /// The test fails if the new build is no better than this. Bounds of 0
    /// and 10 ask whether it is better, -5 and 0 whether it is no worse.
    #[arg(
        long,
        value_name = "ELO",
        default_value_t = 0.0,
        allow_negative_numbers = true
    )]
    elo0: f64,
    /// The test passes if the new build is at least this much better.
    #[arg(
        long,
        value_name = "ELO",
        default_value_t = 10.0,
        allow_negative_numbers = true
    )]
    elo1: f64,
    /// When to give up.
    #[arg(long, value_name = "N", default_value_t = 20_000)]
    games: u32,
    /// How many games to play at once.
    #[arg(long, value_name = "N", default_value_t = games_at_once())]
    at_once: usize,
    /// Decides which openings are used.
    #[arg(long, value_name = "N", default_value_t = 1)]
    seed: u32,
    /// The openings to start games from.
    #[arg(long, value_name = "FILE", default_value = OPENINGS)]
    openings: String,
    /// Play on when both sides see a game as over.
    #[arg(long)]
    no_adjudication: bool,
}

#[derive(Args)]
struct NetworkOptions {
    /// What to call the result, written to results/NAME.txt.
    #[arg(long, value_parser = plain_name)]
    name: String,
    /// The network being tested.
    #[arg(long, value_name = "FILE")]
    new: PathBuf,
    /// The network it is measured against.
    #[arg(long, value_name = "FILE")]
    old: PathBuf,
    /// The engine both sides use, if not the one `cargo build --release` left.
    #[arg(long, value_name = "PROGRAM")]
    engine: Option<PathBuf>,
    /// What the match is about, for the result.
    #[arg(long, value_name = "TEXT")]
    about: Option<String>,
    /// Positions each side looks at for each move.
    #[arg(long, value_name = "N", default_value_t = 10_000)]
    nodes: u64,
    /// How many games to play. All of them are played.
    #[arg(long, value_name = "N", default_value_t = 8000)]
    games: u32,
    /// How many games to play at once.
    #[arg(long, value_name = "N", default_value_t = games_at_once())]
    at_once: usize,
    /// Decides which openings are used.
    #[arg(long, value_name = "N", default_value_t = 1)]
    seed: u32,
    /// The openings to start games from.
    #[arg(long, value_name = "FILE", default_value = OPENINGS)]
    openings: String,
}

#[derive(Args)]
struct CentipawnOptions {
    /// What to call the result, written to results/NAME.txt.
    #[arg(long, value_parser = plain_name)]
    name: String,
    /// The record of the games.
    #[arg(long, value_name = "FILE")]
    games: String,
    /// The player whose scores to look at.
    #[arg(long, default_value = "New")]
    player: String,
    /// What the games are, for the result.
    #[arg(long, value_name = "TEXT")]
    about: Option<String>,
}

#[derive(Args)]
struct LearnOptions {
    /// How many rounds to run.
    #[arg(long, value_name = "N", default_value_t = 1)]
    rounds: u32,
    /// Games to play for data in each round.
    #[arg(long, value_name = "N", default_value_t = 6000)]
    games: u32,
    /// Positions to look at for each move of those games.
    #[arg(long, value_name = "N", default_value_t = 2000)]
    nodes: u64,
    /// Threads to play them with.
    #[arg(long, value_name = "N", default_value_t = processors())]
    threads: NonZero<usize>,
    /// The first round whose data to train on, with all that came after it.
    /// Rounds 1 to 20 were played by a search with faults.
    #[arg(long, value_name = "N", default_value = "21")]
    since: NonZero<u32>,
    /// How many times to go through the data.
    #[arg(long, value_name = "N", default_value_t = 10)]
    epochs: u16,
    /// How far to move the weights at first.
    #[arg(long, value_name = "X", default_value_t = 0.001)]
    rate: f32,
    /// How much to learn from the search's score rather than from the result,
    /// from 0 to 1.
    #[arg(long, value_name = "X", default_value_t = Lessons::default().score_share)]
    score_share: f32,
    /// How much of a result is left for each move the game still went on for.
    #[arg(long, value_name = "X", default_value_t = Lessons::default().fade)]
    fade: f32,
    /// Positions each side looks at for each move of the match.
    #[arg(long, value_name = "N", default_value_t = 10_000)]
    match_nodes: u64,
    /// When to give up the match.
    #[arg(long, value_name = "N", default_value_t = 4000)]
    match_games: u32,
    /// The openings to start the match's games from.
    #[arg(long, value_name = "FILE", default_value = OPENINGS)]
    openings: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    match Options::parse().task {
        Task::Match(options) => hold_match(options),
        Task::Networks(options) => compare_networks(options),
        Task::Centipawns(options) => find_centipawns(&options),
        Task::Learn(options) => learn(&options),
    }
}

/// Plays one match between two builds and writes down the result.
fn hold_match(options: MatchOptions) -> Result<(), Box<dyn Error>> {
    let name = options.name;
    let root = env::current_dir()?;
    let work = root.join("target/levy");
    let duel = Duel {
        runner: runner(),
        new: root.join(options.new),
        old: root.join(options.old),
        openings: root.join(&options.openings),
        clock: options.tc,
        hash: options.hash,
        threads: options.threads,
        bounds: Bounds {
            low: options.elo0,
            high: options.elo1,
        },
        most_games: options.games,
        at_once: options.at_once,
        seed: options.seed,
        adjudicate: !options.no_adjudication,
        record: work.join(format!("{name}.pgn")),
    };

    let new = Build::examine(&duel.new, duel.hash, duel.threads)?;
    say(&format!("new: {new}"));
    let old = Build::examine(&duel.old, duel.hash, duel.threads)?;
    say(&format!("old: {old}"));
    fs::create_dir_all(&work)?;
    fs::create_dir_all(root.join("results"))?;
    let context = format!(
        "{}computer: {} {}, {} processors\n{}",
        about_line(options.about.as_deref()),
        env::consts::OS,
        env::consts::ARCH,
        processors(),
        context(&duel.runner, &options.openings)?,
    );
    let result = root.join("results").join(format!("{name}.txt"));
    say(&duel.report([&new, &old], &context, &result, Duel::play)?);
    Ok(())
}

/// Measures one network against another and writes down the result.
fn compare_networks(options: NetworkOptions) -> Result<(), Box<dyn Error>> {
    let NetworkOptions { name, about, .. } = options;
    let root = env::current_dir()?;
    let work = root.join("target/levy");
    fs::create_dir_all(&work)?;
    fs::create_dir_all(root.join("results"))?;
    let contest = Contest {
        runner: runner(),
        engine: root.join(options.engine.unwrap_or_else(engine)),
        new: root.join(&options.new),
        old: Some(root.join(&options.old)),
        openings: root.join(&options.openings),
        nodes: options.nodes,
        most_games: options.games,
        bounds: None,
        at_once: options.at_once,
        seed: options.seed,
        record: work.join(format!("{name}.pgn")),
    };
    let git = Path::new("git");
    let blob = |path: &Path| {
        let path = path.display().to_string();
        said_by(git, &["hash-object", "--no-filters", &path])
    };
    let build = Build::examine(&contest.engine, 16, 1)?;
    let (new, old) = (blob(&contest.new)?, blob(&root.join(&options.old))?);
    let verdict = play(&contest)?;
    let text = format!(
        "{}\ngames: {}\nnew: {}, git blob {new}\nold: {}, git blob {old}\nengine: {build}\nmatch: {}\n{}{}",
        verdict.summary.join("\n"),
        verdict.endings,
        options.new.file_name().unwrap_or_default().display(),
        options.old.file_name().unwrap_or_default().display(),
        contest.without_folders(),
        about_line(about.as_deref()),
        context(&contest.runner, &options.openings)?,
    );
    let mut file = fs::File::create_new(root.join("results").join(format!("{name}.txt")))?;
    file.write_all(text.as_bytes())?;
    say(&text);
    Ok(())
}

/// Checks what to call a result, which is also the name of its file.
fn plain_name(name: &str) -> Result<String, String> {
    if name.is_empty() || name.contains(['/', '\\', '.']) {
        return Err("it must be a plain name, not a path".to_string());
    }
    Ok(name.to_string())
}

/// What a result is about, on a line of its own if anything was said.
fn about_line(about: Option<&str>) -> String {
    about.map_or(String::new(), |about| format!("about: {about}\n"))
}

/// Finds the score with an even chance of winning and writes it down, with
/// the table it was found from.
fn find_centipawns(options: &CentipawnOptions) -> Result<(), Box<dyn Error>> {
    let CentipawnOptions {
        name,
        games,
        player,
        about,
    } = options;
    let tally = Tally::of_games(&fs::read_to_string(games)?, player);
    let scale = tally
        .scale()
        .ok_or("these games do not show what a score is worth")?;
    let found = format!(
        "even chance of winning: at a score of {:.1}\n\
         spread: the odds of winning grow e times every {:.1}\n\
         {}games: {}, git blob {}, scores given by {player}",
        scale.even,
        scale.spread,
        about_line(about.as_deref()),
        Path::new(games).file_name().unwrap_or_default().display(),
        said_by(Path::new("git"), &["hash-object", "--no-filters", games])?,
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

/// The engine as `cargo build --release` leaves it.
fn engine() -> PathBuf {
    Path::new("target/release/calvin").with_extension(env::consts::EXE_EXTENSION)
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
fn learn(options: &LearnOptions) -> Result<(), Box<dyn Error>> {
    let mut plan = Plan {
        games: options.games,
        nodes: options.nodes,
        threads: options.threads,
        since: options.since.get(),
        training: TrainSettings {
            epochs: options.epochs,
            rate: options.rate,
            lessons: Lessons {
                score_share: options.score_share,
                fade: options.fade,
            },
            ..TrainSettings::default()
        },
        endgames: 100,
        context: String::new(),
    };

    let root = env::current_dir()?;
    let folders = Folders {
        networks: root.join("networks"),
        results: root.join("results"),
        work: root.join("target/kira"),
    };
    for folder in [&folders.networks, &folders.results, &folders.work] {
        fs::create_dir_all(folder)?;
    }
    let runner = runner();
    plan.context = format!(
        "{}source: git tree {} of crates{}\n",
        context(&runner, &options.openings)?,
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
        engine: root.join(engine()),
        new,
        old,
        openings: root.join(&options.openings),
        nodes: options.match_nodes,
        most_games: options.match_games,
        bounds: Some(Bounds {
            low: 0.0,
            high: 10.0,
        }),
        at_once: games_at_once(),
        seed: number,
        record: folders.work.join(format!("round-{number:03}.pgn")),
    };
    for _ in 0..options.rounds {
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
