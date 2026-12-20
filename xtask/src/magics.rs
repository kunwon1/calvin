// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The search for magic numbers.
//!
//! A magic number turns the occupied squares that matter to a slider into an
//! index, by one multiplication and one shift. There is no formula for a good
//! one: this tries random numbers until one works.

use std::fmt::Write;

use calvin_core::magic::Slider;
use calvin_core::{Bitboard, Rng, Square};

/// The source file that holds the numbers the search finds.
pub fn source_file() -> String {
    let mut text = String::from(
        "// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Magic numbers for the slider lookup tables.
//!
//! Written by `cargo xtask find-magics`. Do not edit by hand.
",
    );
    for (name, slider) in [
        ("BISHOP_MAGICS", Slider::Bishop),
        ("ROOK_MAGICS", Slider::Rook),
    ] {
        // Writing to a string cannot fail.
        let _ = write!(text, "\npub(crate) const {name}: [u64; 64] = [\n");
        for (seed, square) in (0..).zip(Square::ALL) {
            let magic = format!("{:016x}", find(slider, square, &mut Rng::new(seed)));
            let groups = [&magic[..4], &magic[4..8], &magic[8..12], &magic[12..]];
            let _ = writeln!(text, "    0x{},", groups.join("_"));
        }
        text.push_str("];\n");
    }
    text
}

/// Finds a number that gives every different set of attacks its own index.
fn find(slider: Slider, square: Square, rng: &mut Rng) -> u64 {
    let relevant = slider.relevant_squares(square);
    let cases = cases(slider, square);
    let shift = 64 - relevant.count();
    let mut table = vec![(0_u32, Bitboard::EMPTY); cases.len()];
    let mut attempt = 0;
    loop {
        attempt += 1;
        // Numbers with few set bits work far more often.
        let magic = rng.next_u64() & rng.next_u64() & rng.next_u64();
        let works = cases.iter().all(|&(occupied, attacks)| {
            let index = usize::try_from(occupied.bits().wrapping_mul(magic) >> shift);
            let Some(entry) = index.ok().and_then(|index| table.get_mut(index)) else {
                return false;
            };
            // An entry from an earlier attempt counts as empty.
            if entry.0 == attempt {
                entry.1 == attacks
            } else {
                *entry = (attempt, attacks);
                true
            }
        });
        if works {
            return magic;
        }
    }
}

/// Every arrangement of the squares that matter, with the attacks it allows.
fn cases(slider: Slider, square: Square) -> Vec<(Bitboard, Bitboard)> {
    let relevant = slider.relevant_squares(square).bits();
    let mut cases = Vec::new();
    let mut occupied = 0_u64;
    loop {
        let set = Bitboard::from_bits(occupied);
        cases.push((set, slider.attacks(square, set)));
        // Steps to the next subset of the relevant squares.
        occupied = occupied.wrapping_sub(relevant) & relevant;
        if occupied == 0 {
            return cases;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committed_numbers_are_what_the_search_finds() {
        let committed = include_str!("../../crates/calvin-core/src/magic_numbers.rs");
        assert_eq!(source_file(), committed);
    }
}
