// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks that every departure from the project's standards is registered.
//!
//! docs/standards.md section 6.1 has the policy. The register is DEVIATIONS.md, where an
//! entry is a heading such as `## DEV-001: short title`, followed somewhere
//! below by a line `Status: active` or `Status: retired`.

use crate::source::code_only;
use crate::{TaskResult, problems, shell};

/// How many lines above a deviation its identifier may stand.
const REACH: usize = 4;

/// Checks the code against the register, in both directions.
pub fn check() -> TaskResult {
    let register = shell::read("DEVIATIONS.md")?;
    let mut sources = Vec::new();
    for file in shell::files()? {
        if std::path::Path::new(&file)
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            let text = shell::read(&file)?;
            sources.push((file, text));
        }
    }
    problems(find_problems(&register, &sources))
}

fn find_problems(register: &str, sources: &[(String, String)]) -> Vec<String> {
    let (active, mut problems) = active_entries(register);
    let mut used = Vec::new();
    for (file, text) in sources {
        let code = code_only(text);
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in code.lines().enumerate() {
            if !is_deviation(line) {
                continue;
            }
            let nearby = lines
                .get(index.saturating_sub(REACH)..=index)
                .unwrap_or(&[]);
            let place = format!("{file}:{}", index + 1);
            match nearby.iter().rev().find_map(|line| identifier(line)) {
                None => problems.push(format!("{place}: deviation without an identifier")),
                Some(id) if active.contains(&id) => used.push(id),
                Some(id) => problems.push(format!("{place}: {id} is not an active entry")),
            }
        }
    }
    for id in active {
        if !used.contains(&id) {
            problems.push(format!("DEVIATIONS.md: {id} is active but not in the code"));
        }
    }
    problems
}

/// Whether a line of code, without comments and strings, breaks a standard.
fn is_deviation(code: &str) -> bool {
    let tight: String = code.split_whitespace().collect();
    let has_unsafe = code
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|word| word == "unsafe");
    // An attribute under a condition may have its parts on lines of their own.
    let conditional = |lint: &str| {
        tight.starts_with(lint)
            || tight.contains("cfg_attr(") && tight.contains(&format!(",{lint}"))
    };
    has_unsafe
        || ["[allow(", "[expect(", "coverage(off)"]
            .iter()
            .any(|attribute| tight.contains(attribute))
        || ["allow(", "expect("].into_iter().any(conditional)
}

/// The first identifier such as `DEV-001` in some text.
fn identifier(text: &str) -> Option<&str> {
    let start = text.find("DEV-")?;
    text.get(start..start + 7)
        .filter(|id| id.chars().skip(4).all(|digit| digit.is_ascii_digit()))
}

/// The entries in force, and anything wrong with the register itself.
fn active_entries(register: &str) -> (Vec<&str>, Vec<String>) {
    let mut active = Vec::new();
    let mut problems = Vec::new();
    for entry in register.split("\n## ").skip(1) {
        let title = entry.lines().next().unwrap_or("");
        let Some(id) = identifier(title).filter(|id| title.starts_with(id)) else {
            problems.push(format!("DEVIATIONS.md: entry without identifier: {title}"));
            continue;
        };
        let status = entry.lines().find_map(|line| line.strip_prefix("Status: "));
        match status {
            Some("active") => active.push(id),
            Some("retired") => {}
            _ => problems.push(format!("DEVIATIONS.md: {id} needs a status")),
        }
    }
    (active, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(register: &str, source: &str) -> Vec<String> {
        find_problems(register, &[("a.rs".to_string(), source.to_string())])
    }

    const ACTIVE: &str = "# Register\n\n## DEV-001: fast lookup\n\nStatus: active\n";
    const RETIRED: &str = "# Register\n\n## DEV-001: fast lookup\n\nStatus: retired\n";

    #[test]
    fn registered_deviations_pass() {
        let source = "// DEV-001: no other way.\nunsafe { f() }\n";
        assert_eq!(found(ACTIVE, source).len(), 0);
        assert_eq!(found(RETIRED, "fn f() {}\n").len(), 0);
        assert_eq!(
            found("# Register\n", "// unsafe\nlet a = \"unsafe\";\n").len(),
            0
        );
    }

    #[test]
    fn unregistered_deviations_fail() {
        for source in [
            "unsafe { f() }",
            "#[allow(dead_code)]",
            "#![ expect(dead_code) ]",
            "#[coverage(off)]",
            "#[cfg_attr(test, allow(dead_code))]",
            "#![cfg_attr(\n    not(test),\n    expect(dead_code)\n)]",
        ] {
            assert_eq!(found("# Register\n", source).len(), 1, "{source}");
        }
        for source in [
            "#[cfg_attr(test, derive(Debug))]",
            "let a = b.expect(\"c\");",
        ] {
            assert_eq!(found("# Register\n", source).len(), 0, "{source}");
        }
        let source = "// DEV-001\nunsafe { f() }\n";
        assert_eq!(found(RETIRED, source).len(), 1);
    }

    #[test]
    fn stale_or_malformed_entries_fail() {
        assert_eq!(found(ACTIVE, "").len(), 1);
        assert_eq!(found("\n## Something\n", "").len(), 1);
        assert_eq!(found("\n## DEV-002: no status\n", "").len(), 1);
    }
}
