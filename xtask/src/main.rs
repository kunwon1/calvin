// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project automation, run as `cargo xtask <task>`.
//!
//! The git hooks and CI both call these tasks, so "passes here" and "passes
//! in CI" mean the same thing.

mod bench_positions;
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
mod self_play;
mod shell;
mod source;
mod vectorised;

use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;

use shell::{cargo, git};

const USAGE: &str = "usage: cargo xtask <task>

checks
  format          formatting is what rustfmt produces
  lint            no Clippy or compiler warnings
  test            all tests
  doc             documentation builds without warnings
  licences        every source file has its licence header
  deviations      code and DEVIATIONS.md agree
  dependencies    licences, advisories, and nothing third-party in the engine
  coverage        tests cover enough code, and no less than before
                  (--update records an improvement)
  perft           all published move counts, in a release build
  fuzz [ROUNDS [SEED]]
                  the parsers survive damaged input; another seed, other
                  damage
  vectorised      Kira's busiest loops use vector instructions
  bench           the engine's fingerprint is the one last declared
  self-play [N [PROGRAM]]
                  N games under fastchess without a fault, against another
                  build of the engine if one is named
  ci              everything except self-play

git hooks
  install-hooks   use the hooks in .githooks
  pre-commit, commit-msg FILE, pre-push

tools
  find-magics     search for magic numbers and write them to calvin-core
  find-bench-positions
                  take new positions for `calvin bench` from self-play games;
                  speeds from before and after cannot be compared

rented servers (OVHcloud project calvin-dev; none lives over 12 hours)
  cloud up [SIZE [HOURS]]
                  rent one server that deletes itself after HOURS (4), once
                  every safeguard is in place and you have said yes
  cloud run FOLDER
                  copy FOLDER to the server, run its job.sh, wait, bring back
                  its results folder and log, then delete the server
  cloud fetch FOLDER
                  the waiting part of run, for a run that was interrupted
  cloud status    every server, and when each will be deleted
  cloud reap      delete every server past its deadline or 12 hours old
  cloud down      delete every server and wait until OVH confirms
";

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
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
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

fn run(arguments: &[&str]) -> TaskResult {
    match arguments {
        ["format"] => cargo(&["fmt", "--all", "--check"]),
        ["lint"] => lint(),
        ["test"] => cargo(&["test", "--workspace", "--locked"]),
        ["doc"] => shell::cargo_with(
            "RUSTDOCFLAGS",
            "-D warnings",
            &["doc", "--workspace", "--no-deps", "--locked"],
        ),
        ["licences"] => licences::check(),
        ["deviations"] => deviations::check(),
        ["dependencies"] => dependencies::check(),
        ["coverage"] => coverage::check(false),
        ["coverage", "--update"] => coverage::check(true),
        // Counting billions of moves needs a release build.
        ["perft"] => cargo(&[
            "run",
            "--quiet",
            "--release",
            "--locked",
            "--package",
            "xtask",
            "--",
            "perft-here",
        ]),
        ["perft-here"] => perft::check(),
        ["fuzz"] => fuzz::check(20_000, 1),
        ["fuzz", rounds] => fuzz::check(number(rounds)?, 1),
        ["fuzz", rounds, seed] => fuzz::check(number(rounds)?, number(seed)?.into()),
        ["vectorised"] => vectorised::check(),
        ["bench"] => fingerprint::check(),
        ["self-play"] => self_play::check(100, None),
        ["self-play", games] => self_play::check(number(games)?, None),
        ["self-play", games, opponent] => self_play::check(number(games)?, Some(opponent)),
        ["ci" | "pre-push"] => all(&[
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
        ["install-hooks"] => git(&["config", "core.hooksPath", ".githooks"]),
        ["pre-commit"] => pre_commit(),
        ["commit-msg", file] => {
            let message = shell::read(file)?;
            problems(commit_message::problems(&message))?;
            fingerprint::check_commit(&message)
        }
        ["cloud", "status"] => cloud::status(&mut cloud::Program::new()),
        ["cloud", "reap"] => cloud::reap(&mut cloud::Program::new()),
        ["cloud", "down"] => cloud::down(&mut cloud::Program::new()),
        ["cloud", "run", folder] => {
            cloud::job::run(&mut cloud::Program::new(), std::path::Path::new(folder))
        }
        ["cloud", "fetch", folder] => {
            cloud::job::fetch(&mut cloud::Program::new(), std::path::Path::new(folder))
        }
        ["cloud", "up", rest @ ..] => {
            let request = cloud::up::request(rest)?;
            cloud::up::up(&mut cloud::Program::new(), &request)
        }
        ["find-magics"] => shell::write(
            "crates/calvin-core/src/magic_numbers.rs",
            &magics::source_file(),
        ),
        ["find-bench-positions"] => shell::write(
            "crates/calvin/src/bench_positions.rs",
            &bench_positions::source_file()?,
        ),
        _ => Err(TaskError::Usage(USAGE.to_string())),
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
    cargo(&["clippy", "--workspace", "--all-targets", "--locked"])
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

fn number(text: &str) -> Result<u32, TaskError> {
    text.parse()
        .map_err(|_| TaskError::Usage(format!("not a number: {text}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job that hangs would otherwise run for six hours.
    #[test]
    fn every_job_has_a_time_limit() {
        for name in ["ci", "cloud-reap", "release", "scheduled"] {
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
        let error = run(&["dance"]).unwrap_err();
        assert!(error.to_string().starts_with("usage"));
        for task in [
            &["fuzz", "many"][..],
            &["fuzz", "10", "any"],
            &["self-play", "many"],
            &["self-play", "many", "calvin"],
            &["cloud", "up", "many"],
        ] {
            assert!(matches!(run(task), Err(TaskError::Usage(_))), "{task:?}");
        }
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
        let file = std::env::temp_dir().join(format!("calvin-{}", std::process::id()));
        let file = file.to_string_lossy();
        shell::write(&file, "Add a test\n").unwrap();
        assert_eq!(
            commit_message::problems(&shell::read(&file).unwrap()).len(),
            0
        );
        shell::write(&file, "add a test.\n").unwrap();
        assert!(run(&["commit-msg", &file]).is_err());
        std::fs::remove_file(&*file).unwrap();
    }
}
