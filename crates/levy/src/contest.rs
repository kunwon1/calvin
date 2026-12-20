// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One match between two networks.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::LevyError;
use crate::verdict::{Verdict, end_of};

/// A match: the same engine with two different networks.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// Each opening is played twice, with colours swapped. The test asks
    /// whether the newcomer is better by 10 Elo or not better at all, with a
    /// 5% chance of a wrong answer either way.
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
            let network = network.map_or("<random>".to_string(), |network| path(network));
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
             -concurrency {} -sprt elo0=0 elo1=10 alpha=0.05 beta=0.05 model=logistic",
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
        arguments
    }
}

impl Contest {
    /// The command's arguments on one line, with files by name only. Where
    /// they are on this machine is nobody else's business.
    #[must_use]
    pub fn without_folders(&self) -> String {
        let short = |argument: String| match argument.split_once('=') {
            Some((name, value)) => {
                let file = value.rsplit(['/', '\\']).next().unwrap_or(value);
                format!("{name}={file}")
            }
            None => argument,
        };
        let arguments: Vec<String> = self.arguments().into_iter().map(short).collect();
        arguments.join(" ")
    }
}

/// Plays a match to its end.
///
/// # Errors
///
/// Fails if fastchess does, if its answer cannot be read, or if any game ended
/// in a crash, an illegal move or lost time.
pub fn play(contest: &Contest) -> Result<Verdict, LevyError> {
    // fastchess adds to a record that exists.
    fs::write(&contest.record, "").map_err(LevyError::about(&contest.record))?;
    let folder = contest.record.parent().unwrap_or(Path::new("."));
    let output = Command::new(&contest.runner)
        .args(contest.arguments())
        // It leaves its settings behind where it runs.
        .current_dir(folder)
        .output()
        .map_err(LevyError::about(&contest.runner))?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        return Err(LevyError::Runner(end_of(&text)));
    }
    let record = fs::read_to_string(&contest.record);
    let record = record.map_err(LevyError::about(&contest.record))?;
    match faults(&record) {
        0 => Verdict::read(&text),
        count => Err(LevyError::Faults(count)),
    }
}

/// How many games in a record ended other than by the rules.
///
/// Games that were still going when the test came to its decision are broken
/// off, and that is not a fault.
fn faults(record: &str) -> usize {
    record
        .lines()
        .filter_map(|line| line.strip_prefix("[Termination \""))
        .filter(|ending| !["normal\"]", "unterminated\"]"].contains(ending))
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
            at_once: 5,
            seed: 7,
            record: std::env::temp_dir().join(format!("levy-{}.pgn", std::process::id())),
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
            ..contest()
        };
        let line = first.arguments().join(" ");
        assert!(line.contains("name=Old option.EvalFile=<random>"));
    }

    #[test]
    fn folders_are_left_out_of_the_record() {
        let line = contest().without_folders();
        assert!(line.contains("cmd=calvin.exe name=New"), "{line}");
        assert!(line.contains("-pgnout file=levy-"), "{line}");
        assert!(line.contains("elo0=0 elo1=10"));
    }

    #[test]
    fn a_missing_runner_is_an_error() {
        let contest = contest();
        let error = play(&contest).unwrap_err();
        assert!(error.to_string().starts_with("no-such-runner"));
        fs::remove_file(&contest.record).unwrap();
    }

    #[test]
    fn a_runner_that_fails_is_an_error() {
        // Git is certain to be there, and does not know what a match is.
        let contest = Contest {
            runner: "git".into(),
            record: std::env::temp_dir().join(format!("levy-git-{}.pgn", std::process::id())),
            ..contest()
        };
        assert!(matches!(play(&contest), Err(LevyError::Runner(_))));
        fs::remove_file(&contest.record).unwrap();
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
