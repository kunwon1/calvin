// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One match between two networks.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::duel::Bounds;
use crate::error::LevyError;
use crate::verdict::{Verdict, end_of};

/// What the engine calls the network of random numbers.
const RANDOM: &str = "<random>";

/// A match: the same engine with two different networks.
#[derive(Clone, Debug, PartialEq)]
pub struct Contest {
    /// The fastchess program.
    pub runner: PathBuf,
    /// The engine both sides use.
    pub engine: PathBuf,
    /// The newcomer's network.
    pub new: PathBuf,
    /// The network to beat, or `None` for the one of random numbers.
    pub old: Option<PathBuf>,
    /// The published opening set to start games from.
    pub openings: PathBuf,
    /// How many positions each side looks at for each move.
    pub nodes: u64,
    /// When to give up. Always an even number.
    pub most_games: u32,
    /// What the test asks, or `None` to play every game and only estimate.
    pub bounds: Option<Bounds>,
    /// How many games to play at once.
    pub at_once: usize,
    /// Decides which openings are used.
    pub seed: u32,
    /// Where to write the games.
    pub record: PathBuf,
}

impl Contest {
    /// What to tell fastchess.
    ///
    /// Each opening is played twice, with colours swapped. A test has a 5%
    /// chance of a wrong answer either way. It stops when it is sure, which
    /// makes its estimate a little too high or low; without one there is no
    /// decision but a fairer estimate.
    #[must_use]
    pub fn arguments(&self) -> Vec<String> {
        let path = |path: &Path| path.display().to_string();
        let mut arguments = Vec::new();
        for (name, network) in [("New", Some(&self.new)), ("Old", self.old.as_ref())] {
            arguments.push("-engine".to_string());
            arguments.push(format!("cmd={}", path(&self.engine)));
            arguments.push(format!("name={name}"));
            // Without a file, the engine takes its built-in network. Asking
            // for random numbers by name keeps the two apart.
            let network = network.map_or(RANDOM.to_string(), |network| path(network));
            arguments.push(format!("option.EvalFile={network}"));
        }
        arguments.extend([
            "-openings".to_string(),
            format!("file={}", path(&self.openings)),
            "-pgnout".to_string(),
            format!("file={}", path(&self.record)),
        ]);
        let settings = format!(
            "format=pgn order=random -srand {} -each nodes={} -rounds {} -games 2 -repeat \
             -concurrency {}",
            self.seed,
            self.nodes,
            self.most_games.div_ceil(2),
            self.at_once,
        );
        // The first two settings belong to the openings, which must come just
        // before them.
        let mut settings = settings.split(' ').map(str::to_string);
        let place = arguments.len() - 2;
        arguments.splice(place..place, settings.by_ref().take(2));
        arguments.extend(settings);
        if let Some(Bounds { low, high }) = self.bounds {
            let test = format!("-sprt elo0={low} elo1={high} alpha=0.05 beta=0.05 model=logistic");
            arguments.extend(test.split(' ').map(str::to_string));
        }
        arguments
    }
}

impl Contest {
    /// The command's arguments on one line, with files by name only. Where
    /// they are on this machine is nobody else's business.
    #[must_use]
    pub fn without_folders(&self) -> String {
        without_folders(self.arguments())
    }
}

/// Arguments for fastchess on one line, with files by name only.
pub(crate) fn without_folders(arguments: Vec<String>) -> String {
    let short = |argument: String| match argument.split_once('=') {
        Some((name @ ("cmd" | "file" | "option.EvalFile"), value)) => {
            let file = value.rsplit(['/', '\\']).next().unwrap_or(value);
            format!("{name}={file}")
        }
        _ => argument,
    };
    let arguments: Vec<String> = arguments.into_iter().map(short).collect();
    arguments.join(" ")
}

/// Plays a match to its end.
///
/// # Errors
///
/// Fails if the engine refuses a network, if fastchess fails, if its answer
/// cannot be read, or if any game ended in a crash, an illegal move or lost
/// time.
///
/// Everything fastchess says, on both its output and its error stream, is kept
/// beside the match record with the extension `.log`.
pub fn play(contest: &Contest) -> Result<Verdict, LevyError> {
    // An engine that cannot load its network plays on with another, and
    // fastchess does not mind. The match would then be about something else.
    for network in [Some(&contest.new), contest.old.as_ref()] {
        check_network(
            &contest.engine,
            network.map_or(Path::new(RANDOM), |path| path),
        )?;
    }
    let (text, record) = run_fastchess(&contest.runner, &contest.arguments(), &contest.record)?;
    match faults(&record) {
        0 => Verdict::read(&text, &record),
        count => Err(LevyError::Faults(count)),
    }
}

/// Runs fastchess to its end. Returns what it said and the games it wrote to
/// `record`.
pub(crate) fn run_fastchess(
    runner: &Path,
    arguments: &[String],
    record: &Path,
) -> Result<(String, String), LevyError> {
    // fastchess adds to a record that exists.
    fs::write(record, "").map_err(LevyError::about(record))?;
    let folder = record.parent().unwrap_or(Path::new("."));
    let output = Command::new(runner)
        .args(arguments)
        // It leaves its settings behind where it runs.
        .current_dir(folder)
        .output()
        .map_err(LevyError::about(runner))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let complaints = String::from_utf8_lossy(&output.stderr);
    // Everything it said, beside its record of the games, so that a match
    // that fails can be looked into afterwards.
    let log = record.with_extension("log");
    let everything = format!("{text}\n== what it said on its error stream ==\n{complaints}");
    fs::write(&log, everything).map_err(LevyError::about(&log))?;
    if !output.status.success() {
        let said = if complaints.trim().is_empty() {
            &text
        } else {
            &complaints
        };
        return Err(LevyError::Runner(format!(
            "{}\nall it said is in {}",
            end_of(said),
            log.display()
        )));
    }
    let games = fs::read_to_string(record).map_err(LevyError::about(record))?;
    Ok((text.into_owned(), games))
}

