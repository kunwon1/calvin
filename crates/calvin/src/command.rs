// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The commands a chess program sends, as defined by the UCI specification.

use std::error::Error;
use std::fmt;

use calvin_core::{FenError, MoveText, ParseMoveError, Position};

/// A command from the chess program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Say who you are and what options you have.
    Uci,
    /// Answer when ready for more.
    IsReady,
    /// The next position is from a different game.
    UciNewGame,
    /// Set an option.
    SetOption {
        /// The option's name.
        name: String,
        /// Its new value, empty if none was given.
        value: String,
    },
    /// Think about this position next.
    Position {
        /// The position before the moves.
        start: Box<Position>,
        /// The moves to play from there.
        moves: Vec<MoveText>,
    },
    /// Choose a move.
    Go {
        /// Do not answer until told to stop.
        infinite: bool,
    },
    /// Stop thinking and answer now.
    Stop,
    /// Exit.
    Quit,
}

/// Why a command could not be understood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// `position` was not followed by `startpos` or `fen`.
    PositionKind,
    /// The position's text was refused.
    Fen(FenError),
    /// One of the moves was not written as a move.
    Move(ParseMoveError),
    /// `setoption` did not name an option.
    OptionName,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PositionKind => f.write_str("expected startpos or fen after position"),
            Self::Fen(error) => write!(f, "bad position: {error}"),
            Self::Move(error) => write!(f, "bad move: {error}"),
            Self::OptionName => f.write_str("expected name after setoption"),
        }
    }
}

impl Error for CommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fen(error) => Some(error),
            Self::Move(error) => Some(error),
            Self::PositionKind | Self::OptionName => None,
        }
    }
}

impl From<FenError> for CommandError {
    fn from(error: FenError) -> Self {
        Self::Fen(error)
    }
}

impl From<ParseMoveError> for CommandError {
    fn from(error: ParseMoveError) -> Self {
        Self::Move(error)
    }
}

impl Command {
    /// Reads one line. Returns `None` if there is no known command in it.
    ///
    /// As the specification asks, unknown words before a command are skipped.
    ///
    /// # Errors
    ///
    /// Fails if a known command is followed by something it does not allow.
    pub fn parse(line: &str) -> Result<Option<Self>, CommandError> {
        let mut words = line.split_whitespace();
        while let Some(word) = words.next() {
            let command = match word {
                "uci" => Self::Uci,
                "isready" => Self::IsReady,
                "ucinewgame" => Self::UciNewGame,
                "setoption" => parse_option(words)?,
                "position" => parse_position(words)?,
                "go" => Self::Go {
                    infinite: words.any(|word| word == "infinite"),
                },
                "stop" => Self::Stop,
                "quit" => Self::Quit,
                _ => continue,
            };
            return Ok(Some(command));
        }
        Ok(None)
    }
}

fn parse_option<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<Command, CommandError> {
    if words.next() != Some("name") {
        return Err(CommandError::OptionName);
    }
    // Names and values may both contain spaces.
    let name: Vec<&str> = words.by_ref().take_while(|&word| word != "value").collect();
    let value: Vec<&str> = words.collect();
    if name.is_empty() {
        return Err(CommandError::OptionName);
    }
    Ok(Command::SetOption {
        name: name.join(" "),
        value: value.join(" "),
    })
}

fn parse_position<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<Command, CommandError> {
    let kind = words.next();
    let text: Vec<&str> = words.by_ref().take_while(|&word| word != "moves").collect();
    let start = match kind {
        Some("startpos") => Position::start(),
        Some("fen") => text.join(" ").parse()?,
        _ => return Err(CommandError::PositionKind),
    };
    Ok(Command::Position {
        start: Box::new(start),
        moves: words.map(str::parse).collect::<Result<_, _>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_commands() {
        for (line, command) in [
            ("uci\r\n", Command::Uci),
            ("  isready  ", Command::IsReady),
            ("ucinewgame", Command::UciNewGame),
            ("stop", Command::Stop),
            ("quit", Command::Quit),
            ("nonsense words stop", Command::Stop),
            ("go wtime 100 btime 100", Command::Go { infinite: false }),
            ("go infinite", Command::Go { infinite: true }),
        ] {
            assert_eq!(Command::parse(line), Ok(Some(command)), "{line}");
        }
        assert_eq!(Command::parse(""), Ok(None));
        assert_eq!(Command::parse("hello there"), Ok(None));
    }

    #[test]
    fn options() {
        let parse = |line| Command::parse(line);
        let option = |name: &str, value: &str| {
            Ok(Some(Command::SetOption {
                name: name.to_string(),
                value: value.to_string(),
            }))
        };
        assert_eq!(
            parse("setoption name Random Seed value 12"),
            option("Random Seed", "12")
        );
        assert_eq!(parse("setoption name Clear"), option("Clear", ""));
        assert_eq!(parse("setoption"), Err(CommandError::OptionName));
        assert_eq!(parse("setoption name"), Err(CommandError::OptionName));
    }

    #[test]
    fn positions() {
        let start = Command::parse("position startpos moves e2e4 e7e5");
        assert_eq!(
            start,
            Ok(Some(Command::Position {
                start: Box::new(Position::start()),
                moves: vec!["e2e4".parse().unwrap(), "e7e5".parse().unwrap()],
            }))
        );
        let text = "4k3/8/8/8/8/8/8/4K3 b - - 5 60";
        let fen = Command::parse(&format!("position fen {text}"));
        assert_eq!(
            fen,
            Ok(Some(Command::Position {
                start: Box::new(text.parse().unwrap()),
                moves: Vec::new(),
            }))
        );
    }

    #[test]
    fn errors_explain_themselves() {
        for (line, words) in [
            ("position", "startpos or fen"),
            ("position middle", "startpos or fen"),
            ("position fen 8/8 w", "bad position"),
            ("position startpos moves e9e4", "bad move"),
            ("setoption value 3", "expected name"),
        ] {
            let error = Command::parse(line).unwrap_err();
            assert!(error.to_string().contains(words), "{line}: {error}");
            let has_cause = matches!(error, CommandError::Fen(_) | CommandError::Move(_));
            assert_eq!(error.source().is_some(), has_cause);
        }
    }
}
