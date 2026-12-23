// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks the search against one with no shortcuts.
//!
//! Alpha-beta leaves out moves that cannot matter. The search here leaves out
//! nothing, so it is slow and easy to trust, and both must agree on the score.
//! Both look one ply further from a position in check, except at the root and
//! among the exchanges at the end of the depth (decision 39), so they search
//! the same tree.

use calvin_core::{MoveKind, Position, Rng, Square};
use calvin_search::{
    Game, Limits, MAX_PLY, Score, Search, StopSignal, TranspositionTable, exchange,
};

/// Opinions that mean nothing but never change.
fn arbitrary(position: &Position) -> i32 {
    let [low, high, ..] = position.key().value().to_le_bytes();
    i32::from(i16::from_le_bytes([low, high])) / 64
}

/// The score of a position, found by trying everything.
///
/// `last` is where the last move landed, once the depth has run out, and how
/// many moves there have been since.
fn minimax(position: &mut Position, depth: u8, ply: u8, last: Option<(Square, u8)>) -> Score {
    let moves = position.legal_moves();
    if ply > 0 && position.has_insufficient_material() {
        return Score::DRAW;
    }
    let in_check = position.in_check();
    // The check extension, as in the search: not at the root, and not among
    // the exchanges at the end of the depth, which `last` marks.
    let full_width = depth > 0 || last.is_none();
    let depth = if ply > 0 && in_check && full_width && ply < MAX_PLY / 2 {
        depth + 1
    } else {
        depth
    };
    if moves.is_empty() {
        return if in_check {
            Score::mated_at(ply)
        } else if depth > 0 {
            Score::DRAW
        } else {
            // Among the exchanges, stalemate is not noticed.
            Score::evaluation(arbitrary(position))
        };
    }
    let everything = depth > 0 || in_check;
    let mut best = if everything {
        -Score::INFINITE
    } else {
        Score::evaluation(arbitrary(position))
    };
    for &mv in &*moves {
        let forcing = matches!(
            mv.kind(),
            MoveKind::Capture | MoveKind::EnPassant | MoveKind::Promotion(_)
        );
        // After six moves, only captures on the square of the last one.
        let follows = last.is_none_or(|(square, count)| count < 6 || square == mv.to());
        if everything || forcing && follows && exchange(position, mv) >= 0 {
            let undo = position.make(mv);
            let count = last.map_or(0, |(_, count)| count);
            let last = (depth == 0).then_some((mv.to(), count + 1));
            best = best.max(-minimax(position, depth.saturating_sub(1), ply + 1, last));
            position.unmake(mv, undo);
        }
    }
    best
}

#[test]
fn shortcuts_do_not_change_the_score() {
    let mut rng = Rng::new(8);
    // With no table, a search at one depth is exactly minimax.
    let table = TranspositionTable::new(0).unwrap();
    let stop = StopSignal::default();
    let search = Search::new(&arbitrary, &table, &stop).without_reductions();
    let mut compared = 0;
    for _ in 0..60 {
        let mut position = Position::start();
        for _ in 0..120 {
            let moves = position.legal_moves();
            let Some(&mv) = rng.choose(&moves) else {
                break;
            };
            position.make(mv);
            // Crowded positions take too long without shortcuts.
            let few = position.occupied().count() <= 12 && position.halfmove_clock() < 90;
            if few && !position.legal_moves().is_empty() {
                for depth in 1..=2 {
                    let game = Game::new(position.clone());
                    let found = search.run(&game, &Limits::depth(depth), |_| {});
                    let expected = minimax(&mut position, depth, 0, None);
                    assert_eq!(found.lines[0].score, expected, "{position} at {depth}");
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 100, "{compared} compared");
}
