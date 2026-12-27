// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Calvin as a web page runs it: one request in, one answer out.

use std::io;

fn main() -> io::Result<()> {
    calvin_web::answer(io::stdin().lock(), io::stdout())
}
