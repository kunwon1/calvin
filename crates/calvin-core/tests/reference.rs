// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks the move generator against a second one that works differently.
//!
//! The one here uses no bitboards, tables, pins or check detection. It tries
//! every move on a plain array of letters and throws away those that leave the
//! king attacked. It is slow and simple, and shares no code with the library.

use std::thread;

use calvin_core::{Position, Rng};

type Board = [[u8; 8]; 8];

const DIAGONAL: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const STRAIGHT: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const KNIGHT: [(i32, i32); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];

/// What [`at`] gives for a square that is not on the board.
const OUTSIDE: u8 = b' ';

/// The letter at a file and rank, or `.` if the square is empty.
fn at(board: &Board, file: i32, rank: i32) -> u8 {
    let square = || {
        let rank = board.get(usize::try_from(rank).ok()?)?;
        rank.get(usize::try_from(file).ok()?).copied()
    };
    square().unwrap_or(OUTSIDE)
}

fn set(board: &mut Board, (file, rank): (i32, i32), piece: u8) {
    for (row, squares) in (0..).zip(board) {
        for (column, square) in (0..).zip(squares) {
            if (column, row) == (file, rank) {
                *square = piece;
            }
        }
    }
}

fn is_white(piece: u8) -> bool {
    piece.is_ascii_uppercase()
}

/// Every square a piece could step to if pawns and castling did not exist.
fn reach(board: &Board, piece: u8, file: i32, rank: i32) -> Vec<(i32, i32)> {
    let all: Vec<_> = DIAGONAL.into_iter().chain(STRAIGHT).collect();
    let (steps, slides) = match piece.to_ascii_lowercase() {
        b'n' => (KNIGHT.to_vec(), false),
        b'b' => (DIAGONAL.to_vec(), true),
        b'r' => (STRAIGHT.to_vec(), true),
        b'q' => (all, true),
        b'k' => (all, false),
        _ => (Vec::new(), false),
    };
    let mut found = Vec::new();
    for (file_step, rank_step) in steps {
        let (mut to_file, mut to_rank) = (file + file_step, rank + rank_step);
        loop {
            let there = at(board, to_file, to_rank);
            if there == OUTSIDE {
                break;
            }
            found.push((to_file, to_rank));
            if there != b'.' || !slides {
                break;
            }
            to_file += file_step;
            to_rank += rank_step;
        }
    }
    found
}

fn attacked(board: &Board, target: (i32, i32), by_white: bool) -> bool {
    let forward = if by_white { 1 } else { -1 };
    (0..8).any(|rank| {
        (0..8).any(|file| {
            let piece = at(board, file, rank);
            if piece == b'.' || is_white(piece) != by_white {
                false
            } else if piece.eq_ignore_ascii_case(&b'p') {
                target.1 == rank + forward && (target.0 - file).abs() == 1
            } else {
                reach(board, piece, file, rank).contains(&target)
            }
        })
    })
}

fn name(from: (i32, i32), to: (i32, i32), promotion: &str) -> String {
    let square = |(file, rank): (i32, i32)| {
        let letters = (0..).zip("abcdefgh".chars());
        let letter: String = letters
            .filter_map(|(index, letter)| (index == file).then_some(letter))
            .collect();
        format!("{letter}{}", rank + 1)
    };
    format!("{}{}{promotion}", square(from), square(to))
}

