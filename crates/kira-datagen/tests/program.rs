// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the real program.

use std::process::{Command, Output};
use std::{env, fs, io, process};

use kira_datagen::read_records;
use kira_net::Network;

fn run(arguments: &[&str]) -> io::Result<Output> {
    let mut program = Command::new(env!("CARGO_BIN_EXE_kira-datagen"));
    program.args(arguments).output()
}

#[test]
fn writes_what_the_job_asks_for() {
    let folder = env::temp_dir().join(format!("kira-datagen-{}", process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    fs::write(path("other.kira"), Network::random(2).to_bytes()).unwrap();

    let data = |name: &str, more: &[&str]| {
        let out = format!("out={}", path(name));
        let output = run(&[&["games=4", "nodes=100", &out], more].concat()).unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.starts_with(b"4 games, "));
        fs::read(path(name)).unwrap()
    };
    let first = data("a.data", &["threads=1"]);
    assert_ne!(read_records(&first[..]).unwrap().len(), 0);
    assert_eq!(first, data("b.data", &["threads=3", "seed=1"]));
    assert_ne!(first, data("c.data", &["seed=2"]));
    let network = format!("network={}", path("other.kira"));
    assert_ne!(first, data("d.data", &[&network]));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn mistakes_stop_it() {
    for arguments in [
        &["games=4"][..],
        &["out=x.data", "games=many"],
        &["out=x.data", "games=1", "gmaes=2"],
        &["out=x.data", "games=1", "network=no-such-file"],
    ] {
        assert!(!run(arguments).unwrap().status.success(), "{arguments:?}");
    }
}
