// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the real program.

use std::process::{Command, Output};
use std::{env, fs, io, process};

fn run(folder: &str, arguments: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_levy"))
        .args(arguments)
        .current_dir(folder)
        // Git answers when asked for its version, but cannot run a match.
        .env("FASTCHESS", "git")
        .output()
}

/// Without a match runner, a round gets as far as the match and then stops
/// with nothing decided.
#[test]
fn a_round_without_a_match_decides_nothing() {
    let folder = env::temp_dir().join(format!("levy-program-{}", process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("book.pgn"), "").unwrap();
    let small = [
        "games=2",
        "nodes=30",
        "epochs=1",
        "window=1",
        "match-nodes=50",
        "openings=book.pgn",
    ];
    let output = run(&folder.to_string_lossy(), &small).unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("round 1: 2 games by random numbers"),
        "{text}"
    );
    assert!(text.contains("epoch 1: loss "), "{text}");
    assert!(text.contains("won endgames finished: "), "{text}");
    assert!(folder.join("target/kira/round-001.kira").is_file());
    assert_eq!(fs::read_dir(folder.join("networks")).unwrap().count(), 0);
    assert_eq!(fs::read_dir(folder.join("results")).unwrap().count(), 0);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn mistakes_stop_it() {
    let folder = env::temp_dir().to_string_lossy().into_owned();
    for arguments in [
        &["games"][..],
        &["games=x"],
        &["game=3"],
        &["window=0"],
        &["match"],
        &["match", "name=a/b"],
        &["match", "name=a", "new=git", "old=git"],
    ] {
        assert!(!run(&folder, arguments).unwrap().status.success());
    }
}
