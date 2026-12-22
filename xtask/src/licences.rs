// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks that every file says who owns it and under what licence.
//!
//! CI also runs `reuse`, the reference tool, which knows every rule. This
//! check stays beside it because it needs no Python, so it can run before
//! every commit, and because it is stricter in one way: every source file must
//! have a header of its own, under this project's licence.

use std::path::Path;

use crate::{TaskResult, problems, shell};

/// Checks every file in the repository.
///
/// A file either carries its own header or is named in REUSE.toml, which
/// covers the ones where a header would be in the way.
pub fn check() -> TaskResult {
    let covered = shell::read("REUSE.toml")?;
    let mut missing = Vec::new();
    for file in shell::files()? {
        if is_covered(&covered, &file) {
            continue;
        }
        let text = shell::read(&file)?;
        if !has_header(&text) {
            missing.push(format!("{file}: no licence header"));
        }
    }
    problems(missing)
}

fn has_header(text: &str) -> bool {
    let top: Vec<&str> = text.lines().take(5).collect();
    let says = |words: &str| top.iter().any(|line| line.contains(words));
    says("SPDX-FileCopyrightText: ") && says("SPDX-License-Identifier: GPL-3.0-or-later")
}

/// Whether REUSE.toml or the REUSE rules themselves cover a file.
///
/// Source files are never covered this way: they must have a header.
fn is_covered(reuse: &str, file: &str) -> bool {
    let extension = Path::new(file)
        .extension()
        .map_or("", |extension| extension.to_str().unwrap_or(""));
    if extension == "rs" {
        return false;
    }
    file == "LICENSE"
        || file.starts_with("LICENSES/")
        || reuse.contains(&format!("\"{file}\""))
        || (!extension.is_empty() && reuse.contains(&format!("\"**.{extension}\"")))
        || ["archive", "results"].iter().any(|folder| {
            file.starts_with(&format!("{folder}/")) && reuse.contains(&format!("\"{folder}/**\""))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers() {
        let header =
            "# SPDX-FileCopyrightText: 2026 A\n# SPDX-License-Identifier: GPL-3.0-or-later\n";
        assert!(has_header(header));
        assert!(!has_header("fn main() {}"));
        assert!(!has_header(&format!("\n\n\n\n\n{header}")));
    }

    #[test]
    fn coverage_by_list() {
        let reuse = "path = [\"Cargo.lock\", \"**.md\", \"a.rs\"]";
        assert!(is_covered(reuse, "Cargo.lock"));
        assert!(is_covered(reuse, "docs/a.md"));
        assert!(!is_covered(reuse, "networks/a.kira"));
        assert!(!is_covered(reuse, "results/a.txt"));
        assert!(is_covered("path = [\"results/**\"]", "results/a.txt"));
        assert!(is_covered(reuse, "LICENSE"));
        assert!(!is_covered(reuse, "a.rs"));
        assert!(!is_covered(reuse, "Cargo.toml"));
    }
}
