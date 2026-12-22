// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What can go wrong.

use std::error::Error;
use std::path::Path;
use std::{fmt, io};

/// Why a match or a learning round could not be completed.
#[derive(Debug)]
pub enum LevyError {
    /// A file or program could not be used.
    Io(String, io::Error),
    /// The match runner reported failure. Holds the end of what it said.
    Runner(String),
    /// The match runner said something that could not be understood.
    Unreadable(String),
    /// Games ended in a crash, an illegal move or lost time.
    Faults(usize),
    /// The engine did not accept a network. Holds its answer.
    Network(String),
    /// A program is not an engine that can play. Holds its answer.
    Program(String),
    /// A part of the round failed.
    Part(Box<dyn Error + Send + Sync>),
}

impl LevyError {
    /// Says which file or program an error is about.
    pub(crate) fn about(path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |error| Self::Io(path.display().to_string(), error)
    }

    pub(crate) fn part(error: impl Error + Send + Sync + 'static) -> Self {
        Self::Part(Box::new(error))
    }
}

impl fmt::Display for LevyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(what, error) => write!(f, "{what}: {error}"),
            Self::Runner(text) => write!(f, "the match runner failed:\n{text}"),
            Self::Unreadable(text) => write!(f, "no result in what the runner said:\n{text}"),
            Self::Faults(count) => write!(f, "{count} games did not end properly"),
            Self::Network(text) => write!(f, "the engine refused a network: {text}"),
            Self::Program(text) => write!(f, "not an engine that can play: {text}"),
            Self::Part(error) => error.fmt(f),
        }
    }
}

impl Error for LevyError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_say_what_happened() {
        let lost = LevyError::about(Path::new("a.kira"))(io::Error::other("lost"));
        assert_eq!(lost.to_string(), "a.kira: lost");
        for (error, words) in [
            (LevyError::Runner("no engine".to_string()), "no engine"),
            (LevyError::Unreadable("hello".to_string()), "hello"),
            (LevyError::Faults(3), "3 games"),
            (LevyError::Network("no file".to_string()), "no file"),
            (LevyError::Program("odd".to_string()), "odd"),
            (LevyError::part(io::Error::other("broken")), "broken"),
        ] {
            assert!(error.to_string().contains(words), "{error}");
        }
    }
}
