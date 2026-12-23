// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One match between two builds of the engine, on the clock.

use std::fmt::{self, Write};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::contest::{ask, faults, run_fastchess, without_folders};
use crate::error::LevyError;
use crate::verdict::{Decision, Verdict};

/// When to end a game that is as good as over, the usual way. Three moves in a
/// row on which one side sees itself lost by six pawns and the other agrees:
/// lost. From move 34, eight moves in a row on which both stay within a fifth
/// of a pawn of level: drawn.
const ADJUDICATION: &str = "-resign movecount=3 score=600 twosided=true \
                            -draw movenumber=34 movecount=8 score=20";

/// A match: two programs, each with its built-in network.
#[derive(Clone, Debug, PartialEq)]
pub struct Duel {
    /// The fastchess program.
    pub runner: PathBuf,
    /// The build being tested.
    pub new: PathBuf,
    /// The build it is measured against.
    pub old: PathBuf,
    /// The published opening set to start games from.
    pub openings: PathBuf,
    /// The time control as fastchess writes it, such as `8+0.08` for eight
    /// seconds and eight hundredths more for every move.
    pub clock: String,
    /// Megabytes each side may remember positions in.
    pub hash: u32,
    /// Threads each side searches with.
    pub threads: u32,
    /// What the test is to tell apart.
    pub bounds: Bounds,
    /// When to give up.
    pub most_games: u32,
    /// How many games to play at once.
    pub at_once: usize,
    /// Decides which openings are used.
    pub seed: u32,
    /// Whether to end games early that both sides see as over.
    pub adjudicate: bool,
    /// Where to write the games.
    pub record: PathBuf,
}

/// The two differences in strength, in Elo, that a test tells apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// If the newcomer is no better than this, the test should fail.
    pub low: f64,
    /// If it is at least this much better, the test should pass.
    pub high: f64,
}

impl Bounds {
    /// What a decision means. Bounds that start below zero ask whether a
    /// change loses nothing, the others whether it gains.
    fn explain(self, decision: Decision) -> &'static str {
        match (decision, self.low < 0.0) {
            (Decision::Better, false) => "passed: better",
            (Decision::Better, true) => "passed: not worse",
            (Decision::NotBetter, false) => "failed: not better",
            (Decision::NotBetter, true) => "failed: worse",
            (Decision::Undecided, _) => "undecided",
        }
    }
}

/// What is known about a program that took part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// What it calls itself.
    pub name: String,
    /// What its `bench` command printed: how many positions it looked at,
    /// which tells builds apart, and how fast.
    pub bench: String,
    /// The fingerprint git gives the file.
    pub blob: String,
}

impl Build {
    /// Starts a program and asks what it is.
    ///
    /// # Errors
    ///
    /// Fails if it does not run, does not count positions, or objects to the
    /// options of the match.
    pub fn examine(program: &Path, hash: u32, threads: u32) -> Result<Self, LevyError> {
        let options =
            format!("setoption name Hash value {hash}\nsetoption name Threads value {threads}\n");
        let objection = ask(program, &options)?;
        if !objection.is_empty() {
            return Err(LevyError::Program(objection));
        }
        let greeting = ask(program, "uci\n")?;
        let name = greeting
            .lines()
            .find_map(|line| line.strip_prefix("id name "));
        let name = name.ok_or_else(|| LevyError::Program(greeting.clone()))?;
        let bench = output_of(program, &["bench"])?;
        let words: Vec<&str> = bench.split_whitespace().collect();
        if !matches!(words[..], [_, "nodes", _, "nps"]) {
            return Err(LevyError::Program(bench));
        }
        Ok(Self {
            name: name.to_string(),
            blob: blob(program)?,
            bench,
        })
    }
}

/// The fingerprint git would give a file.
pub(crate) fn blob(path: &Path) -> Result<String, LevyError> {
    let path = path.display().to_string();
    output_of(Path::new("git"), &["hash-object", "--no-filters", &path])
}

impl fmt::Display for Build {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, bench {}", self.name, self.bench)?;
        write!(f, ", git blob {}", self.blob)
    }
}

/// What a match on the clock came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// What fastchess concluded, and how the games ended.
    pub verdict: Verdict,
    /// How many games the new build lost on time, and how many the old one.
    pub late: (usize, usize),
}

