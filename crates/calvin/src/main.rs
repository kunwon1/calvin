// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Calvin chess engine, run by a chess program over UCI.

use std::io;

fn main() -> io::Result<()> {
    calvin::run(
        io::stdin().lock(),
        io::stdout().lock(),
        calvin::fresh_seed(),
    )
}
