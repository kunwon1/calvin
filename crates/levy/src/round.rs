// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One round of learning: games, training, and a match to decide.

use std::fmt::Write;
use std::fs::{self, File};
use std::io::BufWriter;
use std::num::NonZero;
use std::path::{Path, PathBuf};

use kira_datagen::{DataError, GameSettings, Record, RecordFiles, generate, write_records};
use kira_net::Network;
use kira_train::{Lessons, TrainSettings, export, train};

use crate::contest::Contest;
use crate::duel::blob;
use crate::error::LevyError;
use crate::finish::{Finishing, finishing};
use crate::verdict::{Decision, Verdict};

/// One position of the newest data in this many is kept aside to check on.
const KEPT_ASIDE: usize = 20;

/// Where everything is kept.
#[derive(Clone, Debug)]
pub struct Folders {
    /// Networks that won their place: `kira-1.kira`, `kira-2.kira` and so on.
    pub networks: PathBuf,
    /// What happened in each round: `round-001.txt` and so on.
    pub results: PathBuf,
    /// Data, candidates and games, which can all be made again.
    pub work: PathBuf,
}

/// How to run a round.
#[derive(Clone, Debug)]
pub struct Plan {
    /// Games to play for data.
    pub games: u32,
    /// Positions to look at for each move of those games.
    pub nodes: u64,
    /// Threads to play them with. Does not change the data.
    pub threads: NonZero<usize>,
    /// The first round whose data to train on, with all that came after it. A
    /// round before it trains on its own data only.
    pub since: u32,
    /// How to train. The seed is replaced by the round's number, and the first
    /// round ignores scores, which then come from random numbers.
    pub training: TrainSettings,
    /// Won endgames of each kind to let the new network finish.
    pub endgames: usize,
    /// Lines to add to every result: versions and anything else that someone
    /// who wants to repeat it has to know.
    pub context: String,
}

/// What a round came to.
#[derive(Clone, Debug)]
pub struct RoundReport {
    /// Which round it was.
    pub number: u32,
    /// What the match said.
    pub verdict: Verdict,
    /// The number of the new best network, if there is one.
    pub promoted: Option<u32>,
}

/// The best network so far and its number, or `None` before the first.
///
/// # Errors
///
/// Fails if the folder cannot be read.
pub fn best_network(networks: &Path) -> Result<Option<(u32, PathBuf)>, LevyError> {
    highest(networks, "kira-", ".kira")
}

/// The file with the highest number in its name.
fn highest(folder: &Path, start: &str, end: &str) -> Result<Option<(u32, PathBuf)>, LevyError> {
    let mut best = None;
    for entry in fs::read_dir(folder).map_err(LevyError::about(folder))? {
        let path = entry.map_err(LevyError::about(folder))?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        let number = name
            .and_then(|name| name.strip_prefix(start)?.strip_suffix(end))
            .and_then(|number| number.parse().ok());
        if let Some(number) = number {
            best = best.max(Some((number, path)));
        }
    }
    Ok(best)
}

