// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One position and what became of it, in 32 bytes.

use std::error::Error;
use std::fmt;

use calvin_core::{Bitboard, CastlingSide, Colour, File, Piece, PieceKind, Position, Square};

/// How a game ended for one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GameResult {
    /// The player lost.
    Loss,
    /// Nobody won.
    Draw,
    /// The player won.
    Win,
}

impl GameResult {
    /// The same result for the other player.
    #[must_use]
    pub const fn for_opponent(self) -> Self {
        match self {
            Self::Loss => Self::Win,
            Self::Draw => Self::Draw,
            Self::Win => Self::Loss,
        }
    }
}

/// A position from a game, what the search thought of it and how the game
/// ended, both for the player to move.
///
/// The 32 bytes are, in order:
///
/// | Bytes | Contents |
/// |---|---|
/// | 0-7 | The occupied squares, a1 in the lowest bit |
/// | 8-23 | The pieces on them in order, half a byte each |
/// | 24-25 | The score |
/// | 26 | The result, and 4 more if Black is to move |
/// | 27 | The castling rights, a bit each for K, Q, k and q |
/// | 28 | The file of the en passant square from 1, or 0 for none |
/// | 29 | The halfmove clock, at most 255 |
/// | 30-31 | How many moves by either side the game went on for |
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record([u8; 32]);

/// The bytes do not describe a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordError;

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a record does not describe a position")
    }
}

impl Error for RecordError {}

/// The rights in the order of their bits. Which rook a right needs is not
/// written down: training games start from the usual position.
const RIGHTS: [(Colour, CastlingSide, char); 4] = [
    (Colour::White, CastlingSide::King, 'K'),
    (Colour::White, CastlingSide::Queen, 'Q'),
    (Colour::Black, CastlingSide::King, 'k'),
    (Colour::Black, CastlingSide::Queen, 'q'),
];

impl Record {
    /// Writes down a position.
    #[must_use]
    pub fn new(position: &Position, score: i16, result: GameResult, plies_left: u16) -> Self {
        let squares = position.occupied().into_iter();
        let standing = squares.filter_map(|square| position.piece_on(square));
        let mut pieces = 0_u128;
        for (shift, piece) in (0_u32..128).step_by(4).zip(standing) {
            let code = piece.kind as u8 | (piece.colour as u8) << 3;
            pieces |= u128::from(code) << shift;
        }
        let rights = (0..)
            .zip(RIGHTS)
            .map(|(bit, (colour, side, _))| u8::from(position.castling().has(colour, side)) << bit);
        let en_passant = position.en_passant().map_or(0, |at| at.file() as u8 + 1);
        let clock = u8::try_from(position.halfmove_clock()).unwrap_or(u8::MAX);

        let mut bytes = [0; 32];
        let fields = position
            .occupied()
            .bits()
            .to_le_bytes()
            .into_iter()
            .chain(pieces.to_le_bytes())
            .chain(score.to_le_bytes())
            .chain([
                result as u8 | (position.side_to_move() as u8) << 2,
                rights.sum(),
                en_passant,
                clock,
            ])
            .chain(plies_left.to_le_bytes());
        for (byte, field) in bytes.iter_mut().zip(fields) {
            *byte = field;
        }
        Self(bytes)
    }

    /// Reads a record back.
    ///
    /// # Errors
    ///
    /// Fails if the bytes do not describe a position.
    pub fn from_bytes(bytes: [u8; 32]) -> Result<Self, RecordError> {
        let record = Self(bytes);
        let count = record.occupied().count();
        let in_order = record.pieces().count();
        let [.., outcome, rights, en_passant, _, _, _] = bytes;
        let fits = count <= 32
            && u32::try_from(in_order) == Ok(count)
            && outcome & 3 <= 2
            && outcome < 8
            && rights < 16
            && en_passant <= 8;
        if fits { Ok(record) } else { Err(RecordError) }
    }

