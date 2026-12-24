// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks move counts against published ones.
//!
//! These depths take a moment. `cargo xtask perft` checks all of them.

use calvin_core::{Position, perft};

const SUITE: &str = include_str!("data/perft.txt");

#[test]
fn counts_match_up_to_a_hundred_thousand() {
    let mut checked = 0;
    for line in SUITE.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        let [name, text, counts] = fields[..] else {
            panic!("malformed line: {line}");
        };
        let mut position: Position = text.parse().unwrap();
        let before = position.clone();
        for (depth, count) in (1..).zip(counts.split(' ')) {
            let expected: u64 = count.parse().unwrap();
            if expected <= 100_000 {
                assert_eq!(perft(&mut position, depth), expected, "{name} at {depth}");
                checked += 1;
            }
        }
        assert_eq!(position, before);
    }
    assert_eq!(checked, 31);
}
