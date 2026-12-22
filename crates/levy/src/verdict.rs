// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading what fastchess says about a match.
//!
//! These are sentences because fastchess 1.8.3 offers nothing better: the file
//! it saves (`config.json`) has the counts of games, but neither the test's
//! decision nor the estimate of the strength.

use std::fmt;

use crate::endings::Endings;
use crate::error::LevyError;

/// What the statistical test concluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The newcomer is better.
    Better,
    /// The newcomer is not better by enough.
    NotBetter,
    /// The games ran out before the test could tell.
    Undecided,
}

impl fmt::Display for Decision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Better => "better",
            Self::NotBetter => "not better",
            Self::Undecided => "undecided",
        })
    }
}

/// The result of a match, for the newcomer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// The test's conclusion.
    pub decision: Decision,
    /// fastchess's final summary, word for word: the estimated difference in
    /// strength with its error, and the counts of games.
    pub summary: Vec<String>,
    /// How the games ended.
    pub endings: Endings,
}

/// The lines of the summary worth keeping, by how they begin.
const KEPT: [&str; 6] = ["Elo: ", "LOS: ", "Games: ", "Ptnml", "LLR: ", "SPRT "];

impl Verdict {
    /// Finds the verdict in everything fastchess printed, and the endings in
    /// the record of the games.
    pub(crate) fn read(output: &str, record: &str) -> Result<Self, LevyError> {
        // Summaries appear during a match too. Only the last one counts.
        let last = output.rfind("\nResults of ").map(|start| start + 1);
        let last = last.and_then(|start| output.get(start..)).unwrap_or("");
        let summary: Vec<String> = last
            .lines()
            .filter(|line| KEPT.iter().any(|start| line.starts_with(start)))
            .map(|line| line.trim_end().to_string())
            .collect();
        if !summary.iter().any(|line| line.starts_with("Games: ")) {
            return Err(LevyError::Unreadable(end_of(output)));
        }
        let says = |words: &str| summary.iter().any(|line| line.contains(words));
        let decision = if says("H1 was accepted") {
            Decision::Better
        } else if says("H0 was accepted") {
            Decision::NotBetter
        } else {
            Decision::Undecided
        };
        Ok(Self {
            decision,
            summary,
            endings: Endings::read(record),
        })
    }
}

/// The last few lines of some output, for an error message.
pub(crate) fn end_of(output: &str) -> String {
    let lines: Vec<&str> = output.lines().rev().take(8).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const ACCEPTED: &str = "\
Started game 1 of 1000 (New vs Old)
--------------------------------------------------
Results of New vs Old (5000 nodes, 1t, 16MB, 8moves_v3.pgn):
Elo: 1.00 +/- 100.00, nElo: 1.00 +/- 100.00
Games: 10, Wins: 5, Losses: 5, Draws: 0, Points: 5.0 (50.00 %)
--------------------------------------------------
Results of New vs Old (5000 nodes, 1t, 16MB, 8moves_v3.pgn):
Elo: 90.00 +/- 30.00, nElo: 100.00 +/- 30.00
LOS: 100.00 %, DrawRatio: 0.00 %, PairsRatio: inf
Games: 208, Wins: 120, Losses: 60, Draws: 28, Points: 134.0 (64.42 %)
Ptnml(0-2): [0, 0, 0, 0, 104], WL/DD Ratio: -nan
LLR: 2.95 (100.2%) (-2.94, 2.94) [0.00, 10.00]
--------------------------------------------------
SPRT ([0.00, 10.00]) completed - H1 was accepted
Finished match
";

    #[test]
    fn reads_the_last_summary() {
        let verdict = Verdict::read(ACCEPTED, "").unwrap();
        assert_eq!(verdict.decision, Decision::Better);
        assert_eq!(verdict.summary.len(), 6);
        assert!(verdict.summary[0].starts_with("Elo: 90.00"));
    }

    #[test]
    fn other_decisions() {
        let rejected = ACCEPTED.replace("H1 was", "H0 was");
        let verdict = Verdict::read(&rejected, "").unwrap();
        assert_eq!(verdict.decision, Decision::NotBetter);
        let endless = ACCEPTED.replace("SPRT (", "(");
        let verdict = Verdict::read(&endless, "").unwrap();
        assert_eq!(verdict.decision, Decision::Undecided);
    }

    #[test]
    fn nonsense_is_an_error() {
        let error = Verdict::read("one\ntwo", "").unwrap_err();
        assert!(error.to_string().ends_with("one\ntwo"));
    }

    #[test]
    fn decisions_have_names() {
        let names = [Decision::Better, Decision::NotBetter, Decision::Undecided]
            .map(|decision| decision.to_string());
        assert_eq!(names, ["better", "not better", "undecided"]);
    }
}
