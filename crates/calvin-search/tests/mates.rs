// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks that the search finds forced checkmates.
//!
//! The positions are our own: some from random games, some with a few pieces
//! put down at random. A solver that only knows "every reply loses" decides
//! which of them are forced checkmates, and in how many moves. The search must
//! then find the same, whatever its evaluator believes.
//!
//! Two tests (decision 38). Without reductions, a search `n` plies deep must
//! find every checkmate in `n` plies: the core search is exact. With them,
//! moves late in the order are looked at less deeply on purpose, so the search
//! may need a few plies more, but no more than [`SLACK`].

use std::thread;

use calvin_core::{Position, Rng};
use calvin_search::{Game, Limits, Search, StopSignal, TableError, TranspositionTable};

/// How many plies more than the checkmate's length the full search may need.
/// Measured on 15 times as many positions, 2026-12-27: two plies are not
/// enough for one or two of about 450 checkmates, with or without history
/// pruning. Three are for all.
const SLACK: u8 = 3;

/// Whether the player to move can force checkmate within `moves` moves.
fn can_mate(position: &mut Position, moves: u8) -> bool {
    moves > 0
        && position.legal_moves().iter().any(|&mv| {
            let undo = position.make(mv);
            let works = must_be_mated(position, moves - 1);
            position.unmake(mv, undo);
            works
        })
}

/// Whether the player to move is checkmated now, or within `moves` more moves
/// of the opponent whatever they do.
fn must_be_mated(position: &mut Position, moves: u8) -> bool {
    let replies = position.legal_moves();
    if replies.is_empty() {
        return position.in_check();
    }
    moves > 0
        && replies.iter().all(|&mv| {
            let undo = position.make(mv);
            let works = can_mate(position, moves);
            position.unmake(mv, undo);
            works
        })
}

/// A position some way into a random game.
fn from_random_game(rng: &mut Rng) -> Option<Position> {
    let mut position = Position::start();
    for _ in 0..40 + rng.next_u64() % 100 {
        let moves = position.legal_moves();
        position.make(*rng.choose(&moves)?);
    }
    (position.halfmove_clock() < 90).then_some(position)
}

/// Two kings and a few pieces on random squares, if that happens to be legal.
fn from_random_squares(rng: &mut Rng) -> Option<Position> {
    let mut board = [[' '; 8]; 8];
    for piece in ['K', 'k', 'Q', 'R', 'N', 'p', 'r'] {
        let [file, rank, ..] = rng.next_u64().to_be_bytes();
        board[usize::from(rank % 8)][usize::from(file % 8)] = piece;
    }
    let rank_text = |rank: [char; 8]| rank.map(|c| if c == ' ' { '1' } else { c });
    let ranks: Vec<String> = board
        .into_iter()
        .map(|rank| rank_text(rank).iter().collect())
        .collect();
    let side = rng.choose(&["w", "b"])?;
    format!("{} {side} - - 0 1", ranks.join("/")).parse().ok()
}

/// Solves random positions and counts the checkmates in one, two and three.
///
/// With `reductions`, the search may look `SLACK` plies further and still
/// must find a checkmate that works, though perhaps not the shortest.
fn solve(seed: u64, reductions: bool) -> Result<[u32; 3], TableError> {
    let mut rng = Rng::new(seed);
    let table = TranspositionTable::new(1)?;
    let stop = StopSignal::default();
    // This evaluator wants to lose, so only the rules can lead to checkmate.
    let perverse = |position: &Position| {
        let mine = position.pieces_of(position.side_to_move());
        mine.into_iter().map(|_| -1).sum()
    };
    let search = Search::new(&perverse, &table, &stop);
    let search = if reductions {
        search
    } else {
        search.without_reductions()
    };
    let slack = if reductions { SLACK } else { 0 };
    let mut solved = [0; 3];
    for round in 0..600 {
        let (position, deepest) = if round % 2 == 0 {
            (from_random_game(&mut rng), 2)
        } else {
            (from_random_squares(&mut rng), 3)
        };
        let Some(mut position) = position else {
            continue;
        };
        let Some(shortest) = (1..=deepest).find(|&moves| can_mate(&mut position, moves)) else {
            continue;
        };
        table.clear();
        let plies = 2 * shortest - 1;
        let game = Game::new(position.clone());
        let found = search.run(&game, &Limits::depth(plies + slack), |_| {});

        let score = found.lines[0].score;
        assert!(score.value() > 0, "{position}: {score:?}");
        let mate = score.plies_to_mate().unwrap_or_default();
        assert!(
            mate > 0,
            "{position}: no checkmate in {} plies",
            plies + slack
        );
        assert!(mate >= plies.into(), "{position}: shorter than possible");
        assert!(mate <= (plies + slack).into(), "{position}: {mate} plies");
        if slack == 0 {
            assert_eq!(mate, plies.into(), "{position}");
        }
        if let Some(mv) = found.best_move() {
            position.make(mv);
        }
        let moves_left = u8::try_from(mate / 2).unwrap_or(u8::MAX);
        assert!(must_be_mated(&mut position, moves_left), "{position}");
        solved[usize::from(shortest) - 1] += 1;
    }
    Ok(solved)
}

#[test]
fn finds_every_forced_checkmate_without_reductions() {
    let solved = solve_on_four_threads(false).unwrap();
    // There must be checkmates of every length, or this proves little.
    assert!(solved.iter().all(|&count| count >= 20), "{solved:?}");
}

#[test]
fn finds_every_forced_checkmate_within_the_slack() {
    let solved = solve_on_four_threads(true).unwrap();
    assert!(solved.iter().all(|&count| count >= 20), "{solved:?}");
}

/// The checkmates of each length solved, on four threads with different
/// positions, or `None` if one failed.
fn solve_on_four_threads(reductions: bool) -> Option<[u32; 3]> {
    thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|seed| scope.spawn(move || solve(seed, reductions)))
            .collect();
        threads.into_iter().try_fold([0; 3], |[a, b, c], thread| {
            let [d, e, f] = thread.join().ok()?.ok()?;
            Some([a + d, b + e, c + f])
        })
    })
}
