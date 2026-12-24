// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The commands a chess program sends, as defined by the UCI specification.

use std::error::Error;
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use calvin_core::{CastlingSide, Colour, FenError, MoveText, ParseMoveError, Position};
use calvin_search::{Clock, Limits, TimeBudget};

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
        moves: Vec<PlayedMove>,
    },
    /// Choose a move.
    Go(GoParameters),
    /// Stop thinking and answer now.
    Stop,
    /// Exit.
    Quit,
    /// Measure yourself. Not part of UCI, but customary.
    Bench,
}

/// A move that has been played, as a chess program names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayedMove {
    /// From one square to another, as UCI has it.
    Text(MoveText),
    /// `O-O` or `O-O-O`. UCI does not know these, but Arena sends them in
    /// games of Chess960.
    Castling(CastlingSide),
}

impl FromStr for PlayedMove {
    type Err = ParseMoveError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "O-O" | "0-0" => Ok(Self::Castling(CastlingSide::King)),
            "O-O-O" | "0-0-0" => Ok(Self::Castling(CastlingSide::Queen)),
            _ => text.parse().map(Self::Text),
        }
    }
}

impl fmt::Display for PlayedMove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => text.fmt(f),
            Self::Castling(CastlingSide::King) => f.write_str("O-O"),
            Self::Castling(CastlingSide::Queen) => f.write_str("O-O-O"),
        }
    }
}

/// What may follow `go`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoParameters {
    /// White's remaining time.
    pub white_time: Option<Duration>,
    /// Black's remaining time.
    pub black_time: Option<Duration>,
    /// What White's clock gains after each move.
    pub white_increment: Duration,
    /// What Black's clock gains after each move.
    pub black_increment: Duration,
    /// Moves until more time is given.
    pub moves_to_go: Option<u32>,
    /// Think for exactly this long.
    pub move_time: Option<Duration>,
    /// Look this many moves by either side ahead.
    pub depth: Option<u8>,
    /// Look at this many positions.
    pub nodes: Option<u64>,
    /// Do not answer until told to stop.
    pub infinite: bool,
}

impl GoParameters {
    fn parse<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<Self, CommandError> {
        let mut parameters = Self::default();
        while let Some(word) = words.next() {
            let mut number = || {
                let text = words.next().ok_or(CommandError::Number)?;
                text.parse::<i64>().map_err(|_| CommandError::Number)
            };
            // Clocks can be overdrawn; that leaves no time, not less than none.
            let time = |number: i64| Duration::from_millis(u64::try_from(number).unwrap_or(0));
            match word {
                "wtime" => parameters.white_time = Some(time(number()?)),
                "btime" => parameters.black_time = Some(time(number()?)),
                "winc" => parameters.white_increment = time(number()?),
                "binc" => parameters.black_increment = time(number()?),
                "movetime" => parameters.move_time = Some(time(number()?)),
                "movestogo" => parameters.moves_to_go = u32::try_from(number()?).ok(),
                "depth" => {
                    let depth = number()?.clamp(1, u8::MAX.into());
                    parameters.depth = u8::try_from(depth).ok();
                }
                "nodes" => parameters.nodes = Some(u64::try_from(number()?).unwrap_or(0)),
                "infinite" => parameters.infinite = true,
                _ => {}
            }
        }
        Ok(parameters)
    }

    /// Whether the search goes on until told to stop. It also does if nothing
    /// was said about when it should end.
    pub(crate) fn is_infinite(&self) -> bool {
        let clocks = self.white_time.or(self.black_time).or(self.move_time);
        self.infinite || clocks.is_none() && self.depth.is_none() && self.nodes.is_none()
    }