impl Duel {
    /// What to tell fastchess. Each opening is played twice, with colours
    /// swapped. Unless both sides may agree that a game is over, nothing ends
    /// it but the rules and the clock.
    #[must_use]
    pub fn arguments(&self) -> Vec<String> {
        let path = |path: &Path| path.display().to_string();
        let mut arguments = Vec::new();
        for (name, program) in [("New", &self.new), ("Old", &self.old)] {
            arguments.push("-engine".to_string());
            arguments.push(format!("cmd={}", path(program)));
            arguments.push(format!("name={name}"));
        }
        arguments.extend([
            "-openings".to_string(),
            format!("file={}", path(&self.openings)),
            "format=pgn".to_string(),
            "order=random".to_string(),
            "-pgnout".to_string(),
            format!("file={}", path(&self.record)),
            "-each".to_string(),
            format!("tc={}", self.clock),
        ]);
        let settings = format!(
            "option.Hash={} option.Threads={} -srand {} -rounds {} -games 2 -repeat \
             -concurrency {} -sprt elo0={} elo1={} alpha=0.05 beta=0.05 model=logistic",
            self.hash,
            self.threads,
            self.seed,
            self.most_games.div_ceil(2),
            self.at_once,
            self.bounds.low,
            self.bounds.high,
        );
        arguments.extend(settings.split(' ').map(str::to_string));
        if self.adjudicate {
            arguments.extend(ADJUDICATION.split(' ').map(str::to_string));
        }
        arguments
    }

    /// Plays the match to its end.
    ///
    /// A game lost on time is lost, as in any match on the clock, and counted.
    ///
    /// # Errors
    ///
    /// Fails if fastchess fails, if its answer cannot be read, or if any game
    /// ended in a crash or an illegal move.
    pub fn play(&self) -> Result<Outcome, LevyError> {
        let (text, record) = run_fastchess(&self.runner, &self.arguments(), &self.record)?;
        judge(&text, &record)
    }

    /// Holds the match with `hold` and writes down its result, with everything
    /// needed to repeat it. `builds` are the new one and the old one, and
    /// `context` is added as it is.
    ///
    /// # Errors
    ///
    /// Fails if the match does, or if the result exists already or cannot be
    /// written.
    pub fn report(
        &self,
        builds: [&Build; 2],
        context: &str,
        result: &Path,
        hold: impl FnOnce(&Self) -> Result<Outcome, LevyError>,
    ) -> Result<String, LevyError> {
        // Found out now rather than after hours of games.
        if result.exists() {
            let exists = io::Error::from(io::ErrorKind::AlreadyExists);
            return Err(LevyError::about(result)(exists));
        }
        let outcome = hold(self)?;
        let decision = self.bounds.explain(outcome.verdict.decision);
        let mut text = format!("decision: {decision}\n");
        for line in &outcome.verdict.summary {
            // Writing to a string cannot fail.
            let _ = writeln!(text, "  {line}");
        }
        let [new, old] = builds;
        let _ = write!(
            text,
            "games: {}\nlost on time: {} by the new build, {} by the old\n\
             new: {new}\nold: {old}\nmatch: {}\n{context}",
            outcome.verdict.endings,
            outcome.late.0,
            outcome.late.1,
            without_folders(self.arguments()),
        );
        fs::write(result, &text).map_err(LevyError::about(result))?;
        Ok(text)
    }
}

/// Reads what fastchess said and the games it wrote down.
fn judge(text: &str, record: &str) -> Result<Outcome, LevyError> {
    let late = late(record);
    match faults(record) - late.0 - late.1 {
        0 => Ok(Outcome {
            verdict: Verdict::read(text, record)?,
            late,
        }),
        count => Err(LevyError::Faults(count)),
    }
}

/// How many games the new build and the old one lost on time.
fn late(record: &str) -> (usize, usize) {
    let mut late = (0, 0);
    let games = record.split("[Event ");
    for game in games.filter(|game| game.contains("[Termination \"time forfeit\"]")) {
        let new_is_white = game.contains("[White \"New\"]");
        let white_won = game.contains("[Result \"1-0\"]");
        if new_is_white == white_won {
            late.1 += 1;
        } else {
            late.0 += 1;
        }
    }
    late
}