/// Runs the next round. `describe` turns the networks into a match, `hold`
/// holds it, and `say` is told how things are going.
///
/// The round's number is also its seed, so every round plays different games.
///
/// # Errors
///
/// Fails if any part does. What is already finished stays in the folders.
pub fn run_round(
    folders: &Folders,
    plan: &Plan,
    describe: impl Fn(u32, PathBuf, Option<PathBuf>) -> Contest,
    hold: impl Fn(&Contest) -> Result<Verdict, LevyError>,
    say: impl Fn(&str),
) -> Result<RoundReport, LevyError> {
    let last = highest(&folders.results, "round-", ".txt")?;
    let number = last.map_or(1, |(number, _)| number + 1);
    let best = best_network(&folders.networks)?;
    let network = match &best {
        Some((_, path)) => {
            let bytes = fs::read(path).map_err(LevyError::about(path))?;
            Network::from_bytes(&bytes).map_err(LevyError::part)?
        }
        None => Network::random(1),
    };
    let best_name = best
        .as_ref()
        .map_or("random numbers".to_string(), |(n, _)| format!("kira-{n}"));
    say(&format!(
        "round {number}: {} games by {best_name}",
        plan.games
    ));

    let seed = u64::from(number);
    let settings = GameSettings { nodes: plan.nodes };
    let data = generate(&network, settings, seed, plan.games, plan.threads);
    let data = data.map_err(LevyError::part)?;
    let path = data_path(folders, number);
    let file = File::create(&path).map_err(LevyError::about(&path))?;
    write_records(BufWriter::new(file), &data.records).map_err(LevyError::about(&path))?;
    let fingerprint = blob(&path)?;
    say(&format!(
        "{} positions, {} games decided",
        data.records.len(),
        data.decided
    ));

    let (training, validation) = gather(folders, plan, number, data.records.len())?;
    let trained_on = training.count();
    let settings = TrainSettings {
        seed,
        lessons: Lessons {
            // The first player's scores come from random numbers.
            score_share: if best.is_some() {
                plan.training.lessons.score_share
            } else {
                0.0
            },
            ..plan.training.lessons
        },
        ..plan.training
    };
    let mut loss = f64::INFINITY;
    let model = train(training, &validation, &settings, |report| {
        loss = loss.min(report.validation_loss);
        say(&format!(
            "epoch {}: loss {:.5}, on positions kept aside {:.5}",
            report.epoch, report.training_loss, report.validation_loss
        ));
    });
    let model = model.map_err(LevyError::part)?;
    let candidate = folders.work.join(format!("round-{number:03}.kira"));
    let trained = export(&model).map_err(LevyError::part)?;
    let bytes = trained.to_bytes();
    fs::write(&candidate, &bytes).map_err(LevyError::about(&candidate))?;

    let old = best.as_ref().map(|(_, path)| path.clone());
    let contest = describe(number, candidate, old);
    let finished = finishing(&trained, plan.endgames, contest.nodes);
    let finished = finished.map_err(LevyError::part)?;
    say(&format!("won endgames finished: {finished}"));
    let verdict = hold(&contest)?;
    say(&format!("games: {}", verdict.endings));
    let promoted = if verdict.decision == Decision::Better {
        let promoted = best.map_or(1, |(number, _)| number + 1);
        let path = folders.networks.join(format!("kira-{promoted}.kira"));
        fs::write(&path, &bytes).map_err(LevyError::about(&path))?;
        Some(promoted)
    } else {
        None
    };

    let facts = Facts {
        number,
        opponent: &best_name,
        decided: data.decided,
        fingerprint: &fingerprint,
        trained_on,
        settings: &settings,
        loss,
        finished,
        verdict: &verdict,
        promoted,
    };
    let text = facts.describe(plan, &contest);
    let path = folders.results.join(format!("round-{number:03}.txt"));
    fs::write(&path, text).map_err(LevyError::about(&path))?;
    Ok(RoundReport {
        number,
        verdict,
        promoted,
    })
}

/// Everything about a round that belongs in its result.
struct Facts<'a> {
    number: u32,
    opponent: &'a str,
    decided: usize,
    /// Of the file of data, for whoever makes it again.
    fingerprint: &'a str,
    trained_on: u64,
    settings: &'a TrainSettings,
    loss: f64,
    finished: Finishing,
    verdict: &'a Verdict,
    promoted: Option<u32>,
}

impl Facts<'_> {
    fn describe(&self, plan: &Plan, contest: &Contest) -> String {
        let decision = match self.promoted {
            Some(promoted) => format!("better, and is now kira-{promoted}"),
            None => self.verdict.decision.to_string(),
        };
        let mut text = format!("round: {}\ndecision: {decision}\n", self.number);
        for line in &self.verdict.summary {
            // Writing to a string cannot fail.
            let _ = writeln!(text, "  {line}");
        }
        let _ = write!(
            text,
            "games: {}
won endgames finished: {}
opponent: {opponent}
data: {} games by {opponent}, seed {}, {} positions a move, {} games decided, git blob {}
trained on: {} positions from rounds {} to {}
training: {:?}
loss on positions kept aside: {:.5}
match: {}
{}",
            self.verdict.endings,
            self.finished,
            plan.games,
            self.number,
            plan.nodes,
            self.decided,
            self.fingerprint,
            self.trained_on,
            plan.since.min(self.number),
            self.number,
            self.settings,
            self.loss,
            contest.without_folders(),
            plan.context,
            opponent = self.opponent,
        );
        text
    }
}

fn data_path(folders: &Folders, round: u32) -> PathBuf {
    folders.work.join(format!("round-{round:03}.data"))
}

