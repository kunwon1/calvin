// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Calvin chess engine.
//!
//! Run by a chess program, it speaks UCI. Run as `calvin bench`, it measures
//! itself and exits.

use std::env;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    if env::args().nth(1).as_deref() == Some("bench") {
        writeln!(io::stdout(), "{}", calvin::bench())
    } else {
        calvin::run(io::stdin().lock(), io::stdout())
    }
}