/// Asks the engine to load a network, and fails if it has anything to say
/// about it.
fn check_network(engine: &Path, network: &Path) -> Result<(), LevyError> {
    let answer = ask(
        engine,
        &format!("setoption name EvalFile value {}\n", network.display()),
    );
    match answer {
        Ok(answer) if answer.is_empty() => Ok(()),
        Ok(answer) | Err(LevyError::Program(answer)) => Err(LevyError::Network(answer)),
        Err(error) => Err(error),
    }
}

/// Gives an engine some commands and `quit`. Returns its answer.
pub(crate) fn ask(engine: &Path, commands: &str) -> Result<String, LevyError> {
    let mut process = Command::new(engine)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(LevyError::about(engine))?;
    if let Some(mut input) = process.stdin.take() {
        // If the engine is gone already, its output says more than this would.
        let _ = input.write_all(format!("{commands}quit\n").as_bytes());
    }
    let output = process
        .wait_with_output()
        .map_err(LevyError::about(engine))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        Ok(text)
    } else {
        Err(LevyError::Program(text))
    }
}

/// How many games in a record ended other than by the rules.
///
/// Games that were still going when the test came to its decision are broken
/// off, and that is not a fault.
pub(crate) fn faults(record: &str) -> usize {
    record
        .lines()
        .filter_map(|line| line.strip_prefix("[Termination \""))
        .filter(|ending| !["normal\"]", "adjudication\"]", "unterminated\"]"].contains(ending))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contest() -> Contest {
        Contest {
            runner: "no-such-runner".into(),
            engine: "C:/My Engines/calvin.exe".into(),
            new: "new.kira".into(),
            old: Some("old.kira".into()),
            openings: "book.pgn".into(),
            nodes: 5000,
            most_games: 401,
            bounds: Some(Bounds {
                low: 0.0,
                high: 10.0,
            }),
            at_once: 5,
            seed: 7,
            record: "C:/My Games/games.pgn".into(),
        }
    }

    #[test]
    fn the_runner_is_told_everything() {
        let arguments = contest().arguments();
        assert!(arguments.contains(&"cmd=C:/My Engines/calvin.exe".to_string()));
        let line = arguments.join(" ");
        for words in [
            "name=New option.EvalFile=new.kira",
            "name=Old option.EvalFile=old.kira",
            "-openings file=book.pgn format=pgn order=random -pgnout file=",
            "-srand 7 -each nodes=5000 -rounds 201 -games 2 -repeat -concurrency 5",
            "-sprt elo0=0 elo1=10 alpha=0.05 beta=0.05 model=logistic",
        ] {
            assert!(line.contains(words), "{words} is not in {line}");
        }
        let first = Contest {
            old: None,
            bounds: None,
            ..contest()
        };
        let line = first.arguments().join(" ");
        assert!(line.contains("name=Old option.EvalFile=<random>"));
        assert!(line.ends_with(" -concurrency 5"), "{line}");
    }

    #[test]
    fn folders_are_left_out_of_the_record() {
        let line = contest().without_folders();
        assert!(line.contains("cmd=calvin.exe name=New"), "{line}");
        assert!(line.contains("-pgnout file=games.pgn "), "{line}");
        assert!(line.contains("elo0=0 elo1=10"));
    }

    /// Git is certain to be there, and answers with its manual.
    fn check(engine: &str) -> Result<(), LevyError> {
        check_network(Path::new(engine), Path::new("new.kira"))
    }

    #[test]
    fn an_engine_that_complains_or_is_missing_stops_the_match() {
        assert!(matches!(check("no-such-engine"), Err(LevyError::Io(..))));
        assert!(matches!(check("git"), Err(LevyError::Network(_))));
        assert!(matches!(
            play(&Contest {
                engine: "git".into(),
                ..contest()
            }),
            Err(LevyError::Network(_))
        ));
    }

    #[test]
    fn a_runner_that_fails_or_is_missing_is_an_error() {
        let run = |runner: &str| {
            let folder = tempfile::tempdir().unwrap();
            let contest = Contest {
                runner: runner.into(),
                record: folder.path().join("games.pgn"),
                ..contest()
            };
            let error = run_fastchess(&contest.runner, &contest.arguments(), &contest.record);
            let error = error.unwrap_err();
            let log = contest.record.with_extension("log");
            let said = fs::read_to_string(&log).unwrap_or_default();
            (error, said)
        };
        // Git refuses the runner's arguments, on its error stream; that is
        // what the error and the log must show.
        let (error, said) = run("git");
        assert!(matches!(error, LevyError::Runner(_)));
        assert!(error.to_string().contains("all it said is in"), "{error}");
        assert!(
            said.contains("== what it said on its error stream =="),
            "{said}"
        );
        assert!(said.to_lowercase().contains("unknown option"), "{said}");
        let (missing, _) = run("no-such-runner");
        assert!(missing.to_string().starts_with("no-such-runner"));
    }

    #[test]
    fn bad_endings_are_faults() {
        let game = |ending: &str| format!("[Result \"1-0\"]\n[Termination \"{ending}\"]\n");
        let fine = game("normal") + &game("unterminated");
        assert_eq!(faults(&fine), 0);
        assert_eq!(
            faults(&(fine + &game("time forfeit") + &game("illegal move"))),
            2
        );
    }
}
