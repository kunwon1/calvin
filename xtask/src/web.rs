// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the page on which Calvin plays in a browser.

use std::fs;
use std::path::Path;

use crate::{TaskError, TaskResult, say, shell};

/// Programs that only read and write text, for any browser.
const TARGET: &str = "wasm32-wasip1";
/// Vector instructions make Calvin nearly twice as fast there. Every browser
/// has had them since Safari 16.4 of March 2023.
const FLAGS: &str = "-C target-feature=+simd128";
/// Where the finished page goes.
const RESULT: &str = "target/web";

/// Compiles Calvin for browsers and puts it beside the files of the page.
pub fn build() -> TaskResult {
    shell::execute("rustup", &["target", "add", TARGET])?;
    let arguments = [
        "build",
        "--release",
        "--locked",
        "--package",
        "calvin-web",
        "--target",
        TARGET,
        "--target-dir",
        "target",
    ];
    shell::cargo_with("RUSTFLAGS", FLAGS, &arguments)?;
    let result = shell::root().join(RESULT);
    copy_folder(&shell::root().join("web"), &result)?;
    let program = format!("target/{TARGET}/release/calvin-web.wasm");
    copy(&shell::root().join(program), &result.join("calvin.wasm"))?;
    say(&format!("the page is in {RESULT}"));
    Ok(())
}

fn copy(from: &Path, to: &Path) -> TaskResult {
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| TaskError::Io(from.display().to_string(), error))
}

/// Copies every file in a folder, and in the folders in it.
fn copy_folder(from: &Path, to: &Path) -> TaskResult {
    let failed = |error| TaskError::Io(from.display().to_string(), error);
    fs::create_dir_all(to).map_err(failed)?;
    for entry in fs::read_dir(from).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            copy_folder(&path, &to.join(name))?;
        } else {
            copy(&path, &to.join(name))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_copied_whole() {
        let result = tempfile::tempdir().unwrap();
        copy_folder(&shell::root().join("web"), result.path()).unwrap();
        for file in ["index.html", "page.js", "worker.js", "pieces/wk.svg"] {
            assert!(result.path().join(file).is_file(), "{file}");
        }
        let missing = shell::root().join("no-such-folder");
        assert!(copy_folder(&missing, result.path()).is_err());
    }
}
