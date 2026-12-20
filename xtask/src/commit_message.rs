// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The form of commit messages. CONTRIBUTING.md describes it.

/// What is wrong with a commit message, if anything.
pub fn problems(message: &str) -> Vec<String> {
    let lines: Vec<&str> = message
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    let subject = lines.first().copied().unwrap_or("");
    let mut problems = Vec::new();
    let mut require = |fine: bool, problem: &str| {
        if !fine {
            problems.push(format!("commit message: {problem}"));
        }
    };
    require(
        subject.chars().next().is_some_and(char::is_uppercase),
        "the first line must start with a capital letter",
    );
    require(
        subject.chars().count() <= 72,
        "the first line must be at most 72 characters",
    );
    require(
        !subject.ends_with('.'),
        "the first line must not end with a full stop",
    );
    require(
        lines.get(1).is_none_or(|line| line.trim().is_empty()),
        "the second line must be empty",
    );
    require(
        lines
            .iter()
            .filter_map(|line| line.strip_prefix("Bench:"))
            .all(|count| count.trim().parse::<u64>().is_ok()),
        "Bench: must be followed by a node count",
    );
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_messages() {
        for message in [
            "Add move generation",
            "Add search\n\nIt looks ahead.\n\nBench: 12345\n# comment",
        ] {
            assert!(problems(message).is_empty(), "{message}");
        }
    }

    #[test]
    fn bad_messages() {
        for message in [
            "",
            "add move generation",
            "Add move generation.",
            "Add move generation\nand more",
            "Add search\n\nBench: many",
            &"A".repeat(73),
        ] {
            assert_eq!(problems(message).len(), 1, "{message}");
        }
    }
}
