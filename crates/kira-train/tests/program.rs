// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the real program.

use std::fs::{self, File};
use std::num::NonZero;
use std::process::{Command, Output};
use std::{env, io, process};

use kira_datagen::{GameSettings, generate, write_records};
use kira_net::Network;

fn run(arguments: &[&str]) -> io::Result<Output> {
    let mut program = Command::new(env!("CARGO_BIN_EXE_kira-train"));
    program.args(arguments).output()
}

#[test]
fn turns_data_into_a_network() {
    let folder = env::temp_dir().join(format!("kira-train-{}", process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let threads = NonZero::new(2).unwrap();
    let settings = GameSettings { nodes: 100 };
    for (name, seed) in [("a.data", 1), ("b.data", 2)] {
        let data = generate(&Network::random(1), settings, seed, 8, threads).unwrap();
        write_records(File::create(path(name)).unwrap(), &data.records).unwrap();
    }

    let data = format!("data={},{}", path("a.data"), path("b.data"));
    let out = format!("out={}", path("new.kira"));
    let output = run(&[&data, &out, "epochs=2", "batch=64", "score-share=0.5"]).unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("epoch 2: loss "), "{text}");
    assert!(text.contains("rounding changes evaluations"), "{text}");
    let network = Network::from_bytes(&fs::read(path("new.kira")).unwrap()).unwrap();
    assert_ne!(network, Network::random(1));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn mistakes_stop_it() {
    for arguments in [
        &["out=x.kira"][..],
        &["data=no-such-file", "out=x.kira"],
        &["data=x.data", "out=x.kira", "epoch=3"],
    ] {
        assert!(!run(arguments).unwrap().status.success(), "{arguments:?}");
    }
}
