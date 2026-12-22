// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the games of a match ended.
//!
//! The result alone hid a bug once: Calvin kept giving away won games by
//! repetition. This looks for that and for anything like it.
//!
//! The record of games is read by hand, here and in the rest of Levy, because
//! chess crates are not allowed (docs/standards.md, section 5) and only a few
//! tags and comments matter.

use std::collections::BTreeMap;
use std::fmt;

/// How far ahead a player must think it is, on average over its last few
/// moves, for a draw to count as a lead given away. In pawns, as fastchess
/// writes evaluations. Builds from before 2026-12-22 give about a tenth more
/// for the same position.
const LEAD: f64 = 1.0;

/// Over how many of its own moves a player's opinion is averaged.
const MOVES: usize = 5;

/// How the games of a match ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Endings {
    /// Games that somebody won.
    pub decided: u32,
    /// For each kind of draw, how many there were, and in how many of them a
    /// player gave away a lead.
    pub draws: BTreeMap<String, (u32, u32)>,
}

impl Endings {
    /// Reads a record written by fastchess. Unfinished games do not count.
    pub(crate) fn read(record: &str) -> Self {
        let mut endings = Self::default();
        for game in record.split("[Event ").skip(1) {
            if game.contains("[Result \"1-0\"]") || game.contains("[Result \"0-1\"]") {
                endings.decided += 1;
            } else if game.contains("[Result \"1/2-1/2\"]") {
                let kind = kind_of_draw(game);
                let (count, given_away) = endings.draws.entry(kind).or_default();
                *count += 1;
                *given_away += u32::from(lead_was_given_away(&opinions(game)));
            }
        }
        endings
    }
}

impl fmt::Display for Endings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} decided", self.decided)?;
        for (kind, (count, given_away)) in &self.draws {
            write!(f, "; {count} drawn by {kind}")?;
            if *given_away > 0 {
                write!(f, " ({given_away} from a lead)")?;
            }
        }
        Ok(())
    }
}

/// What fastchess says after the last move, such as `3-fold repetition`.
fn kind_of_draw(game: &str) -> String {
    let words = game.rsplit_once("Draw by ").map_or("", |(_, rest)| rest);
    let end = words.find('}').unwrap_or(0);
    let kind = words.get(..end).unwrap_or("").split_whitespace();
    let kind = kind.collect::<Vec<_>>().join(" ");
    if kind.is_empty() {
        "an unknown rule".to_string()
    } else {
        kind
    }
}

/// What each player thought after each of its moves, from its own side. The
/// comments look like `{+1.25/8 0.010s}`, with no sign for exactly zero.
fn opinions(game: &str) -> Vec<f64> {
    game.split('{')
        .skip(1)
        .filter_map(|comment| {
            let (opinion, _) = comment.split_once('/')?;
            let (sign, size) = match opinion.strip_prefix('-') {
                Some(size) => (-1.0, size),
                None => (1.0, opinion.strip_prefix('+').unwrap_or(opinion)),
            };
            // A checkmate in sight, such as `M5`, is as good as it gets.
            if size.starts_with('M') {
                Some(sign * 100.0)
            } else {
                size.parse::<f64>().ok().map(|size| sign * size)
            }
        })
        .collect()
}

/// Whether either player thought it was well ahead near the end.
///
/// The very last opinion is left out: by then the draw is in sight.
fn lead_was_given_away(opinions: &[f64]) -> bool {
    let before_the_end = opinions.split_last().map_or(opinions, |(_, rest)| rest);
    [0, 1].into_iter().any(|player| {
        let own = before_the_end.iter().rev().skip(player).step_by(2);
        let own: Vec<f64> = own.take(MOVES).copied().collect();
        let total: f64 = own.iter().sum();
        own.len() == MOVES && total / 5.0 >= LEAD
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(result: &str, moves: &str) -> String {
        format!("[Event \"Test\"]\n[Result \"{result}\"]\n\n{moves} {result}\n\n")
    }

    /// Moves by two players who think `first` and `second` of their chances.
    fn moves(first: &str, second: &str, end: &str) -> String {
        let pair = format!("1. Qe5+ {{{first}/8 0.01s}} Kf8 {{{second}/8 0.01s}} ");
        pair.repeat(6) + &format!("Qe5+ {{0.00/8 0.01s, {end}}}")
    }

    #[test]
    fn endings_are_counted() {
        let repetition = "Draw by 3-fold\nrepetition";
        let record = [
            game("1-0", "Qh7# {+M1/8 0.01s, White mates}"),
            game("1/2-1/2", &moves("+1.23", "-1.10", repetition)),
            game("1/2-1/2", &moves("+0.20", "0.00", repetition)),
            game("1/2-1/2", &moves("-M9", "+M8", "Draw by fifty moves rule")),
            game("1/2-1/2", "Kf8"),
            game("*", "e4 {+0.10/4 0.01s}"),
        ];
        let endings = Endings::read(&record.concat());
        assert_eq!(endings.decided, 1);
        assert_eq!(endings.draws["3-fold repetition"], (2, 1));
        assert_eq!(endings.draws["fifty moves rule"], (1, 1));
        assert_eq!(endings.draws["an unknown rule"], (1, 0));
        let text = endings.to_string();
        assert!(text.starts_with("1 decided; "), "{text}");
        assert!(
            text.contains("2 drawn by 3-fold repetition (1 from a lead)"),
            "{text}"
        );
    }

    #[test]
    fn zeros_without_a_sign_are_opinions_too() {
        let text = "a {+0.50/3 1s} b {0.00/3 1s} c {-0.25/3 1s}";
        let found = opinions(text);
        assert_eq!(found.len(), 3);
        assert!(found[1].abs() < 1e-9 && found[2] < 0.0);
    }

    #[test]
    fn a_short_game_gives_nothing_away() {
        assert!(!lead_was_given_away(&[]));
        assert!(!lead_was_given_away(&[5.0; 6]));
        assert!(lead_was_given_away(&[5.0; 12]));
    }
}