/// Every legal move in a position given as text, in alphabetical order.
fn slow_moves(text: &str) -> Vec<String> {
    let fields: Vec<&str> = text.split(' ').collect();
    let mut board: Board = [[b'.'; 8]; 8];
    for (row, rank) in fields[0].split('/').zip((0..8).rev()) {
        let mut file = 0;
        for letter in row.bytes() {
            if letter.is_ascii_digit() {
                file += usize::from(letter - b'0');
            } else {
                board[rank][file] = letter;
                file += 1;
            }
        }
    }
    let white = fields[1] == "w";
    let forward = if white { 1 } else { -1 };
    let (home, last) = if white { (1, 7) } else { (6, 0) };
    let king = if white { b'K' } else { b'k' };

    let mut legal = Vec::new();
    let mut consider = |from: (i32, i32), to: (i32, i32), passed: Option<(i32, i32)>| {
        let piece = at(&board, from.0, from.1);
        let mut after = board;
        set(&mut after, from, b'.');
        set(&mut after, to, piece);
        if let Some(square) = passed {
            set(&mut after, square, b'.');
        }
        let king_attacked = (0..64)
            .map(|index| (index % 8, index / 8))
            .filter(|&(file, rank)| at(&after, file, rank) == king)
            .any(|square| attacked(&after, square, !white));
        if king_attacked {
            return;
        }
        if piece.eq_ignore_ascii_case(&b'p') && to.1 == last {
            for promotion in ["n", "b", "r", "q"] {
                legal.push(name(from, to, promotion));
            }
        } else {
            legal.push(name(from, to, ""));
        }
    };

    for rank in 0..8 {
        for file in 0..8 {
            let piece = at(&board, file, rank);
            if piece == b'.' || is_white(piece) != white {
                continue;
            }
            for to in reach(&board, piece, file, rank) {
                let there = at(&board, to.0, to.1);
                if there == b'.' || is_white(there) != white {
                    consider((file, rank), to, None);
                }
            }
            if !piece.eq_ignore_ascii_case(&b'p') {
                continue;
            }
            if at(&board, file, rank + forward) == b'.' {
                consider((file, rank), (file, rank + forward), None);
                if rank == home && at(&board, file, rank + 2 * forward) == b'.' {
                    consider((file, rank), (file, rank + 2 * forward), None);
                }
            }
            for side in [-1, 1] {
                let to = (file + side, rank + forward);
                let there = at(&board, to.0, to.1);
                if there == OUTSIDE {
                    continue;
                }
                if there != b'.' && is_white(there) != white {
                    consider((file, rank), to, None);
                } else if name(to, to, "")[..2] == *fields[3] {
                    consider((file, rank), to, Some((to.0, rank)));
                }
            }
        }
    }

    let king_rank = if white { 0 } else { 7 };
    for (right, empty, over, to) in [('k', vec![5, 6], 5, 6), ('q', vec![1, 2, 3], 3, 2)] {
        let right = if white {
            right.to_ascii_uppercase()
        } else {
            right
        };
        let allowed = fields[2].contains(right)
            && empty
                .iter()
                .all(|&file| at(&board, file, king_rank) == b'.')
            && [4, over, to]
                .iter()
                .all(|&file| !attacked(&board, (file, king_rank), !white));
        if allowed {
            legal.push(name((4, king_rank), (to, king_rank), ""));
        }
    }
    legal.sort();
    legal
}

fn fast_moves(position: &Position) -> Vec<String> {
    let moves = position.legal_moves();
    let mut names: Vec<String> = moves.iter().map(ToString::to_string).collect();
    names.sort();
    names
}

/// Plays random games from one position and compares the generators at every
/// step. Returns how many positions it saw, how many of them had an en passant
/// capture, and how many had a check.
fn compare(start: &str, seed: u64) -> [u32; 3] {
    let mut rng = Rng::new(seed);
    let mut counts = [0; 3];
    for _ in 0..30 {
        let Ok(mut position) = start.parse::<Position>() else {
            return counts;
        };
        for _ in 0..150 {
            let text = position.to_string();
            assert_eq!(fast_moves(&position), slow_moves(&text), "{text}");
            counts[0] += 1;
            counts[1] += u32::from(position.en_passant().is_some());
            counts[2] += u32::from(position.in_check());

            let moves = position.legal_moves();
            let Some(&mv) = rng.choose(&moves) else {
                break;
            };
            position.make(mv);
        }
    }
    counts
}

#[test]
fn both_generators_agree_in_random_games() {
    let starts = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "4k3/pppppppp/8/8/8/8/PPPPPPPP/4K3 w - - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
    ];
    let [positions, en_passant, checks] = thread::scope(|scope| {
        let threads: Vec<_> = (2026..)
            .zip(starts)
            .map(|(seed, start)| scope.spawn(move || compare(start, seed)))
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .fold([0; 3], |[a, b, c], [d, e, f]| [a + d, b + e, c + f])
    });
    // The games must reach the rare cases, or agreement means little.
    assert!(positions > 10_000, "{positions} positions");
    assert!(en_passant > 50, "{en_passant} with en passant");
    assert!(checks > 500, "{checks} with check");
}
