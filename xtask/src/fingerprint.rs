// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine's fingerprint: how many positions `calvin bench` looks at.
//!
//! A commit that changes the number declares the new one on a `Bench:` line of
//! its message. The newest such line in the history must always be right.

use crate::{TaskError, TaskResult, problems, shell};

/// Checks the engine against the history.
pub fn check() -> TaskResult {
    let history = shell::output("git", &["log", "--format=%B"])?;
    problems(compare(declared(&history), measure()?))
}

/// Checks a commit about to be made, if it touches the engine.
pub fn check_commit(message: &str) -> TaskResult {
    let changed = shell::output("git", &["diff", "--cached", "--name-only"])?;
    if !changed.lines().any(can_change_engine) {
        return Ok(());
    }
    if let Some(count) = declared(message) {
        problems(compare(Some(count), measure()?))
    } else {
        check()
    }
}

fn compare(declared: Option<u64>, measured: u64) -> Vec<String> {
    if declared == Some(measured) {
        return Vec::new();
    }
    let before = declared.map_or("none".to_string(), |count| count.to_string());
    vec![format!(
        "the engine's fingerprint is {measured}, the declared one {before}\n\
         If the change is meant, put this line in the commit message:\n\
         Bench: {measured}"
    )]
}

/// The first `Bench:` line in some text. A history starts with the newest.
fn declared(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix("Bench:")?.trim().parse().ok())
}

/// Whether a file is one the engine is built from.
fn can_change_engine(file: &str) -> bool {
    file.starts_with("crates/") || file.starts_with("Cargo.") || file == "rust-toolchain.toml"
}

/// Runs the engine's own benchmark.
fn measure() -> Result<u64, TaskError> {
    let arguments = [
        "run",
        "--quiet",
        "--release",
        "--locked",
        "--package",
        "calvin",
        "--",
        "bench",
    ];
    nodes(&shell::output("cargo", &arguments)?)
}

fn nodes(output: &str) -> Result<u64, TaskError> {
    let count = output.strip_suffix("nps\n").unwrap_or(output);
    let count = count.split(" nodes ").next().and_then(|n| n.parse().ok());
    count.ok_or_else(|| TaskError::Usage(format!("bench said something odd: {output}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_declaration_counts() {
        let history = "Fix a typo\n\nChange the search\n\nBench: 20\n\nAdd search\n\nBench: 10\n";
        assert_eq!(declared(history), Some(20));
        assert_eq!(declared("No numbers here"), None);
    }

    #[test]
    fn differences_are_explained() {
        assert_eq!(compare(Some(5), 5).len(), 0);
        assert!(compare(Some(5), 6)[0].contains("Bench: 6"));
        assert!(compare(None, 6)[0].contains("declared one none"));
    }

    #[test]
    fn reads_what_bench_prints() {
        assert_eq!(nodes("123 nodes 456 nps\n").unwrap(), 123);
        assert!(nodes("panic!").is_err());
    }

    #[test]
    fn engine_files() {
        assert!(can_change_engine("crates/calvin-search/src/search.rs"));
        assert!(can_change_engine("Cargo.lock"));
        assert!(!can_change_engine("xtask/src/main.rs"));
        assert!(!can_change_engine("README.md"));
    }
}
