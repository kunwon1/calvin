// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moves as people write them, such as `Nf3` and `exd8=Q#`.

use calvin_core::{CastlingSide, Move, MoveKind, PieceKind, Position};

/// A legal move in standard algebraic notation.
pub(crate) fn written(position: &Position, mv: Move) -> String {
    let mut text = match mv.kind() {
        MoveKind::Castle(CastlingSide::King) => "O-O".to_owned(),
        MoveKind::Castle(CastlingSide::Queen) => "O-O-O".to_owned(),
        _ => without_check(position, mv),
    };
    let mut after = position.clone();
    after.make(mv);
    if after.in_check() {
        let mate = after.legal_moves().is_empty();
        text.push(if mate { '#' } else { '+' });
    }
    text
}

fn without_check(position: &Position, mv: Move) -> String {
    let (from, to) = (mv.from(), mv.to());
    let kind_on = |square| position.piece_on(square).map(|piece| piece.kind);
    let kind = kind_on(from).unwrap_or(PieceKind::Pawn);
    let captures = mv.kind() == MoveKind::EnPassant || position.piece_on(to).is_some();
    let mut text = String::new();
    if kind == PieceKind::Pawn {
        if captures {
            text.push(from.file().to_char());
        }
    } else {
        text.push(kind.to_char().to_ascii_uppercase());
        // Others of its kind that could go there too have to be told apart:
        // by file if that is enough, otherwise by rank, otherwise by both.
        let legal = position.legal_moves();
        let rivals: Vec<_> = legal
            .iter()
            .map(|other| (other.from(), other.to()))
            .filter(|&(start, end)| end == to && start != from && kind_on(start) == Some(kind))
            .map(|(start, _)| start)
            .collect();
        let shares_file = rivals.iter().any(|rival| rival.file() == from.file());
        let shares_rank = rivals.iter().any(|rival| rival.rank() == from.rank());
        if !rivals.is_empty() && (!shares_file || shares_rank) {
            text.push(from.file().to_char());
        }
        if shares_file {
            text.push(from.rank().to_char());
        }
    }
    if captures {
        text.push('x');
    }
    text.push_str(&to.to_string());
    if let MoveKind::Promotion(piece) = mv.kind() {
        text.push('=');
        text.push(piece.kind().to_char().to_ascii_uppercase());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_are_written_the_usual_way() {
        for (position, mv, expected) in [
            ("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", "e2e4", "e4"),
            ("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1", "e4d5", "exd5"),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6", "exd6"),
            ("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1g1", "O-O"),
            ("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1c1", "O-O-O"),
            ("3r3k/4P3/8/8/8/8/8/4K3 w - - 0 1", "e7d8q", "exd8=Q+"),
            ("8/k3P3/8/8/8/8/8/4K3 w - - 0 1", "e7e8n", "e8=N"),
            ("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1", "a1a8", "Ra8#"),
            // Told apart by file, by rank, and by both.
            ("4k3/8/8/8/8/8/K7/R6R w - - 0 1", "a1d1", "Rad1"),
            ("4k3/8/8/R7/8/8/K7/7R w - - 0 1", "h1h5", "Rhh5"),
            ("7k/8/8/R7/8/8/1K6/R7 w - - 0 1", "a1a3", "R1a3"),
            ("1k6/8/8/8/Q6Q/8/8/Q6K w - - 0 1", "a4d4", "Qa4d4"),
            // The other knight is pinned, so there is no doubt.
            ("4r2k/8/8/8/8/N3N3/8/4K3 w - - 0 1", "a3c4", "Nc4"),
        ] {
            let position: Position = position.parse().unwrap();
            let mv = position.find_move(mv.parse().unwrap()).unwrap();
            assert_eq!(written(&position, mv), expected, "{position}");
        }
    }
}
