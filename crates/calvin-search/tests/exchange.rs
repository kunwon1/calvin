// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The exchange evaluation against exchanges really played out, on positions
//! from Calvin's own games.

use calvin_core::{Move, MoveKind, PieceKind, Position, Square};
use calvin_search::{PIECE_VALUES, exchange};
use kira_datagen::read_records;

const POSITIONS: &[u8] = include_bytes!("../../../xtask/data/piece-positions.data");

fn value(kind: PieceKind) -> i32 {
    PIECE_VALUES.get(kind as usize).map_or(0, |&v| i32::from(v))
}

/// What a legal move takes, and what a promotion adds.
fn gain(position: &Position, mv: Move) -> i32 {
    let taken = position
        .piece_on(mv.to())
        .map_or(0, |piece| value(piece.kind));
    match mv.kind() {
        MoveKind::EnPassant => value(PieceKind::Pawn),
        MoveKind::Promotion(to) => taken + value(to.kind()) - value(PieceKind::Pawn),
        _ => taken,
    }
}

/// The move's worth with every legal way to go on capturing on its square.
fn played_out(position: &Position, mv: Move) -> i32 {
    let mut after = position.clone();
    after.make(mv);
    gain(position, mv) - best_capture(&after, mv.to()).max(0)
}

fn best_capture(position: &Position, square: Square) -> i32 {
    let moves = position.legal_moves();
    let captures = moves.iter().filter(|mv| mv.to() == square);
    captures
        .map(|&mv| played_out(position, mv))
        .max()
        .unwrap_or(0)
}

/// Captures compared, those valued the same, and those with the same answer to
/// whether they lose material.
#[derive(Default)]
struct Agreement {
    captures: u32,
    same: u32,
    same_verdict: u32,
}

impl Agreement {
    fn compare(&mut self, position: &Position) {
        for &mv in position.legal_moves().iter() {
            if gain(position, mv) != 0 {
                let (quick, exact) = (exchange(position, mv), played_out(position, mv));
                self.captures += 1;
                self.same += u32::from(quick == exact);
                self.same_verdict += u32::from((quick < 0) == (exact < 0));
            }
        }
    }
}

/// Pins and checks are what it does not see, so it cannot always agree.
#[test]
fn agrees_with_exchanges_played_out() {
    let (mut quiet, mut next) = (Agreement::default(), Agreement::default());
    for record in read_records(POSITIONS).unwrap() {
        let position = record.position().unwrap();
        quiet.compare(&position);
        // The saved positions are quiet ones. A search also meets what comes
        // after any move, however bad.
        for &mv in position.legal_moves().iter() {
            let mut after = position.clone();
            after.make(mv);
            next.compare(&after);
        }
    }
    for (found, least) in [(quiet, 99), (next, 97)] {
        let Agreement {
            captures,
            same,
            same_verdict,
        } = found;
        assert!(captures > 1000);
        assert!(same * 100 >= captures * least, "{same} of {captures}");
        assert!(same_verdict >= same);
    }
}
