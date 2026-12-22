// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! How much of the code the tests run.
//!
//! Of the report, three kinds of line matter, each a name and a value, so it
//! is read without a crate for its format.

use std::fmt::Write;

use crate::{TaskError, TaskResult, problems, say, shell};

const REPORT: &str = "target/coverage.lcov";
const BASELINE: &str = "coverage-baseline.txt";

/// The least coverage allowed, in hundredths of a percent of lines. The part
/// is a path prefix; the empty one is the whole workspace.
const FLOORS: [(&str, &str, u64); 2] = [
    ("calvin-core", "crates/calvin-core/", 9500),
    ("workspace", "", 9000),
];

/// Measures coverage and compares it with the floors and the last record.
pub fn check(update: bool) -> TaskResult {
    let arguments = ["llvm-cov", "--workspace", "--locked", "--lcov"];
    // Counting every step makes the search ten times slower. These two tests
    // run hardly a line that others do not, and the `test` task runs them.
    let skipped = [
        "--",
        "--skip",
        "finds_every_forced_checkmate",
        "--skip",
        "records_are_quiet",
    ];
    shell::cargo(&[&arguments[..], &["--output-path", REPORT], &skipped].concat())?;
    let report = shell::read(REPORT)?.replace('\\', "/");
    let baseline = shell::read(BASELINE)?;

    let measured = FLOORS.map(|(name, part, _)| (name, percentage(&report, part)));
    for (name, value) in measured {
        say(&format!("{name}: {}", show(value)));
    }
    problems(find_problems(measured, &baseline))?;
    if update {
        shell::write(BASELINE, &record(measured))?;
    }
    Ok(())
}

/// The share of lines run, in hundredths of a percent.
fn percentage(report: &str, part: &str) -> u64 {
    let root = shell::root().to_string_lossy().replace('\\', "/");
    let (mut found, mut hit) = (0, 0);
    for file in report.split("end_of_record") {
        let value = |name: &str| file.lines().find_map(|line| line.strip_prefix(name));
        let path = value("SF:").unwrap_or("");
        let path = path.strip_prefix(&root).unwrap_or(path);
        if path.trim_start_matches('/').starts_with(part) {
            let count = |name| value(name).and_then(|text| text.parse().ok()).unwrap_or(0);
            found += count("LF:");
            hit += count("LH:");
        }
    }
    // No lines at all means the report is broken, not that all is well.
    (hit * 10_000_u64).checked_div(found).unwrap_or(0)
}

fn find_problems(measured: [(&str, u64); 2], baseline: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for ((name, value), (_, _, floor)) in measured.into_iter().zip(FLOORS) {
        if value < floor {
            let (value, floor) = (show(value), show(floor));
            problems.push(format!("{name}: {value} is below the floor of {floor}"));
        }
        match recorded(baseline, name) {
            Ok(before) if value < before => {
                let (value, before) = (show(value), show(before));
                problems.push(format!("{name}: {value} is less than before, {before}"));
            }
            Ok(_) => {}
            Err(error) => problems.push(error.to_string()),
        }
    }
    problems
}

/// The last recorded value for a part of the project.
fn recorded(baseline: &str, name: &str) -> Result<u64, TaskError> {
    baseline
        .lines()
        .find_map(|line| line.strip_prefix(name)?.trim().parse().ok())
        .ok_or_else(|| TaskError::Usage(format!("{BASELINE}: no number for {name}")))
}

fn record(measured: [(&str, u64); 2]) -> String {
    let mut text = String::from(
        "# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Lines covered by tests, in hundredths of a percent. Coverage may not fall
# below these. Written by `cargo xtask coverage --update`.
",
    );
    for (name, value) in measured {
        // Writing to a string cannot fail.
        let _ = writeln!(text, "{name} {value}");
    }
    text
}

fn show(hundredths: u64) -> String {
    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "SF:/x/crates/calvin-core/src/a.rs\nLF:100\nLH:99\nend_of_record\n\
                          SF:xtask/src/b.rs\nLF:100\nLH:50\nend_of_record\n";

    #[test]
    fn adds_up_files() {
        assert_eq!(percentage(SAMPLE, ""), 7450);
        assert_eq!(percentage(SAMPLE, "xtask/"), 5000);
        assert_eq!(percentage("", ""), 0);
    }

    #[test]
    fn floors_and_ratchet() {
        let baseline = record([("calvin-core", 9700), ("workspace", 9100)]);
        let check = |core, workspace| {
            let measured = [("calvin-core", core), ("workspace", workspace)];
            find_problems(measured, &baseline).len()
        };
        assert_eq!(check(9700, 9100), 0);
        assert_eq!(check(9800, 9200), 0);
        assert_eq!(check(9699, 9100), 1);
        assert_eq!(check(9400, 8900), 4);
        assert_eq!(find_problems([("calvin-core", 9999); 2], "").len(), 2);
    }

    #[test]
    fn percentages_read_well() {
        assert_eq!(show(9905), "99.05%");
    }
}
