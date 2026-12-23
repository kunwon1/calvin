// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Running programs and reading files, always from the repository root.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{TaskError, TaskResult};

/// The top folder of the repository.
pub fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.parent().unwrap_or(here).to_path_buf()
}

fn command(program: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(arguments).current_dir(root());
    command
}

fn describe(program: &str, arguments: &[&str]) -> String {
    format!("{program} {}", arguments.join(" "))
}

fn finish(mut command: Command, description: String) -> TaskResult {
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(TaskError::Program(description)),
        Err(error) => Err(TaskError::Io(description, error)),
    }
}

/// Runs a program, showing what it prints.
pub fn execute(program: &str, arguments: &[&str]) -> TaskResult {
    finish(command(program, arguments), describe(program, arguments))
}

/// Runs a program inside `target`, for programs that leave files behind.
pub fn execute_in_target(program: &str, arguments: &[&str]) -> TaskResult {
    let mut command = command(program, arguments);
    command.current_dir(root().join("target"));
    finish(command, describe(program, arguments))
}

/// Runs cargo.
pub fn cargo(arguments: &[&str]) -> TaskResult {
    execute("cargo", arguments)
}

/// Runs git.
pub fn git(arguments: &[&str]) -> TaskResult {
    execute("git", arguments)
}

/// Runs cargo with an environment variable set.
pub fn cargo_with(variable: &str, value: &str, arguments: &[&str]) -> TaskResult {
    let mut command = command("cargo", arguments);
    command.env(variable, value);
    finish(command, describe("cargo", arguments))
}

/// Runs a program and returns what it prints.
pub fn output(program: &str, arguments: &[&str]) -> Result<String, TaskError> {
    let description = describe(program, arguments);
    match command(program, arguments).output() {
        Ok(output) if output.status.success() => {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(_) => Err(TaskError::Program(description)),
        Err(error) => Err(TaskError::Io(description, error)),
    }
}

/// Every file in the repository that git does not ignore.
pub fn files() -> Result<Vec<String>, TaskError> {
    let arguments = ["ls-files", "--cached", "--others", "--exclude-standard"];
    let listed = output("git", &arguments)?;
    Ok(listed
        .lines()
        .filter(|file| root().join(file).is_file())
        .map(str::to_string)
        .collect())
}

/// Reads a text file, given its path from the repository root.
pub fn read(path: &str) -> Result<String, TaskError> {
    fs::read_to_string(root().join(path)).map_err(|error| TaskError::Io(path.to_string(), error))
}

/// Reads a file as it is, given its path from the repository root.
pub fn read_bytes(path: &str) -> Result<Vec<u8>, TaskError> {
    fs::read(root().join(path)).map_err(|error| TaskError::Io(path.to_string(), error))
}

/// Replaces a text file, given its path from the repository root.
pub fn write(path: &str, text: &str) -> TaskResult {
    write_bytes(path, text.as_bytes())
}

/// Replaces a file, given its path from the repository root.
pub fn write_bytes(path: &str, bytes: &[u8]) -> TaskResult {
    fs::write(root().join(path), bytes).map_err(|error| TaskError::Io(path.to_string(), error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_say_what_was_run() {
        let error = git(&["no-such-command"]).unwrap_err();
        assert_eq!(error.to_string(), "failed: git no-such-command");
        let error = execute("no-such-program", &[]).unwrap_err();
        assert!(error.to_string().starts_with("no-such-program"));
        assert!(output("git", &["no-such-command"]).is_err());
        assert!(output("no-such-program", &[]).is_err());
        assert!(read("no-such-file").is_err());
        assert!(read_bytes("no-such-file").is_err());
    }

    #[test]
    fn finds_the_repository() {
        assert!(files().unwrap().contains(&"PLAN.md".to_string()));
        assert!(read("LICENSE").unwrap().contains("GNU GENERAL PUBLIC"));
        assert!(read_bytes("networks/kira-17.kira").is_ok());
        assert!(git(&["--version"]).is_ok());
        assert!(execute_in_target("git", &["--version"]).is_ok());
        assert!(cargo_with("CARGO_TERM_QUIET", "true", &["--version"]).is_ok());
    }
}
