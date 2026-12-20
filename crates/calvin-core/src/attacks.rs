// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which squares each piece attacks.
//!
//! Every table here is computed at compile time.

use crate::bitboard::Bitboard;
use crate::magic::{STEPS, Slider, Step};
use crate::magic_numbers::{BISHOP_MAGICS, ROOK_MAGICS};
use crate::piece::Colour;
use crate::square::Square;

/// The squares a pawn of `colour` on `square` attacks.
#[must_use]
pub fn pawn(colour: Colour, square: Square) -> Bitboard {
    PAWN[colour as usize][square as usize]
}

/// The squares a knight on `square` attacks.
#[must_use]
pub fn knight(square: Square) -> Bitboard {
    KNIGHT[square as usize]
}

/// The squares a king on `square` attacks.
#[must_use]
pub fn king(square: Square) -> Bitboard {
    KING[square as usize]
}

/// The squares a bishop on `square` attacks when `occupied` squares block.
#[must_use]
pub fn bishop(square: Square, occupied: Bitboard) -> Bitboard {
    BISHOP_ATTACKS[BISHOP_LOOKUPS[square as usize].index(occupied)]
}

/// The squares a rook on `square` attacks when `occupied` squares block.
#[must_use]
pub fn rook(square: Square, occupied: Bitboard) -> Bitboard {
    ROOK_ATTACKS[ROOK_LOOKUPS[square as usize].index(occupied)]
}

/// The squares a queen on `square` attacks when `occupied` squares block.
#[must_use]
pub fn queen(square: Square, occupied: Bitboard) -> Bitboard {
    bishop(square, occupied) | rook(square, occupied)
}

/// The whole rank, file or diagonal that runs through two different squares,
/// from edge to edge. Empty if they share none.
#[must_use]
pub fn line(first: Square, second: Square) -> Bitboard {
    if first == second {
        return Bitboard::EMPTY;
    }
    LINES[first as usize]
        .into_iter()
        .find(|line| line.contains(second))
        .unwrap_or(Bitboard::EMPTY)
}

/// The squares strictly between two squares on a common rank, file or
/// diagonal. Empty if they share none.
#[must_use]
pub fn between(first: Square, second: Square) -> Bitboard {
    // Each end sees along the line until the other end blocks it, so both see
    // only the squares between them.
    line(first, second) & queen(first, second.into()) & queen(second, first.into())
}

static PAWN: [[Bitboard; 64]; 2] = [
    single_steps(&[(-1, 1), (1, 1)]),
    single_steps(&[(-1, -1), (1, -1)]),
];

static KNIGHT: [Bitboard; 64] = single_steps(&[
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
]);

static KING: [Bitboard; 64] = single_steps(&STEPS);

/// For each square, the squares one step away.
const fn single_steps(steps: &[Step]) -> [Bitboard; 64] {
    let mut table = [Bitboard::EMPTY; 64];
    let mut from = 0;
    while from < 64 {
        let square = Square::ALL[from];
        let mut attacked = 0;
        let mut index = 0;
        while index < steps.len() {
            let file = square.file() as i8 + steps[index].0;
            let rank = square.rank() as i8 + steps[index].1;
            if (file | rank) & !7 == 0 {
                attacked |= 1 << (rank * 8 + file);
            }
            index += 1;
        }
        table[from] = Bitboard::from_bits(attacked);
        from += 1;
    }
    table
}

/// For each square, the four lines through it, each including the square.
static LINES: [[Bitboard; 4]; 64] = lines();

const fn lines() -> [[Bitboard; 4]; 64] {
    let mut table = [[Bitboard::EMPTY; 4]; 64];
    let mut index = 0;
    while index < 64 {
        let square = Square::ALL[index];
        let mut line = 0;
        while line < 4 {
            let mut squares = 0;
            let (file_step, rank_step) = [(1, 1), (1, -1), (1, 0), (0, 1)][line];
            let mut distance = -7;
            while distance < 8 {
                let file = square.file() as i8 + file_step * distance;
                let rank = square.rank() as i8 + rank_step * distance;
                if (file | rank) & !7 == 0 {
                    squares |= 1 << (rank * 8 + file);
                }
                distance += 1;
            }
            table[index][line] = Bitboard::from_bits(squares);
            line += 1;
        }
        index += 1;
    }
    table
}

/// How to find one square's part of a slider attack table.
///
/// The occupied squares that matter are multiplied by a "magic" number chosen
/// so that the top bits of the product differ whenever the attacks differ.
#[derive(Clone, Copy)]
struct Lookup {
    relevant: Bitboard,
    magic: u64,
    shift: u32,
    offset: usize,
}

impl Lookup {
    const fn index(self, occupied: Bitboard) -> usize {
        let product = (occupied.bits() & self.relevant.bits()).wrapping_mul(self.magic);
        // No square has more than 12 relevant squares, so 12 bits are enough.
        self.offset + ((product >> self.shift) & 0xFFF) as usize
    }
}

const fn lookups(slider: Slider, magics: &[u64; 64]) -> [Lookup; 64] {
    let mut table = [Lookup {
        relevant: Bitboard::EMPTY,
        magic: 0,
        shift: 0,
        offset: 0,
    }; 64];
    let mut offset = 0;
    let mut index = 0;
    while index < 64 {
        let relevant = slider.relevant_squares(Square::ALL[index]);
        table[index] = Lookup {
            relevant,
            magic: magics[index],
            shift: 64 - relevant.count(),
            offset,
        };
        offset += 1 << relevant.count();
        index += 1;
    }
    table
}

