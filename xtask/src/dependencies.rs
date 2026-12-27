// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks what the engine is built from.

use crate::{TaskError, TaskResult, problems, shell};

/// The crates the shipped engine may contain. All of them forbid `unsafe`.
const ENGINE_CRATES: [&str; 5] = [
    "calvin",
    "calvin-core",
    "calvin-search",
    "calvin-web",
    "kira-net",
];

/// Checks licences and advisories, then what goes into the engine itself.
pub fn check() -> TaskResult {
    shell::cargo(&["deny", "--workspace", "check"])?;
    problems(engine_problems()?)
}

/// What is wrong with the engine's own crates, if anything.
fn engine_problems() -> Result<Vec<String>, TaskError> {
    let arguments = [
        "tree",
        "--package",
        // Everything the engine is made of, and the browser version with it.
        "calvin-web",
        "--edges",
        "normal,build",
        "--prefix",
        "none",
        "--locked",
    ];
    let mut found = outsiders(&shell::output("cargo", &arguments)?);
    for name in ENGINE_CRATES {
        let manifest = format!("crates/{name}/Cargo.toml");
        if !uses_shared_lints(&shell::read(&manifest)?) {
            found.push(format!("{manifest}: must use the workspace lints"));
        }
    }
    if !shell::read("Cargo.toml")?.contains("\nunsafe_code = \"forbid\"\n") {
        found.push("Cargo.toml: the workspace lints must forbid unsafe code".to_string());
    }
    Ok(found)
}

/// The packages in a dependency tree that do not belong in the engine.
fn outsiders(tree: &str) -> Vec<String> {
    tree.lines()
        .filter_map(|line| line.split(' ').next())
        .filter(|name| !ENGINE_CRATES.contains(name))
        .map(|name| format!("the engine must not depend on {name}"))
        .collect()
}

fn uses_shared_lints(manifest: &str) -> bool {
    manifest.contains("\n[lints]\nworkspace = true\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strangers_are_found() {
        assert_eq!(
            outsiders("calvin v0.1.0 (/x)\ncalvin-core v0.1.0 (/y)\n").len(),
            0
        );
        assert_eq!(outsiders("calvin v0.1.0 (/x)\nserde v1.0.0\n").len(), 1);
    }

    #[test]
    fn the_engine_is_clean() {
        assert_eq!(engine_problems().unwrap().len(), 0);
    }

    #[test]
    fn shared_lints() {
        assert!(uses_shared_lints(
            "[package]\n\n[lints]\nworkspace = true\n"
        ));
        assert!(!uses_shared_lints("[package]\n"));
    }
}
