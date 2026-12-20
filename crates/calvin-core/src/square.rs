// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Squares, files and ranks.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// A column of the board, from White's left to White's right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum File {
    /// The a-file.
    A,
    /// The b-file.
    B,
    /// The c-file.
    C,
    /// The d-file.
    D,
    /// The e-file.
    E,
    /// The f-file.
    F,
    /// The g-file.
    G,
    /// The h-file.
    H,
}

impl File {
    /// Every file, from a to h.
    pub const ALL: [Self; 8] = [
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::H,
    ];

    /// The file named by a letter from `a` to `h`.
    #[must_use]
    pub fn from_char(letter: char) -> Option<Self> {
        Self::ALL.into_iter().find(|file| file.to_char() == letter)
    }

    /// The letter that names this file, in lower case.
    #[must_use]
    pub const fn to_char(self) -> char {
        (b'a' + self as u8) as char
    }
}

/// A row of the board, counted from White's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Rank {
    /// Rank 1.
    One,
    /// Rank 2.
    Two,
    /// Rank 3.
    Three,
    /// Rank 4.
    Four,
    /// Rank 5.
    Five,
    /// Rank 6.
    Six,
    /// Rank 7.
    Seven,
    /// Rank 8.
    Eight,
}

impl Rank {
    /// Every rank, from 1 to 8.
    pub const ALL: [Self; 8] = [
        Self::One,
        Self::Two,
        Self::Three,
        Self::Four,
        Self::Five,
        Self::Six,
        Self::Seven,
        Self::Eight,
    ];

    /// The rank named by a digit from `1` to `8`.
    #[must_use]
    pub fn from_char(digit: char) -> Option<Self> {
        Self::ALL.into_iter().find(|rank| rank.to_char() == digit)
    }

    /// The digit that names this rank.
    #[must_use]
    pub const fn to_char(self) -> char {
        (b'1' + self as u8) as char
    }
}

/// One of the 64 squares, ordered a1, b1, up to h8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Square {
    /// The square a1.
    A1,
    /// The square b1.
    B1,
    /// The square c1.
    C1,
    /// The square d1.
    D1,
    /// The square e1.
    E1,
    /// The square f1.
    F1,
    /// The square g1.
    G1,
    /// The square h1.
    H1,
    /// The square a2.
    A2,
    /// The square b2.
    B2,
    /// The square c2.
    C2,
    /// The square d2.
    D2,
    /// The square e2.
    E2,
    /// The square f2.
    F2,
    /// The square g2.
    G2,
    /// The square h2.
    H2,
    /// The square a3.
    A3,
    /// The square b3.
    B3,
    /// The square c3.
    C3,
    /// The square d3.
    D3,
    /// The square e3.
    E3,
    /// The square f3.
    F3,
    /// The square g3.
    G3,
    /// The square h3.
    H3,
    /// The square a4.
    A4,
    /// The square b4.
    B4,
    /// The square c4.
    C4,
    /// The square d4.
    D4,
    /// The square e4.
    E4,
    /// The square f4.
    F4,
    /// The square g4.
    G4,
    /// The square h4.
    H4,
    /// The square a5.
    A5,
    /// The square b5.
    B5,
    /// The square c5.
    C5,
    /// The square d5.
    D5,
    /// The square e5.
    E5,
    /// The square f5.
    F5,
    /// The square g5.
    G5,
    /// The square h5.
    H5,
    /// The square a6.
    A6,
    /// The square b6.
    B6,
    /// The square c6.
    C6,
    /// The square d6.
    D6,
    /// The square e6.
    E6,
    /// The square f6.
    F6,
    /// The square g6.
    G6,
    /// The square h6.
    H6,
    /// The square a7.
    A7,
    /// The square b7.
    B7,
    /// The square c7.
    C7,
    /// The square d7.
    D7,
    /// The square e7.
    E7,
    /// The square f7.
    F7,
    /// The square g7.
    G7,
    /// The square h7.
    H7,
    /// The square a8.
    A8,
    /// The square b8.
    B8,
    /// The square c8.
    C8,
    /// The square d8.
    D8,
    /// The square e8.
    E8,
    /// The square f8.
    F8,
    /// The square g8.
    G8,
    /// The square h8.
    H8,
}

