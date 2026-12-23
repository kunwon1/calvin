// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads out of Kira what the pieces are worth.
//!
//! Every piece but the kings is taken off every saved position in turn. How
//! much worse Kira then thinks its owner stands is what the piece was worth
//! there, and the average over all positions is its value.
//!
//! The positions come from games of Calvin against itself and stay the same,
//! so that values change only when the network does. A test fails when the
//! values in the engine are not those of its network.

use std::fmt::Write;
use std::num::NonZero;
use std::ops::RangeInclusive;
use std::thread;

use calvin_core::{Colour, PieceKind};
use calvin_search::PIECE_VALUES;
use kira_datagen::{GameSettings, Record, generate, read_records, write_records};
use kira_net::{Network, Views};

use crate::{TaskError, TaskResult, say, shell};

/// The saved positions.
pub const POSITIONS: &str = "xtask/data/piece-positions.data";

/// The source file that holds the values.
pub const VALUES: &str = "crates/calvin-search/src/piece_values.rs";

/// How many games the positions come from.
pub const GAMES: u32 = 400;

/// One position in this many is kept. Neighbours in a game are much alike.
const STEP: usize = 8;

/// How many positions the search looks at for each move of the games.
pub const NODES: u64 = 5000;

/// The pieces that have a value, in the order of the values.
const KINDS: [PieceKind; 5] = [
    PieceKind::Pawn,
    PieceKind::Knight,
    PieceKind::Bishop,
    PieceKind::Rook,
    PieceKind::Queen,
];

type Values = [i32; KINDS.len()];

/// Plays games and saves positions from them in this file.
pub fn find_positions(file_name: &str, games: u32, nodes: u64) -> TaskResult {
    let found = positions(&calvin::built_in_network(), games, nodes)?;
    say(&format!("{} positions", found.len()));
    let mut file = Vec::new();
    write_records(&mut file, &found).map_err(|error| odd(&error))?;
    shell::write_bytes(file_name, &file)
}

/// Writes the values of the engine's network into this file, and shows them.
pub fn find_values(file_name: &str) -> TaskResult {
    let network = calvin::built_in_network();
    let positions = saved_positions()?;
    say(&table(&network, &positions)?);
    let values = values(&network, &positions, &(0..=32))?;
    shell::write(file_name, &file_with(&values)?)
}

fn positions(network: &Network, games: u32, nodes: u64) -> Result<Vec<Record>, TaskError> {
    let settings = GameSettings { nodes };
    // The number of threads does not change what is found.
    let threads = thread::available_parallelism().unwrap_or(NonZero::<usize>::MIN);
    let data = generate(network, settings, 1, games, threads);
    let records = data.map_err(|error| odd(&error))?.records;
    Ok(records.into_iter().step_by(STEP).collect())
}

fn saved_positions() -> Result<Vec<Record>, TaskError> {
    read_records(&shell::read_bytes(POSITIONS)?[..]).map_err(|error| odd(&error))
}

/// What each kind of piece is worth to its owner on average, in the network's
/// own unit, in positions with this many pieces.
fn values(
    network: &Network,
    positions: &[Record],
    pieces: &RangeInclusive<usize>,
) -> Result<Values, TaskError> {
    let mut sums = [(0_i64, 0_i64); KINDS.len()];
    for record in positions {
        if !pieces.contains(&record.pieces().count()) {
            continue;
        }
        let position = record.position().map_err(|error| odd(&error))?;
        let views = network.look(&position);
        let judge = |views: &Views, owner: Colour| {
            let score = network.judge(views, position.side_to_move());
            let sign = if owner == position.side_to_move() {
                1
            } else {
                -1
            };
            i64::from(score * sign)
        };
        for (piece, square) in record.pieces() {
            for (kind, (sum, count)) in KINDS.into_iter().zip(&mut sums) {
                if kind == piece.kind {
                    let without = network.without(&views, piece, square);
                    *sum += judge(&views, piece.colour) - judge(&without, piece.colour);
                    *count += 1;
                }
            }
        }
    }
    let mut values = [0; KINDS.len()];
    for (value, (sum, count)) in values.iter_mut().zip(sums) {
        let average = sum
            .checked_div(count)
            .ok_or_else(|| odd(&"a piece is missing"))?;
        *value = i32::try_from(average).map_err(|error| odd(&error))?;
    }
    Ok(values)
}