    /// The record as bytes.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 32] {
        self.0
    }

    fn occupied(&self) -> Bitboard {
        let bits = self.0.first_chunk().copied().unwrap_or_default();
        Bitboard::from_bits(u64::from_le_bytes(bits))
    }

    /// The pieces and where they stand.
    pub fn pieces(&self) -> impl Iterator<Item = (Piece, Square)> {
        let halves = self.0.iter().skip(8).take(16);
        let halves = halves.flat_map(|byte| [byte & 0xF, byte >> 4]);
        let pieces = halves.map_while(|half| {
            let kind = PieceKind::ALL.get(usize::from(half & 7)).copied()?;
            let colour = Colour::ALL.get(usize::from(half >> 3)).copied()?;
            Some(Piece { colour, kind })
        });
        pieces.zip(self.occupied())
    }

    /// What the search thought of the position.
    #[must_use]
    pub const fn score(&self) -> i16 {
        i16::from_le_bytes([self.0[24], self.0[25]])
    }

    /// How the game ended for the player to move.
    #[must_use]
    pub const fn result(&self) -> GameResult {
        match self.0[26] & 3 {
            0 => GameResult::Loss,
            1 => GameResult::Draw,
            _ => GameResult::Win,
        }
    }

    /// How many moves by either side the game went on for after this.
    #[must_use]
    pub const fn plies_left(&self) -> u16 {
        u16::from_le_bytes([self.0[30], self.0[31]])
    }

    /// Whose turn it is.
    #[must_use]
    pub const fn side_to_move(&self) -> Colour {
        if self.0[26] & 4 == 0 {
            Colour::White
        } else {
            Colour::Black
        }
    }

    /// The position, with its moves counted from 1.
    ///
    /// # Errors
    ///
    /// Fails if no game could produce the position.
    pub fn position(&self) -> Result<Position, RecordError> {
        let mut board = [None; 64];
        for (piece, square) in self.pieces() {
            for (here, place) in board.iter_mut().zip(Square::ALL) {
                if place == square {
                    *here = Some(piece);
                }
            }
        }
        let rank = |pieces: &[Option<Piece>]| -> String {
            let letter = |piece: &Option<Piece>| piece.map_or("1".to_string(), |p| p.to_string());
            pieces.iter().map(letter).collect()
        };
        let ranks: Vec<String> = board.chunks(8).rev().map(rank).collect();
        let mut rights: String = (0..)
            .zip(RIGHTS)
            .filter(|(bit, _)| self.0[27] >> bit & 1 == 1)
            .map(|(_, (_, _, letter))| letter)
            .collect();
        if rights.is_empty() {
            rights.push('-');
        }
        let (side, en_passant_rank) = match self.side_to_move() {
            Colour::White => ('w', '6'),
            Colour::Black => ('b', '3'),
        };
        let file = usize::from(self.0[28]).checked_sub(1);
        let file = file.and_then(|file| File::ALL.get(file));
        let en_passant = file.map_or("-".to_string(), |file| {
            format!("{}{en_passant_rank}", file.to_char())
        });
        format!(
            "{} {side} {rights} {en_passant} {} 1",
            ranks.join("/"),
            self.0[29],
        )
        .parse()
        .map_err(|_| RecordError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::Rng;

    #[test]
    fn positions_round_trip() {
        let mut rng = Rng::new(21);
        let results = [GameResult::Loss, GameResult::Draw, GameResult::Win];
        for _ in 0..40 {
            let mut position = Position::start();
            for _ in 0..150 {
                let [low, high, ..] = rng.next_u64().to_le_bytes();
                let score = i16::from_le_bytes([low, high]);
                let result = *rng.choose(&results).unwrap();
                let record = Record::new(&position, score, result, 321);
                assert_eq!(Record::from_bytes(record.to_bytes()), Ok(record));
                let read = record.position().unwrap().to_string();
                let counted = format!(" {}", position.move_number());
                let written = position.to_string();
                assert_eq!(read.strip_suffix(" 1"), written.strip_suffix(&counted));
                assert_eq!(record.plies_left(), 321);
                assert_eq!(record.score(), score);
                assert_eq!(record.result(), result);
                assert_eq!(record.side_to_move(), position.side_to_move());
                let moves = position.legal_moves();
                let Some(&mv) = rng.choose(&moves) else {
                    break;
                };
                position.make(mv);
            }
        }
    }

    #[test]
    fn bytes_that_mean_nothing_are_refused() {
        let good = Record::new(&Position::start(), 0, GameResult::Draw, 9).to_bytes();
        let spoiled = |at: usize, byte: u8| {
            let mut bytes = good;
            bytes[at] = byte;
            Record::from_bytes(bytes)
        };
        for (at, byte) in [(3, 1), (8, 0x77), (26, 3), (26, 8), (27, 16), (28, 9)] {
            assert_eq!(spoiled(at, byte), Err(RecordError), "{at}");
        }
        // Fine as bytes, but White has no king.
        let no_king = spoiled(10, 0x34).unwrap();
        assert_eq!(no_king.position(), Err(RecordError));
        assert!(RecordError.to_string().contains("record"));
    }

    #[test]
    fn results_turn_around() {
        assert_eq!(GameResult::Win.for_opponent(), GameResult::Loss);
        assert_eq!(GameResult::Loss.for_opponent(), GameResult::Win);
        assert_eq!(GameResult::Draw.for_opponent(), GameResult::Draw);
    }
}