    /// The limits for a search on behalf of `side`.
    pub(crate) fn limits(&self, side: Colour, overhead: Duration, lines: usize) -> Limits {
        let (remaining, increment) = match side {
            Colour::White => (self.white_time, self.white_increment),
            Colour::Black => (self.black_time, self.black_increment),
        };
        let clock = remaining.map(|remaining| {
            let clock = Clock {
                remaining,
                increment,
                moves_to_go: self.moves_to_go,
            };
            clock.budget(overhead)
        });
        let fixed = self.move_time.map(|time| TimeBudget::fixed(time, overhead));
        Limits {
            depth: self.depth,
            nodes: self.nodes,
            time: fixed.or(clock).filter(|_| !self.infinite),
            lines,
        }
    }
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
    /// A word after `go` needs a number and did not get one.
    Number,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PositionKind => f.write_str("expected startpos or fen after position"),
            Self::Fen(error) => write!(f, "bad position: {error}"),
            Self::Move(error) => write!(f, "bad move: {error}"),
            Self::OptionName => f.write_str("expected name after setoption"),
            Self::Number => f.write_str("expected a number"),
        }
    }
}

impl Error for CommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fen(error) => Some(error),
            Self::Move(error) => Some(error),
            Self::PositionKind | Self::OptionName | Self::Number => None,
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
                "go" => Self::Go(GoParameters::parse(words)?),
                "stop" => Self::Stop,
                "quit" => Self::Quit,
                "bench" => Self::Bench,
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
            ("bench", Command::Bench),
        ] {
            assert_eq!(Command::parse(line), Ok(Some(command)), "{line}");
        }
        assert_eq!(Command::parse(""), Ok(None));
        assert_eq!(Command::parse("hello there"), Ok(None));
    }

    fn go(line: &str) -> GoParameters {
        match Command::parse(line) {
            Ok(Some(Command::Go(parameters))) => parameters,
            other => panic!("{line}: {other:?}"),
        }
    }

    #[test]
    fn go_reads_every_parameter() {
        let ms = Duration::from_millis;
        assert_eq!(
            go("go wtime 1 btime 2 winc 3 binc 4 movestogo 5 depth 6 nodes 7 movetime 8 infinite"),
            GoParameters {
                white_time: Some(ms(1)),
                black_time: Some(ms(2)),
                white_increment: ms(3),
                black_increment: ms(4),
                moves_to_go: Some(5),
                depth: Some(6),
                nodes: Some(7),
                move_time: Some(ms(8)),
                infinite: true,
            }
        );
        assert_eq!(go("go wtime -20").white_time, Some(Duration::ZERO));
        assert_eq!(go("go depth 0").depth, Some(1));
        assert_eq!(go("go depth 1000").depth, Some(255));
        for line in ["go depth", "go wtime x", "go nodes depth 3"] {
            assert_eq!(Command::parse(line), Err(CommandError::Number), "{line}");
        }
    }

    #[test]
    fn go_without_an_end_is_infinite() {
        assert!(go("go").is_infinite());
        assert!(go("go infinite depth 3").is_infinite());
        for line in ["go depth 3", "go nodes 3", "go movetime 3", "go btime 3"] {
            assert!(!go(line).is_infinite(), "{line}");
        }
    }

    #[test]
    fn each_side_uses_its_own_clock() {
        let parameters = go("go wtime 60000 btime 6000 binc 100");
        let budget = |side| {
            let limits = parameters.limits(side, Duration::ZERO, 1);
            limits.time.map(|time| (time.target, time.limit))
        };
        let ms = Duration::from_millis;
        // A minute for White: a thirtieth to aim for, a tenth at most.
        assert_eq!(budget(Colour::White), Some((ms(2000), ms(6000))));
        // Six seconds and an increment for Black: far less either way.
        assert_eq!(budget(Colour::Black), Some((ms(275), ms(600))));
        let fixed = go("go movetime 70 wtime 5").limits(Colour::White, Duration::ZERO, 1);
        assert_eq!(
            fixed.time.map(|time| time.limit),
            Some(Duration::from_millis(70))
        );
        let endless = go("go infinite wtime 5").limits(Colour::White, Duration::ZERO, 1);
        assert_eq!(endless.time, None);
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