/// The values with a pawn as 1: now, as the search has them, and by how many
/// pieces are on the board.
fn table(network: &Network, positions: &[Record]) -> Result<String, TaskError> {
    let mut text = String::from("a pawn is 1        pawn  knight  bishop    rook   queen");
    let mut row = |name: &str, values: Values| {
        write!(text, "\n{name:<15}").map_err(|error| odd(&error))?;
        for value in values {
            let pawns = f64::from(value) / f64::from(values[0]);
            write!(text, "{pawns:>8.2}").map_err(|error| odd(&error))?;
        }
        write!(text, "   (pawn: {} units)", values[0]).map_err(|error| odd(&error))
    };
    row("before", PIECE_VALUES.map(i32::from))?;
    row("now", values(network, positions, &(0..=32))?)?;
    row("23-32 pieces", values(network, positions, &(23..=32))?)?;
    row("13-22 pieces", values(network, positions, &(13..=22))?)?;
    row("3-12 pieces", values(network, positions, &(3..=12))?)?;
    Ok(text)
}

fn file_with(values: &Values) -> Result<String, TaskError> {
    let mut text = String::from(
        "// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pieces are worth, as Kira learned it.
//!
//! Written by `cargo xtask find-piece-values`, from the network the engine
//! plays with. Do not edit by hand.

/// The values of a pawn, knight, bishop, rook and queen, in the unit of
/// [`Score::evaluation`](crate::Score::evaluation).
pub const PIECE_VALUES: [i16; 5] = [",
    );
    let numbers: Vec<String> = values.iter().map(ToString::to_string).collect();
    writeln!(text, "{}];", numbers.join(", ")).map_err(|error| odd(&error))?;
    Ok(text)
}

fn odd(error: &impl ToString) -> TaskError {
    TaskError::Usage(format!("finding piece values: {}", error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this fails after a new network was put in, that is as it should be:
    /// run `cargo xtask find-piece-values`.
    #[test]
    fn the_engine_has_the_values_of_its_network() {
        let network = calvin::built_in_network();
        let found = values(&network, &saved_positions().unwrap(), &(0..=32)).unwrap();
        assert_eq!(found, PIECE_VALUES.map(i32::from));
        let committed = shell::read(VALUES).unwrap().replace('\r', "");
        assert_eq!(file_with(&found).unwrap(), committed);
    }

    #[test]
    fn what_is_found_is_written_down() {
        let values = "target/piece-values-test.rs";
        find_values(values).unwrap();
        let committed = shell::read(VALUES).unwrap().replace('\r', "");
        assert_eq!(shell::read(values).unwrap(), committed);

        let positions = "target/piece-positions-test.data";
        find_positions(positions, 1, 50).unwrap();
        let bytes = shell::read_bytes(positions).unwrap();
        assert_ne!(read_records(&bytes[..]).unwrap().len(), 0);
    }

    #[test]
    fn both_halves_of_the_positions_agree() {
        let network = calvin::built_in_network();
        let saved = saved_positions().unwrap();
        let (one, other) = saved.split_at(saved.len() / 2);
        let one = values(&network, one, &(0..=32)).unwrap();
        let other = values(&network, other, &(0..=32)).unwrap();
        for (one, other) in one.into_iter().zip(other) {
            assert!((one - other).abs() * 10 < one, "{one} and {other}");
        }
    }

    #[test]
    fn a_table_shows_pawns_as_one() {
        let table = table(&calvin::built_in_network(), &saved_positions().unwrap()).unwrap();
        let rows: Vec<&str> = table.lines().skip(1).collect();
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|row| row[15..].starts_with("    1.00")));
    }

    #[test]
    fn takes_the_same_positions_every_time() {
        let network = Network::random(1);
        let found = positions(&network, 2, 50).unwrap();
        assert_ne!(found.len(), 0);
        assert_eq!(found, positions(&network, 2, 50).unwrap());
    }

    #[test]
    fn without_positions_there_are_no_values() {
        let error = values(&Network::random(1), &[], &(0..=32)).unwrap_err();
        assert!(error.to_string().contains("a piece is missing"));
    }
}
