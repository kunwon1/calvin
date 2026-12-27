// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project automation, run as `cargo xtask <task>`.
//!
//! The git hooks and CI both call these tasks, so "passes here" and "passes
//! in CI" mean the same thing.

mod bench_positions;
mod chart;
mod cloud;
mod commit_message;
mod coverage;
mod dependencies;
mod deviations;
mod fingerprint;
mod fuzz;
mod licences;
mod magics;
mod perft;
mod piece_values;
mod self_play;
mod shell;
mod source;
mod vectorised;
mod web;

use std::fmt;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use shell::{cargo, git};

/// Builds the engine with the numbers of its search as options.
const TUNING: &str = "--features=tuning";

/// Everything that is done to Calvin by a program. The git hooks and CI call
/// these tasks too.
#[derive(Debug, Parser)]
#[command(name = "cargo xtask", bin_name = "cargo xtask")]
struct Options {
    #[command(subcommand)]
    task: Task,
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Check: formatting is what rustfmt produces.
    Format,
    /// Check: no Clippy or compiler warnings.
    Lint,
    /// Check: all tests.
    Test,
    /// Check: documentation builds without warnings.
    Doc,
    /// Check: every source file has its licence header.
    Licences,
    /// Check: code and DEVIATIONS.md agree.
    Deviations,
    /// Check: licences, advisories, and nothing third-party in the engine.
    Dependencies,
    /// Check: tests cover enough code, and no less than before.
    Coverage {
        /// Record an improvement.
        #[arg(long)]
        update: bool,
    },
    /// Check: all published move counts, in a release build.
    Perft,
    /// The same in this build.
    #[command(hide = true)]
    PerftHere,
    /// Check: the parsers survive damaged input.
    Fuzz {
        /// How many damaged inputs to give each parser.
        #[arg(default_value_t = 20_000)]
        rounds: u32,
        /// Another seed gives other damage.
        #[arg(default_value_t = 1)]
        seed: u64,
    },
    /// Check: Kira's busiest loops use vector instructions.
    Vectorised,
    /// Check: the engine's fingerprint is the one last declared.
    Bench,
    /// Check: games under fastchess end without a fault.
    SelfPlay {
        /// How many games to play.
        #[arg(default_value_t = 100)]
        games: u32,
        /// Another build of the engine to play against.
        opponent: Option<String>,
    },
    /// Check: everything except self-play.
    #[command(alias = "pre-push")]
    Ci,
    /// Git: use the hooks in .githooks.
    InstallHooks,
    /// Git: the quick checks, with tests for what is being changed.
    PreCommit,
    /// Git: the form of a commit message.
    CommitMsg {
        /// The file that holds the message.
        file: String,
    },
    /// Tool: draw the chart in README.md from docs/strength.txt.
    Chart,
    /// Tool: search for magic numbers and write them to calvin-core.
    FindMagics,
    /// Tool: take new positions for `calvin bench` from self-play games.
    /// Speeds from before and after cannot be compared.
    FindBenchPositions,
    /// Tool: save new positions for `find-piece-values` from self-play games.
    /// Values from before and after cannot be compared.
    FindPiecePositions,
    /// Tool: read out of Kira what the pieces are worth and write it to
    /// calvin-search. To be run whenever the engine gets a new network.
    FindPieceValues,
    /// Tool: build the page on which Calvin plays in a browser.
    Web,
    /// Rented servers (`OVHcloud` project calvin-dev; none lives over 12 hours).
    #[command(subcommand)]
    Cloud(CloudTask),
}

#[derive(Debug, Subcommand)]
enum CloudTask {
    /// Rent one server that deletes itself, once every safeguard is in place
    /// and you have said yes.
    Up {
        /// The size, and after how many hours to delete it (4).
        #[arg(
            value_name = "SIZE [HOURS]",
            trailing_var_arg = true,
            allow_hyphen_values = true
        )]
        request: Vec<String>,
    },
    /// Copy a folder to the server, run its job.sh, wait, bring back its
    /// results folder and log, then delete the server.
    Run {
        /// The folder with the job.
        folder: PathBuf,
    },
    /// The waiting part of run, for a run that was interrupted.
    Fetch {
        /// The folder with the job.
        folder: PathBuf,
    },
    /// Every server, and when each will be deleted.
    Status,
    /// Delete every server past its deadline or 12 hours old.
    Reap,
    /// Delete every server and wait until OVH confirms.
    Down,
}