/// What a program prints, without the line break at the end.
/// A program that reports failure is an error.
fn output_of(program: &Path, arguments: &[&str]) -> Result<String, LevyError> {
    let output = Command::new(program).args(arguments).output();
    let output = output.map_err(LevyError::about(program))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        Ok(text)
    } else {
        Err(LevyError::Program(format!("{} failed", program.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::tests::ACCEPTED;

    fn duel() -> Duel {
        Duel {
            runner: "no-such-runner".into(),
            new: "C:/My Engines/new.exe".into(),
            old: "old.exe".into(),
            openings: "books/book.pgn".into(),
            clock: "40/60+0.6".to_string(),
            hash: 16,
            threads: 1,
            bounds: Bounds {
                low: -5.0,
                high: 0.0,
            },
            most_games: 401,
            at_once: 5,
            seed: 7,
            adjudicate: true,
            record: "C:/My Games/games.pgn".into(),
        }
    }

    fn game(white: &str, result: &str, ending: &str) -> String {
        format!(
            "[Event \"Test\"]\n[White \"{white}\"]\n[Result \"{result}\"]\n\
             [Termination \"{ending}\"]\n\n1. e4 {result}\n\n"
        )
    }

    #[test]
    fn the_runner_is_told_everything() {
        let arguments = duel().arguments();
        assert!(arguments.contains(&"cmd=C:/My Engines/new.exe".to_string()));
        let line = arguments.join(" ");
        for words in [
            "name=New -engine cmd=old.exe name=Old -openings",
            "-openings file=books/book.pgn format=pgn order=random -pgnout file=",
            "-each tc=40/60+0.6 option.Hash=16 option.Threads=1 -srand 7 -rounds 201 -games 2",
            "-repeat -concurrency 5 -sprt elo0=-5 elo1=0 alpha=0.05 beta=0.05 model=logistic",
            "-resign movecount=3 score=600 twosided=true -draw movenumber=34 movecount=8 score=20",
        ] {
            assert!(line.contains(words), "{words} is not in {line}");
        }
        let played_out = Duel {
            adjudicate: false,
            ..duel()
        };
        let line = played_out.arguments().join(" ");
        assert!(line.ends_with("model=logistic"), "{line}");
    }

    #[test]
    fn games_lost_on_time_are_counted_for_the_side_that_lost() {
        let record = [
            game("New", "0-1", "time forfeit"),
            game("Old", "1-0", "time forfeit"),
            game("New", "1-0", "time forfeit"),
            game("New", "1-0", "normal"),
            game("Old", "1-0", "adjudication"),
            game("Old", "*", "unterminated"),
        ];
        let outcome = judge(ACCEPTED, &record.concat()).unwrap();
        assert_eq!(outcome.late, (2, 1));
        assert_eq!(outcome.verdict.decision, Decision::Better);
        // An illegal move is no way to lose: the match says nothing then.
        let spoiled = record.concat() + &game("New", "0-1", "illegal move");
        assert!(matches!(
            judge(ACCEPTED, &spoiled),
            Err(LevyError::Faults(1))
        ));
    }

    #[test]
    fn decisions_follow_the_question() {
        let gain = Bounds {
            low: 0.0,
            high: 10.0,
        };
        let keep = duel().bounds;
        for (bounds, decision, words) in [
            (gain, Decision::Better, "passed: better"),
            (gain, Decision::NotBetter, "failed: not better"),
            (keep, Decision::Better, "passed: not worse"),
            (keep, Decision::NotBetter, "failed: worse"),
            (keep, Decision::Undecided, "undecided"),
        ] {
            assert_eq!(bounds.explain(decision), words);
        }
    }

    #[test]
    fn a_result_has_everything_and_is_never_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let result = folder.path().join("result.txt");
        let build = |name: &str, nodes: u32| Build {
            name: name.to_string(),
            bench: format!("{nodes} nodes 456 nps"),
            blob: "abc".to_string(),
        };
        let builds = [&build("Calvin 2", 20), &build("Calvin 1", 10)];
        let hold = |_: &Duel| judge(ACCEPTED, &game("Old", "1-0", "time forfeit"));
        let context = "runner: a\n";
        let text = duel().report(builds, context, &result, hold).unwrap();
        assert_eq!(fs::read_to_string(&result).unwrap(), text);
        for words in [
            "decision: passed: not worse\n  Elo: 90.00",
            "  Ptnml(0-2): [0, 0, 0, 0, 104]",
            "games: 1 decided\nlost on time: 1 by the new build, 0 by the old\n",
            "new: Calvin 2, bench 20 nodes 456 nps, git blob abc\nold: Calvin 1, bench 10",
            "match: -engine cmd=new.exe name=New",
            "file=book.pgn",
            // Not a folder, though it looks like one.
            "tc=40/60+0.6",
            "\nrunner: a\n",
        ] {
            assert!(text.contains(words), "{words} is not in {text}");
        }
        let again = duel().report(builds, context, &result, |_| unreachable_match());
        assert!(matches!(again, Err(LevyError::Io(..))));
    }

    fn unreachable_match() -> Result<Outcome, LevyError> {
        Err(LevyError::Program("the match was held".to_string()))
    }

    #[test]
    fn programs_that_are_not_engines_are_refused() {
        let examine = |program: &str| Build::examine(Path::new(program), 16, 1).unwrap_err();
        assert!(matches!(examine("no-such-engine"), LevyError::Io(..)));
        assert!(matches!(examine("git"), LevyError::Program(_)));
        assert!(output_of(Path::new("git"), &["no-such-command"]).is_err());
        let folder = tempfile::tempdir().unwrap();
        let duel = Duel {
            record: folder.path().join("games.pgn"),
            ..duel()
        };
        assert!(matches!(duel.play(), Err(LevyError::Io(..))));
    }
}