/// The positions to train on and those to check on. The newest games go aside,
/// because those are by the best player so far. `newest` says how many those
/// are.
fn gather(
    folders: &Folders,
    plan: &Plan,
    number: u32,
    newest: usize,
) -> Result<(RecordFiles, Vec<Record>), LevyError> {
    let mut training = RecordFiles::default();
    for round in plan.since.min(number)..=number {
        let path = data_path(folders, round);
        training.add(&path).map_err(|error| match error {
            DataError::Io(error) => LevyError::about(&path)(error),
            other => LevyError::part(other),
        })?;
    }
    let aside = training.take_last(u64::try_from(newest / KEPT_ASIDE).unwrap_or(0));
    Ok((training, aside.map_err(LevyError::part)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::tests::ACCEPTED;
    use tempfile::TempDir;

    fn folders() -> (TempDir, Folders) {
        let root = tempfile::tempdir().unwrap();
        let folders = Folders {
            networks: root.path().join("networks"),
            results: root.path().join("results"),
            work: root.path().join("work"),
        };
        for folder in [&folders.networks, &folders.results, &folders.work] {
            fs::create_dir_all(folder).unwrap();
        }
        (root, folders)
    }

    fn plan() -> Plan {
        Plan {
            games: 6,
            nodes: 60,
            threads: NonZero::new(2).unwrap(),
            since: 2,
            training: TrainSettings {
                epochs: 2,
                batch: 64,
                ..TrainSettings::default()
            },
            endgames: 2,
            context: "engine: abc\n".to_string(),
        }
    }

    fn describe(number: u32, new: PathBuf, old: Option<PathBuf>) -> Contest {
        Contest {
            runner: PathBuf::new(),
            engine: "calvin".into(),
            new,
            old,
            openings: "book.pgn".into(),
            nodes: 10,
            most_games: 2,
            bounds: None,
            at_once: 1,
            seed: number,
            record: "games.pgn".into(),
        }
    }

    #[test]
    fn winners_are_kept_and_losers_are_not() {
        let (_root, folders) = folders();
        let run = |output: String| {
            run_round(
                &folders,
                &plan(),
                describe,
                |_| Verdict::read(&output, ""),
                |_| {},
            )
            .unwrap()
        };
        let first = run(ACCEPTED.to_string());
        assert_eq!((first.number, first.promoted), (1, Some(1)));
        let second = run(ACCEPTED.replace("H1 was", "H0 was"));
        assert_eq!((second.number, second.promoted), (2, None));
        let third = run(ACCEPTED.to_string());
        assert_eq!((third.number, third.promoted), (3, Some(2)));

        let (number, path) = best_network(&folders.networks).unwrap().unwrap();
        assert_eq!(number, 2);
        let best = fs::read(path).unwrap();
        assert_eq!(best, fs::read(folders.work.join("round-003.kira")).unwrap());

        let text = |round: &str| fs::read_to_string(folders.results.join(round)).unwrap();
        let first = text("round-001.txt");
        assert!(
            first.contains("decision: better, and is now kira-1"),
            "{first}"
        );
        assert!(first.contains("opponent: random numbers"));
        assert!(first.contains("score_share: 0.0"));
        assert!(first.contains("  Games: 208, Wins: 120"));
        assert!(first.contains("won endgames finished: queen against king "));
        assert!(first.contains("games: 0 decided\n"));
        let second = text("round-002.txt");
        assert!(second.contains("decision: not better\n"), "{second}");
        assert!(second.contains("opponent: kira-1\n"));
        assert!(second.contains("score_share: 0.5"));
        assert!(second.contains("seed 2"));
        let data = blob(&data_path(&folders, 2)).unwrap();
        assert_eq!(data.len(), 40);
        assert!(second.contains(&format!(" decided, git blob {data}\n")));
        assert!(second.contains("option.EvalFile=round-002.kira"));
        assert!(second.ends_with("engine: abc\n"));
    }

    #[test]
    fn training_uses_every_round_since_the_first() {
        let (_root, folders) = folders();
        let records = generate(
            &Network::random(1),
            GameSettings { nodes: 60 },
            1,
            4,
            NonZero::<usize>::MIN,
        );
        let records = records.unwrap().records;
        for round in 1..=4 {
            let file = File::create(data_path(&folders, round)).unwrap();
            write_records(file, &records).unwrap();
        }
        let count = |number| {
            let (training, aside) = gather(&folders, &plan(), number, records.len()).unwrap();
            assert_eq!(aside.len(), records.len() / KEPT_ASIDE);
            usize::try_from(training.count()).unwrap() + aside.len()
        };
        assert_eq!(count(1), records.len());
        assert_eq!(count(2), records.len());
        assert_eq!(count(3), 2 * records.len());
        assert_eq!(count(4), 3 * records.len());
        fs::remove_file(data_path(&folders, 3)).unwrap();
        let lost = gather(&folders, &plan(), 4, 0).unwrap_err().to_string();
        assert!(lost.contains("round-003.data"), "{lost}");
    }

    #[test]
    fn a_failed_match_leaves_no_result() {
        let (root, folders) = folders();
        let fail = |_: &Contest| Err(LevyError::Faults(1));
        assert!(run_round(&folders, &plan(), describe, fail, |_| {}).is_err());
        assert!(
            highest(&folders.results, "round-", ".txt")
                .unwrap()
                .is_none()
        );
        assert!(best_network(&folders.networks).unwrap().is_none());
        root.close().unwrap();
        assert!(best_network(&folders.networks).is_err());
    }
}
