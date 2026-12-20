// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks that the search finds forced checkmates.
//!
//! The positions are our own: some from random games, some with a few pieces
//! put down at random. A solver that only knows "every reply loses" decides
//! which of them are forced checkmates, and in how many moves. The search must
//! then find the same, whatever its evaluator believes.

use std::thread;

use calvin_core::{Position, Rng};
use calvin_search::{Game, Limits, Search, StopSignal, TableError, TranspositionTable};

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
fn solve(seed: u64) -> Result<[u32; 3], TableError> {
    let mut rng = Rng::new(seed);
    let table = TranspositionTable::new(1)?;
    let stop = StopSignal::default();
    // This evaluator wants to lose, so only the rules can lead to checkmate.
    let perverse = |position: &Position| {
        let mine = position.pieces_of(position.side_to_move());
        mine.into_iter().map(|_| -1).sum()
    };
    let search = Search::new(&perverse, &table, &stop);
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
        let found = search.run(&game, &Limits::depth(plies), |_| {});

        let score = found.lines[0].score;
        assert_eq!(score.plies_to_mate(), Some(plies.into()), "{position}");
        assert!(score.value() > 0, "{position}");
        if let Some(mv) = found.best_move() {
            position.make(mv);
        }
        assert!(must_be_mated(&mut position, shortest - 1), "{position}");
        solved[usize::from(shortest) - 1] += 1;
    }
    Ok(solved)
}

#[test]
fn finds_every_forced_checkmate() {
    let solved = thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|seed| scope.spawn(move || solve(seed)))
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap().unwrap())
            .fold([0; 3], |[a, b, c], [d, e, f]| [a + d, b + e, c + f])
    });
    // There must be checkmates of every length, or this proves little.
    assert!(solved.iter().all(|&count| count >= 20), "{solved:?}");
}
