// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine's scores are worth, found from finished games.
//!
//! By convention a score of 100 centipawns is an even chance of winning. This
//! finds the score at which Calvin really won half of its own games.

use std::collections::BTreeMap;
use std::fmt;

/// How often a player won after each score it gave a position of its own.
///
/// Every game counts once, however long it was: its moves share one result,
/// and long games are mostly level endings that say little.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally(BTreeMap<i32, (f64, f64)>);

/// How a score turns into a chance of winning, along a logistic curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// The score with an even chance of winning.
    pub even: f64,
    /// How much more score multiplies the odds of winning by e.
    pub spread: f64,
}

impl Tally {
    /// Reads the games fastchess wrote down, looking only at the scores that
    /// `player` gave. Moves from the opening book, forced checkmates and
    /// unfinished games are left out.
    #[must_use]
    pub fn of_games(record: &str, player: &str) -> Self {
        let mut tally = Self::default();
        for game in record.split("[Event ").skip(1) {
            let won = |result: &str| game.contains(&format!("[Result \"{result}\"]"));
            for (colour, first, win) in [("White", 0, "1-0"), ("Black", 1, "0-1")] {
                let plays = game.contains(&format!("[{colour} \"{player}\"]"));
                if plays && !won("*") {
                    let comments = game.split('{').skip(1 + first).step_by(2);
                    let scores: Vec<i32> = comments.filter_map(score).collect();
                    tally.add(&scores, won(win));
                }
            }
        }
        tally
    }

    /// Counts one game, spread evenly over the scores given in it.
    fn add(&mut self, scores: &[i32], won: bool) {
        let count: f64 = scores.iter().map(|_| 1.0).sum();
        for score in scores {
            let (games, wins) = self.0.entry(*score).or_default();
            *games += 1.0 / count;
            if won {
                *wins += 1.0 / count;
            }
        }
    }

    /// Reads a table that was written with `to_string`, passing over any
    /// other lines.
    #[must_use]
    pub fn from_table(text: &str) -> Self {
        let row = |line: &str| {
            let words: Vec<&str> = line.split(' ').collect();
            let [score, games, wins] = words[..] else {
                return None;
            };
            let share = (games.parse().ok()?, wins.parse().ok()?);
            Some((score.parse().ok()?, share))
        };
        Self(text.lines().filter_map(row).collect())
    }

    /// The curve that makes these results likeliest (logistic regression, by
    /// Newton's method). None if they do not settle one, as when every game
    /// was won.
    #[must_use]
    pub fn scale(&self) -> Option<Scale> {
        // The log-odds of winning are slope * score + level.
        let (mut slope, mut level) = (0.0_f64, 0.0_f64);
        for _ in 0..100 {
            let [mut by_slope, mut by_level] = [0.0; 2];
            let [mut both_slope, mut mixed, mut both_level] = [0.0; 3];
            for (score, (games, wins)) in &self.0 {
                let score = f64::from(*score);
                let chance = 1.0 / (1.0 + (-(slope * score + level)).exp());
                let missing = wins - games * chance;
                let weight = games * chance * (1.0 - chance);
                by_slope += missing * score;
                by_level += missing;
                both_slope += weight * score * score;
                mixed += weight * score;
                both_level += weight;
            }
            let determinant = both_slope * both_level - mixed * mixed;
            let step = (by_slope * both_level - by_level * mixed) / determinant;
            slope += step;
            level += (by_level * both_slope - by_slope * mixed) / determinant;
            if !slope.is_finite() || !level.is_finite() {
                return None;
            }
            if step.abs() < 1e-12 {
                return (slope > 0.0).then(|| Scale {
                    even: -level / slope,
                    spread: 1.0 / slope,
                });
            }
        }
        None
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (score, (games, wins)) in &self.0 {
            writeln!(f, "{score} {games:.4} {wins:.4}")?;
        }
        Ok(())
    }
}

/// The score a comment such as `+1.25/8 0.010s}` begins with, in hundredths.
fn score(comment: &str) -> Option<i32> {
    let (score, _) = comment.split_once('/')?;
    let (_, digits) = score.split_once('.')?;
    (digits.len() == 2).then(|| score.replace('.', "").parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_search::Score;

    #[test]
    fn a_game_counts_once_for_the_player_asked_about() {
        let game = |white: &str, black: &str, result: &str| {
            format!(
                "[Event \"Test\"]\n[White \"{white}\"]\n[Black \"{black}\"]\n\
                 [Result \"{result}\"]\n\n1. e4 {{book}} e5 {{book}} 2. Nf3 {{+0.50/8 0.1s}} \
                 Nc6 {{-0.25/8 0.1s}} 3. d4 {{0.00/8 0.1s}} d5 {{-1.25/8 0.1s}} \
                 4. Qh5 {{+M3/8 0.1s}} {result}\n\n"
            )
        };
        let record = [
            game("New", "Old", "1-0"),
            game("Old", "New", "1-0"),
            game("Old", "New", "1/2-1/2"),
            game("New", "Old", "*"),
        ];
        let tally = Tally::of_games(&record.concat(), "New");
        let expected = [
            (-125, (1.0, 0.0)),
            (-25, (1.0, 0.0)),
            (0, (0.5, 0.5)),
            (50, (0.5, 0.5)),
        ];
        assert_eq!(tally, Tally(expected.into()));
        let written = format!("a table\nscore games wins\n{tally}");
        assert_eq!(Tally::from_table(&written), tally);
    }

    #[test]
    fn finds_the_curve_the_results_came_from() {
        let row = |score: i32| {
            let chance = 1.0 / (1.0 + ((120.0 - f64::from(score)) / 80.0).exp());
            (score, (3.0, 3.0 * chance))
        };
        let tally = Tally((-40..=40).map(|step| row(step * 10)).collect());
        let scale = tally.scale().unwrap();
        assert!((scale.even - 120.0).abs() < 1e-6, "{scale:?}");
        assert!((scale.spread - 80.0).abs() < 1e-6, "{scale:?}");
    }

    #[test]
    fn results_that_settle_nothing_give_no_curve() {
        for rows in [
            vec![],
            vec![(0, (1.0, 1.0)), (50, (1.0, 1.0))],
            vec![(0, (2.0, 1.5)), (50, (2.0, 0.5))],
        ] {
            assert_eq!(Tally(rows.into_iter().collect()).scale(), None);
        }
    }

    /// The factor in the engine is the one its own games give.
    #[test]
    fn the_engine_uses_what_was_found() {
        let even = |table| Tally::from_table(table).scale().unwrap().even;
        let new = include_str!("../../../results/centipawns-kira-17-1-2026-12-23.txt");
        let twin = include_str!("../../../results/centipawns-kira-17-2-2026-12-23.txt");
        // The build that played those games showed 111 of its units as 100.
        let units = f64::midpoint(even(new), even(twin)) * 1.11;
        assert!((units - f64::from(Score::PAWN)).abs() <= 0.5, "{units}");
    }
}