/// Why a task failed.
#[derive(Debug)]
pub enum TaskError {
    /// A file or program could not be used.
    Io(String, io::Error),
    /// A program ran and reported failure.
    Program(String),
    /// A check found these problems.
    Problems(Vec<String>),
    /// The task was not asked for correctly.
    Usage(String),
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(what, error) => write!(f, "{what}: {error}"),
            Self::Program(command) => write!(f, "failed: {command}"),
            Self::Problems(problems) => f.write_str(&problems.join("\n")),
            Self::Usage(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for TaskError {}

type TaskResult = Result<(), TaskError>;

fn main() -> ExitCode {
    match execute(Options::parse().task) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // If even standard error is gone, there is nobody left to tell.
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}

/// Prints one line. A reader that has gone away is not a failure.
fn say(line: &str) {
    let _ = writeln!(io::stdout(), "{line}");
}

/// Runs a task given as it would be on the command line.
fn run(arguments: &[&str]) -> TaskResult {
    let words = ["cargo xtask"].iter().chain(arguments);
    match Options::try_parse_from(words) {
        Ok(options) => execute(options.task),
        Err(error) => Err(TaskError::Usage(error.to_string())),
    }
}

fn execute(task: Task) -> TaskResult {
    match task {
        Task::Format => cargo(&["fmt", "--all", "--check"]),
        Task::Lint => lint(),
        Task::Test => {
            cargo(&["test", "--workspace", "--locked"])?;
            cargo(&["test", "--package", "calvin", "--lib", "--locked", TUNING])
        }
        Task::Doc => shell::cargo_with(
            "RUSTDOCFLAGS",
            "-D warnings",
            &["doc", "--workspace", "--no-deps", "--locked"],
        ),
        Task::Licences => licences::check(),
        Task::Deviations => deviations::check(),
        Task::Dependencies => dependencies::check(),
        Task::Coverage { update } => coverage::check(update),
        // Counting billions of moves needs a release build.
        Task::Perft => cargo(&[
            "run",
            "--quiet",
            "--release",
            "--locked",
            "--package",
            "xtask",
            "--",
            "perft-here",
        ]),
        Task::PerftHere => perft::check(),
        Task::Fuzz { rounds, seed } => fuzz::check(rounds, seed),
        Task::Vectorised => vectorised::check(),
        Task::Bench => fingerprint::check(),
        Task::SelfPlay { games, opponent } => self_play::check(games, opponent.as_deref()),
        Task::Ci => all(&[
            "format",
            "licences",
            "deviations",
            "lint",
            "test",
            "doc",
            "dependencies",
            "coverage",
            "perft",
            "fuzz",
            "vectorised",
            "bench",
        ]),
        Task::InstallHooks => git(&["config", "core.hooksPath", ".githooks"]),
        Task::PreCommit => pre_commit(),
        Task::CommitMsg { file } => {
            let message = shell::read(&file)?;
            problems(commit_message::problems(&message))?;
            fingerprint::check_commit(&message)
        }
        Task::Chart => chart::draw(),
        Task::FindMagics => shell::write(
            "crates/calvin-core/src/magic_numbers.rs",
            &magics::source_file(),
        ),
        Task::FindBenchPositions => shell::write(
            "crates/calvin/src/bench_positions.rs",
            &bench_positions::source_file()?,
        ),
        Task::FindPiecePositions => {
            use piece_values::{GAMES, NODES, POSITIONS};
            piece_values::find_positions(POSITIONS, GAMES, NODES)
        }
        Task::FindPieceValues => piece_values::find_values(piece_values::VALUES),
        Task::Web => web::build(),
        Task::Cloud(task) => execute_cloud(task),
    }
}

fn execute_cloud(task: CloudTask) -> TaskResult {
    let ovh = &mut cloud::Program::new();
    match task {
        CloudTask::Up { request } => {
            let request: Vec<&str> = request.iter().map(String::as_str).collect();
            cloud::up::up(ovh, &cloud::up::request(&request)?)
        }
        CloudTask::Run { folder } => cloud::job::run(ovh, &folder),
        CloudTask::Fetch { folder } => cloud::job::fetch(ovh, &folder),
        CloudTask::Status => cloud::status(ovh),
        CloudTask::Reap => cloud::reap(ovh),
        CloudTask::Down => cloud::down(ovh),
    }
}

fn all(tasks: &[&str]) -> TaskResult {
    for task in tasks {
        say(&format!("== {task}"));
        run(&[task])?;
    }
    Ok(())
}

fn lint() -> TaskResult {
    cargo(&["clippy", "--workspace", "--all-targets", "--locked"])?;
    cargo(&[
        "clippy",
        "--package",
        "calvin",
        "--all-targets",
        "--locked",
        TUNING,
    ])
}

/// The quick checks, with tests only for the crates being changed.
fn pre_commit() -> TaskResult {
    all(&["format", "licences", "deviations", "lint"])?;
    let changed = shell::output("git", &["diff", "--cached", "--name-only"])?;
    let packages = changed_packages(&changed);
    if packages.is_empty() {
        return Ok(());
    }
    let mut arguments = vec!["test", "--locked"];
    for package in &packages {
        arguments.extend(["--package", package]);
    }
    cargo(&arguments)
}

/// The packages that a list of changed files belongs to.
fn changed_packages(files: &str) -> Vec<&str> {
    let mut packages: Vec<&str> = files
        .lines()
        .filter_map(|file| {
            let mut parts = file.split('/');
            match parts.next() {
                Some("crates") => parts.next(),
                Some("xtask") => Some("xtask"),
                _ => None,
            }
        })
        .collect();
    packages.sort_unstable();
    packages.dedup();
    packages
}

/// Fails if there are any problems.
fn problems(problems: Vec<String>) -> TaskResult {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(TaskError::Problems(problems))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job that hangs would otherwise run for six hours.
    #[test]
    fn every_job_has_a_time_limit() {
        for name in ["ci", "cloud-reap", "macos", "release", "scheduled"] {
            let workflow = shell::read(&format!(".github/workflows/{name}.yml")).unwrap();
            let count = |start: &str| {
                let lines = workflow.lines();
                lines.filter(|line| line.starts_with(start)).count()
            };
            assert!(count("    runs-on: ") > 0, "{name}");
            assert_eq!(
                count("    runs-on: "),
                count("    timeout-minutes: "),
                "{name}"
            );
        }
    }

    #[test]
    fn unknown_tasks_show_the_usage() {
        let error = run(&["dance"]).unwrap_err().to_string();
        assert!(error.contains("Usage: cargo xtask <COMMAND>"), "{error}");
        for task in [
            &["fuzz", "many"][..],
            &["fuzz", "10", "any"],
            &["self-play", "many"],
            &["self-play", "many", "calvin"],
            &["cloud", "up", "many"],
            &["cloud", "up", "c3-64", "--no-self-delete"],
            &["coverage", "--updaet"],
        ] {
            assert!(matches!(run(task), Err(TaskError::Usage(_))), "{task:?}");
        }
    }

    #[test]
    fn the_command_line_is_sound() {
        use clap::CommandFactory;
        Options::command().debug_assert();
    }

    #[test]
    fn changed_files_name_their_packages() {
        let files =
            "PLAN.md\ncrates/calvin/src/lib.rs\nxtask/src/main.rs\ncrates/calvin/Cargo.toml";
        assert_eq!(changed_packages(files), ["calvin", "xtask"]);
    }

    #[test]
    fn errors_are_readable() {
        let missing = io::Error::from(io::ErrorKind::NotFound);
        for (error, text) in [
            (TaskError::Io("a.txt".to_string(), missing), "a.txt: "),
            (
                TaskError::Program("cargo fly".to_string()),
                "failed: cargo fly",
            ),
            (problems(vec!["one".to_string()]).unwrap_err(), "one"),
        ] {
            assert!(error.to_string().starts_with(text), "{error}");
        }
        assert!(problems(Vec::new()).is_ok());
    }

    #[test]
    fn checks_that_only_read_the_tree_pass() {
        run(&["licences"]).unwrap();
        run(&["deviations"]).unwrap();
        run(&["fuzz", "2000"]).unwrap();
        run(&["fuzz", "100", "7"]).unwrap();
        all(&["format", "licences"]).unwrap();
    }

    #[test]
    fn commit_messages_are_read_from_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("message");
        let file = file.to_string_lossy();
        shell::write(&file, "Add a test\n").unwrap();
        assert_eq!(
            commit_message::problems(&shell::read(&file).unwrap()).len(),
            0
        );
        shell::write(&file, "add a test.\n").unwrap();
        assert!(run(&["commit-msg", &file]).is_err());
    }
}