impl Square {
    /// Every square, from a1 to h8.
    pub const ALL: [Self; 64] = [
        Self::A1,
        Self::B1,
        Self::C1,
        Self::D1,
        Self::E1,
        Self::F1,
        Self::G1,
        Self::H1,
        Self::A2,
        Self::B2,
        Self::C2,
        Self::D2,
        Self::E2,
        Self::F2,
        Self::G2,
        Self::H2,
        Self::A3,
        Self::B3,
        Self::C3,
        Self::D3,
        Self::E3,
        Self::F3,
        Self::G3,
        Self::H3,
        Self::A4,
        Self::B4,
        Self::C4,
        Self::D4,
        Self::E4,
        Self::F4,
        Self::G4,
        Self::H4,
        Self::A5,
        Self::B5,
        Self::C5,
        Self::D5,
        Self::E5,
        Self::F5,
        Self::G5,
        Self::H5,
        Self::A6,
        Self::B6,
        Self::C6,
        Self::D6,
        Self::E6,
        Self::F6,
        Self::G6,
        Self::H6,
        Self::A7,
        Self::B7,
        Self::C7,
        Self::D7,
        Self::E7,
        Self::F7,
        Self::G7,
        Self::H7,
        Self::A8,
        Self::B8,
        Self::C8,
        Self::D8,
        Self::E8,
        Self::F8,
        Self::G8,
        Self::H8,
    ];

    /// The square where a file and a rank meet.
    #[must_use]
    pub const fn new(file: File, rank: Rank) -> Self {
        Self::ALL[rank as usize * 8 + file as usize]
    }

    /// The file this square is on.
    #[must_use]
    pub const fn file(self) -> File {
        File::ALL[self as usize % 8]
    }

    /// The rank this square is on.
    #[must_use]
    pub const fn rank(self) -> Rank {
        Rank::ALL[self as usize / 8]
    }

    /// The square on the same rank as `self` and the same file as `other`.
    ///
    /// For an en passant capture this is where the captured pawn stands, with
    /// `self` the capturing pawn's origin and `other` its destination.
    #[must_use]
    pub const fn with_file_of(self, other: Self) -> Self {
        Self::new(other.file(), self.rank())
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.file().to_char(), self.rank().to_char())
    }
}

/// The text was not the name of a square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseSquareError;

impl fmt::Display for ParseSquareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected a square from a1 to h8")
    }
}

impl Error for ParseSquareError {}

impl FromStr for Square {
    type Err = ParseSquareError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut characters = text.chars();
        let file = characters.next().and_then(File::from_char);
        let rank = characters.next().and_then(Rank::from_char);
        match (file, rank, characters.next()) {
            (Some(file), Some(rank), None) => Ok(Self::new(file, rank)),
            _ => Err(ParseSquareError),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_are_numbered_in_order() {
        for (index, square) in Square::ALL.into_iter().enumerate() {
            assert_eq!(square as usize, index);
            assert_eq!(Square::new(square.file(), square.rank()), square);
        }
    }

    #[test]
    fn text_round_trips() {
        for square in Square::ALL {
            assert_eq!(square.to_string().parse(), Ok(square));
        }
        assert_eq!(Square::E4.to_string(), "e4");
    }

    #[test]
    fn bad_text_is_rejected() {
        for text in ["", "e", "e9", "i1", "E4", "e44", "4e", "\u{e9}4"] {
            assert_eq!(text.parse::<Square>(), Err(ParseSquareError), "{text}");
        }
        assert!(ParseSquareError.to_string().contains("a1"));
    }

    #[test]
    fn en_passant_victim_square() {
        assert_eq!(Square::E5.with_file_of(Square::D6), Square::D5);
    }
}
