// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs a whole match between two builds with the real program. Small scripts
//! stand in for the engine and for fastchess, so it needs neither.
//!
//! Alone in its file, because a program just written cannot be started on
//! Linux while another thread is starting one.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

/// What fastchess says at the end of a match that the new build won.
const ANSWER: &str = "\
--------------------------------------------------
Results of New vs Old (8+0.08, 1t, 16MB, book.pgn):
Elo: 90.00 +/- 20.00, nElo: 120.00 +/- 25.00
LOS: 100.00 %, DrawRatio: 0.00 %, PairsRatio: inf
Games: 2, Wins: 2, Losses: 0, Draws: 0, Points: 2.0 (100.00 %)
Ptnml(0-2): [0, 0, 0, 0, 1], WL/DD Ratio: inf
LLR: 2.95 (100.0%) (-2.94, 2.94) [0.00, 10.00]
--------------------------------------------------
SPRT ([0.00, 10.00]) completed - H1 was accepted
";

const GAMES: &str = "\
[Event \"Test\"]
[White \"New\"]
[Black \"Old\"]
[Result \"1-0\"]
[Termination \"normal\"]

1. e4 1-0

[Event \"Test\"]
[White \"Old\"]
[Black \"New\"]
[Result \"0-1\"]
[Termination \"time forfeit\"]

1. e4 0-1

";

/// Counts positions, gives its name when asked, and accepts any option.
#[cfg(windows)]
const ENGINE: &str = "@echo off\r
if \"%1\"==\"bench\" (echo 100 nodes 200 nps& exit /b 0)\r
findstr /b uci >nul && echo id name Stand-in\r
exit /b 0\r
";
#[cfg(not(windows))]
const ENGINE: &str = "#!/bin/sh
if [ \"$1\" = bench ]; then echo 100 nodes 200 nps; exit; fi
if grep -q '^uci'; then echo id name Stand-in; fi
";

/// Started in the folder where the games belong.
#[cfg(windows)]
const RUNNER: &str = "@echo off\r
if \"%1\"==\"-version\" (echo stand-in runner& exit /b 0)\r
type ..\\..\\answer.txt\r
copy /y ..\\..\\games.pgn trial.pgn >nul\r
";
#[cfg(not(windows))]
const RUNNER: &str = "#!/bin/sh
if [ \"$1\" = -version ]; then echo stand-in runner; exit; fi
cat ../../answer.txt
cat ../../games.pgn > trial.pgn
";

/// Writes a script that can be started like any program.
fn script(folder: &Path, name: &str, text: &str) -> io::Result<PathBuf> {
    let path = folder.join(name).with_extension("cmd");
    fs::write(&path, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(path)
}

#[test]
fn a_match_between_builds_is_written_down_once() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    fs::write(folder.join("book.pgn"), "").unwrap();
    fs::write(folder.join("answer.txt"), ANSWER).unwrap();
    fs::write(folder.join("games.pgn"), GAMES).unwrap();
    script(folder, "engine", ENGINE).unwrap();
    let runner = script(folder, "runner", RUNNER).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_levy"))
            .args(["match", "--name=trial", "--new=engine.cmd"])
            .args(["--old=engine.cmd", "--openings=book.pgn"])
            .args(["--about", "a test", "--elo0", "-5", "--elo1=0"])
            .arg("--no-adjudication")
            .current_dir(folder)
            .env("FASTCHESS", &runner)
            .output()
            .unwrap()
    };
    let output = run();
    let complaint = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{complaint}");
    let result = fs::read_to_string(folder.join("results/trial.txt")).unwrap();
    for words in [
        "decision: passed: not worse\n  Elo: 90.00",
        "games: 2 decided\nlost on time: 0 by the new build, 1 by the old\n",
        "new: Stand-in, bench 100 nodes 200 nps, git blob ",
        "-each tc=8+0.08 option.Hash=16 option.Threads=1 -srand 1 -rounds 10000 ",
        "-sprt elo0=-5 elo1=0 alpha=0.05 beta=0.05 model=logistic\n",
        "\nabout: a test\ncomputer: ",
        "\nrunner: stand-in runner\nopenings: book.pgn, git blob ",
    ] {
        assert!(result.contains(words), "{words} is not in {result}");
    }
    assert!(!run().status.success(), "a result was replaced");
    two_networks_are_measured(folder, &runner).unwrap();
}

/// Part of the test above, because no other test may run beside it.
fn two_networks_are_measured(folder: &Path, runner: &Path) -> io::Result<()> {
    fs::write(folder.join("new.kira"), "new")?;
    fs::write(folder.join("old.kira"), "old")?;
    fs::remove_file(folder.join("results/trial.txt"))?;
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_levy"))
            .args(["networks", "--name=trial", "--engine=engine.cmd"])
            .args(["--new=new.kira", "--old=old.kira", "--games=2"])
            .args(["--openings=book.pgn", "--about=a test"])
            .current_dir(folder)
            .env("FASTCHESS", runner)
            .output()
    };
    assert!(!run()?.status.success(), "a game was lost on time");
    let games = GAMES.replace("time forfeit", "normal");
    fs::write(folder.join("games.pgn"), games)?;
    let output = run()?;
    let complaint = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{complaint}");
    let result = fs::read_to_string(folder.join("results/trial.txt"))?;
    for words in [
        "Elo: 90.00",
        "\ngames: 2 decided\nnew: new.kira, git blob ",
        "\nold: old.kira, git blob ",
        "\nengine: Stand-in, bench 100 nodes 200 nps, git blob ",
        "option.EvalFile=new.kira",
        "-each nodes=10000 -rounds 1 -games 2 -repeat -concurrency ",
        "\nabout: a test\nrunner: stand-in runner\n",
    ] {
        assert!(result.contains(words), "{words} is not in {result}");
    }
    assert!(!result.contains("-sprt"), "{result}");
    Ok(())
}