static BISHOP_LOOKUPS: [Lookup; 64] = lookups(Slider::Bishop, &BISHOP_MAGICS);
static ROOK_LOOKUPS: [Lookup; 64] = lookups(Slider::Rook, &ROOK_MAGICS);

// The sizes are the sums over the squares of 2 to the power of the number of
// relevant squares. Too small a size fails to compile.
static BISHOP_ATTACKS: [Bitboard; 5248] = slider_attacks(Slider::Bishop, &BISHOP_MAGICS, 0, 64);

// The compiler limits the work in any one constant, and the rook's table needs
// more than that. Its two halves are separate tables, each within the limit.
static ROOK_ATTACKS: [Bitboard; 102_400] = join(&ROOK_ATTACKS_LOW, &ROOK_ATTACKS_HIGH);
static ROOK_ATTACKS_LOW: [Bitboard; 51_200] = slider_attacks(Slider::Rook, &ROOK_MAGICS, 0, 32);
static ROOK_ATTACKS_HIGH: [Bitboard; 51_200] = slider_attacks(Slider::Rook, &ROOK_MAGICS, 32, 64);

/// Fills the part of a slider's attack table for squares `first` up to `end`.
///
/// Fails to compile if a magic number is bad.
const fn slider_attacks<const SIZE: usize>(
    slider: Slider,
    magics: &[u64; 64],
    first: usize,
    end: usize,
) -> [Bitboard; SIZE] {
    let lookups = lookups(slider, magics);
    let mut table = [Bitboard::EMPTY; SIZE];
    let mut index = first;
    while index < end {
        let (square, lookup) = (Square::ALL[index], lookups[index]);
        let relevant = lookup.relevant.bits();
        let mut occupied = 0_u64;
        // Visits every subset of the relevant squares.
        loop {
            let set = Bitboard::from_bits(occupied);
            let attacked = slider.attacks(square, set);
            let place = lookup.index(set) - lookups[first].offset;
            assert!(
                table[place].is_empty() || table[place].bits() == attacked.bits(),
                "a magic number maps different attacks to one place"
            );
            table[place] = attacked;
            occupied = occupied.wrapping_sub(relevant) & relevant;
            if occupied == 0 {
                break;
            }
        }
        index += 1;
    }
    table
}

const fn join<const HALF: usize, const WHOLE: usize>(
    low: &[Bitboard; HALF],
    high: &[Bitboard; HALF],
) -> [Bitboard; WHOLE] {
    let mut table = [Bitboard::EMPTY; WHOLE];
    let mut index = 0;
    while index < HALF {
        table[index] = low[index];
        table[HALF + index] = high[index];
        index += 1;
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn lookups_match_the_walk() {
        let mut rng = Rng::new(3);
        for square in Square::ALL {
            for _ in 0..200 {
                let occupied = Bitboard::from_bits(rng.next_u64() & rng.next_u64());
                let by_bishop = Slider::Bishop.attacks(square, occupied);
                let by_rook = Slider::Rook.attacks(square, occupied);
                assert_eq!(bishop(square, occupied), by_bishop);
                assert_eq!(rook(square, occupied), by_rook);
                assert_eq!(queen(square, occupied), by_bishop | by_rook);
            }
        }
    }

    /// The compiler computed these tables; the same code must give the same
    /// answers when it runs in a program.
    #[test]
    fn tables_are_the_same_when_computed_now() {
        assert_eq!(single_steps(&STEPS), KING);
        assert_eq!(lines(), LINES);
        let bishop = slider_attacks::<5248>(Slider::Bishop, &BISHOP_MAGICS, 0, 64);
        assert_eq!(bishop, BISHOP_ATTACKS);
        // The last four squares of the rook's table, from e8 to h8.
        let first = ROOK_LOOKUPS[60].offset;
        let rook = slider_attacks::<10_240>(Slider::Rook, &ROOK_MAGICS, 60, 64);
        assert_eq!(rook, ROOK_ATTACKS[first..]);
    }

    #[test]
    fn joining_keeps_the_order() {
        let [a, b, c, d] = [1, 2, 3, 4].map(Bitboard::from_bits);
        assert_eq!(join::<2, 4>(&[a, b], &[c, d]), [a, b, c, d]);
    }

    #[test]
    fn step_attacks() {
        assert_eq!(
            knight(Square::A1),
            [Square::B3, Square::C2].into_iter().collect()
        );
        assert_eq!(knight(Square::E4).count(), 8);
        assert_eq!(king(Square::H1).count(), 3);
        assert_eq!(king(Square::E4).count(), 8);
        assert_eq!(pawn(Colour::White, Square::A2), Square::B3.into());
        assert_eq!(
            pawn(Colour::Black, Square::E5),
            [Square::D4, Square::F4].into_iter().collect()
        );
        assert!(pawn(Colour::White, Square::E8).is_empty());
    }

    #[test]
    fn lines_between_squares() {
        assert_eq!(
            between(Square::A1, Square::D4),
            [Square::B2, Square::C3].into_iter().collect()
        );
        assert_eq!(line(Square::B2, Square::D4).count(), 8);
        assert_eq!(between(Square::E1, Square::E8).count(), 6);
        assert_eq!(line(Square::E3, Square::E5).count(), 8);
        assert!(between(Square::E4, Square::E5).is_empty());
        assert!(line(Square::A1, Square::B3).is_empty());
        assert!(line(Square::A1, Square::A1).is_empty());
        for a in Square::ALL {
            for b in Square::ALL {
                assert_eq!(between(a, b), between(b, a));
                assert_eq!(line(a, b), line(b, a));
                assert!(!between(a, b).contains(a) && !between(a, b).contains(b));
            }
        }
    }
}
