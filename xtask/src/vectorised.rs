// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks that Kira's busiest loops use the processor's vector instructions.
//!
//! The loops are plain Rust, and it is up to the compiler to turn them into
//! instructions that work on many numbers at once. A small change, or a new
//! compiler, can undo that without any test failing. So this compiles Kira to
//! assembly and looks.

use std::env::consts::ARCH;

use crate::{TaskResult, problems, say, shell};

const LISTING: &str = "target/kira-net.s";

/// What must appear where: a function of `Network`, an instruction, and a part
/// of its operands. `ymm` names the registers that hold sixteen numbers.
const EXPECTED: [(&str, &str, &str); 4] = [
    ("look", "vpaddw", "ymm"),
    ("follow", "vpaddw", "ymm"),
    ("follow", "vpsubw", "ymm"),
    ("judge", "vpmaddwd", "mm"),
];

/// Compiles for processors with AVX2 and checks the result.
pub fn check() -> TaskResult {
    if ARCH != "x86_64" {
        say("only checked on x86-64 machines");
        return Ok(());
    }
    shell::cargo(&[
        "rustc",
        "--package",
        "kira-net",
        "--lib",
        "--release",
        "--locked",
        // With it, the machine code is only made when linking the program.
        "--config",
        "profile.release.lto=false",
        "--target-dir",
        "target/assembly",
        "--",
        "-Ctarget-cpu=x86-64-v3",
        &format!("--emit=asm={LISTING}"),
    ])?;
    problems(find_problems(&shell::read(LISTING)?))
}

fn find_problems(listing: &str) -> Vec<String> {
    EXPECTED
        .iter()
        .filter(|(function, instruction, operand)| {
            !body(listing, function).any(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some(instruction) && words.any(|word| word.contains(operand))
            })
        })
        .map(|(function, instruction, _)| {
            format!("Network::{function} does not use {instruction}: it is no longer vectorised")
        })
        .collect()
}

/// The lines of one function: from its label to the next function's.
fn body<'a>(listing: &'a str, function: &str) -> impl Iterator<Item = &'a str> {
    // In the compiler's names, each part has its length in front.
    let name = format!("Network{}{function}:", function.len());
    let is_label = |line: &str| line.starts_with('_') && line.trim_end().ends_with(':');
    listing
        .lines()
        .skip_while(move |line| !(is_label(line) && line.trim_end().ends_with(&name)))
        .enumerate()
        .take_while(move |(number, line)| *number == 0 || !is_label(line))
        .map(|(_, line)| line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "\
_RNv7Network4look:
\tvpaddw\t(%rax), %ymm0, %ymm0
_RNv7Network6follow:
.LBB0_1:
\tvpaddw\t(%rax), %ymm0, %ymm0
\tvpsubw\t(%rax), %ymm0, %ymm0
_RNv7Network5judge:
\tvpmaddwd\t%xmm1, %xmm0, %xmm0
";

    #[test]
    fn vectorised_code_passes() {
        assert_eq!(find_problems(GOOD).len(), 0);
    }

    #[test]
    fn lost_instructions_are_noticed() {
        let found = find_problems(&GOOD.replace("vpsubw", "subw"));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("follow"));
        // Half-width registers are not enough for the updates.
        assert_eq!(find_problems(&GOOD.replace("ymm", "xmm")).len(), 3);
        assert_eq!(find_problems("").len(), 4);
    }
}
