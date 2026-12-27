// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Calvin for a web page.
//!
//! The page knows nothing about chess. It sends the moves of the game so far
//! and is told the position, the legal moves, whether the game is over, and,
//! if it asked for one, Calvin's move. Everything is plain text, one fact on a
//! line, because reading and writing text is all that a browser has to provide
//! then: no outside code and no `unsafe`.
//!
//! Each request is a run of its own, on one thread. A browser cannot hand a
//! running program more input without threads, which GitHub's pages do not
//! allow.

mod notation;

use std::fmt::Write as _;
use std::io::{self, BufRead, Write};
use std::time::Duration;

use calvin_core::{Colour, Position};
use calvin_search::TranspositionTable;
use calvin_search::{Game, Limits, Line, Report, Score, Search, StopSignal, TimeBudget};

use notation::written;

/// The size of the table of remembered positions, in megabytes.
const HASH: usize = 16;
/// The longest Calvin may be asked to think.
const LONGEST: Duration = Duration::from_secs(60);
/// For how many moves by either side the opening is varied.
const VARIED: usize = 8;
/// How many moves to choose from while it is.
const CHOICES: usize = 4;
/// How much worse than the best a chosen move may be, in hundredths of a pawn.
const CONCESSION: i32 = 25;

/// What the page wants to know.
#[derive(Debug, Default)]
struct Request {
    moves: Vec<String>,
    think: Option<Duration>,
    /// Picks among the good opening moves, so that games differ.
    variety: Option<usize>,
}

impl Request {
    fn read(input: impl BufRead) -> io::Result<Result<Self, String>> {
        let mut request = Self::default();
        for line in input.lines() {
            let line = line?;
            let mut words = line.split_whitespace();
            let known = match words.next() {
                None => true,
                Some("moves") => {
                    request.moves = words.map(str::to_owned).collect();
                    true
                }
                Some("think") => {
                    let time = words.next().and_then(|word| word.parse().ok());
                    request.think = time.map(|time| Duration::from_millis(time).min(LONGEST));
                    time.is_some()
                }
                Some("variety") => {
                    request.variety = words.next().and_then(|word| word.parse().ok());
                    request.variety.is_some()
                }
                Some(_) => false,
            };
            if !known {
                return Ok(Err(format!("cannot read: {line}")));
            }
        }
        Ok(Ok(request))
    }
}

/// Answers one request.
///
/// ```
/// let mut output = Vec::new();
/// calvin_web::answer(&b"moves e2e4 e7e5\nthink 20\n"[..], &mut output)?;
/// let output = String::from_utf8_lossy(&output);
/// assert!(output.contains("\nplayed e4 e5\n"));
/// assert!(output.contains("\nmove "));
/// # Ok::<(), std::io::Error>(())
/// ```
///
/// # Errors
///
/// Fails if the input cannot be read or the output cannot be written. A
/// request that makes no sense is answered with a line that begins `error`.
pub fn answer(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let request = match Request::read(input)? {
        Ok(request) => request,
        Err(problem) => return writeln!(output, "error {problem}"),
    };
    let mut game = Game::new(Position::start());
    let mut played = String::new();
    for text in &request.moves {
        let position = game.position();
        let found = text.parse().ok().and_then(|text| position.find_move(text));
        let Some(mv) = found else {
            return writeln!(output, "error {text} is illegal in {position}");
        };
        played.push(' ');
        played.push_str(&written(position, mv));
        game.play(mv);
    }
    let result = result(&game);
    output.write_all(describe(&game, &played, result).as_bytes())?;
    output.flush()?;
    match request.think {
        Some(time) if result.is_none() => {
            let variety = request.variety.filter(|_| request.moves.len() < VARIED);
            think(&game, time, variety, &mut output)
        }
        _ => Ok(()),
    }
}

/// How the game ended, if it did.
fn result(game: &Game) -> Option<&'static str> {
    let position = game.position();
    if position.legal_moves().is_empty() {
        return Some(match (position.in_check(), position.side_to_move()) {
            (true, Colour::White) => "0-1 checkmate",
            (true, Colour::Black) => "1-0 checkmate",
            (false, _) => "1/2-1/2 stalemate",
        });
    }
    if !game.is_drawn() {
        None
    } else if position.has_insufficient_material() {
        Some("1/2-1/2 too few pieces to win")
    } else if position.halfmove_clock() >= 100 {
        Some("1/2-1/2 fifty moves without progress")
    } else {
        Some("1/2-1/2 the same position three times")
    }
}

/// The facts about the position.
fn describe(game: &Game, played: &str, result: Option<&str>) -> String {
    let position = game.position();
    let mut text = format!(
        "version {}\nposition {position}\nplayed{played}\nlegal",
        env!("CARGO_PKG_VERSION")
    );
    if result.is_none() {
        for mv in position.legal_moves().iter() {
            // Writing to a string cannot fail.
            let _ = write!(text, " {mv}");
        }
    }
    text.push('\n');
    if position.in_check() {
        let _ = writeln!(text, "check {}", position.king(position.side_to_move()));
    }
    if let Some(result) = result {
        let _ = writeln!(text, "result {result}");
    }
    text
}

/// Searches, telling what is found at each depth, and ends with a move.
fn think(
    game: &Game,
    time: Duration,
    variety: Option<usize>,
    output: &mut impl Write,
) -> io::Result<()> {
    let kira = calvin::built_in_network();
    let table = TranspositionTable::new(HASH).map_err(io::Error::other)?;
    let stop = StopSignal::default();
    let limits = Limits {
        time: Some(TimeBudget::fixed(time, Duration::ZERO)),
        lines: if variety.is_some() { CHOICES } else { 1 },
        ..Limits::default()
    };
    let mut told = Ok(());
    let mut latest = None;
    let outcome = Search::new(&kira, &table, &stop).run(game, &limits, |report| {
        if let (Ok(()), Some(line)) = (&told, report.lines.first()) {
            let effort = Effort::of(report);
            told = tell(line, &effort, game.position(), output);
            latest = Some(effort);
        }
    });
    told?;
    let chosen = variety.and_then(|variety| choose(&outcome.lines, variety));
    // What was told last is about the best move, which may not be the one.
    if let (Some(line), Some(effort)) = (chosen, latest) {
        tell(line, &effort, game.position(), output)?;
    }
    let mv = chosen.and_then(|line| line.moves.first().copied());
    match mv.or_else(|| outcome.best_move()) {
        Some(mv) => writeln!(output, "move {mv}"),
        None => Ok(()),
    }
}

/// One of the lines that are nearly as good as the best.
fn choose(lines: &[Line], variety: usize) -> Option<&Line> {
    let best = lines.first()?.score.centipawns();
    let good = lines
        .iter()
        .take_while(|line| best - line.score.centipawns() <= CONCESSION)
        .count();
    lines.get(variety.checked_rem(good)?)
}

/// How much work a search has done.
struct Effort {
    depth: u8,
    nodes: u64,
    time: Duration,
}

impl Effort {
    const fn of(report: &Report<'_>) -> Self {
        Self {
            depth: report.depth,
            nodes: report.nodes,
            time: report.time,
        }
    }
}

/// Tells of one line of play and what it took to find.
fn tell(
    line: &Line,
    effort: &Effort,
    position: &Position,
    output: &mut impl Write,
) -> io::Result<()> {
    let mut text = String::new();
    let mut after = position.clone();
    for &mv in &line.moves {
        text.push(' ');
        text.push_str(&written(&after, mv));
        after.make(mv);
    }
    writeln!(
        output,
        "thought {} {} {} {}{text}",
        effort.depth,
        for_white(line.score, position.side_to_move()),
        effort.nodes,
        effort.time.as_millis(),
    )?;
    output.flush()
}

/// A score the way people read it: good for White is positive, `#` counts the
/// moves to checkmate.
fn for_white(score: Score, side: Colour) -> String {
    let good_for_white = (score.value() >= 0) == (side == Colour::White);
    let sign = if good_for_white { '+' } else { '-' };
    if let Some(plies) = score.plies_to_mate() {
        return format!("{sign}#{}", plies.div_ceil(2));
    }
    let hundredths = score.centipawns().unsigned_abs();
    format!("{sign}{}.{:02}", hundredths / 100, hundredths % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(request: &str) -> String {
        let mut output = Vec::new();
        answer(request.as_bytes(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    /// What follows a word at the start of a line.
    fn fact<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
        answer
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
    }

    #[test]
    fn describes_the_start() {
        let text = ask("");
        let position = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        assert_eq!(fact(&text, "position"), Some(position));
        assert_eq!(fact(&text, "legal").unwrap().split(' ').count(), 20);
        assert_eq!(fact(&text, "version"), Some(env!("CARGO_PKG_VERSION")));
        for absent in ["check", "result", "move", "thought", "error"] {
            assert_eq!(fact(&text, absent), None, "{absent}");
        }
    }

    #[test]
    fn follows_a_game_to_checkmate() {
        let text = ask("moves f2f3 e7e5 g2g4 d8h4\nthink 1000\n");
        assert_eq!(fact(&text, "played"), Some("f3 e5 g4 Qh4#"));
        assert_eq!(fact(&text, "check"), Some("e1"));
        assert_eq!(fact(&text, "result"), Some("0-1 checkmate"));
        assert!(text.contains("\nlegal\n"));
        // There is nothing left to think about.
        assert_eq!(fact(&text, "move"), None);
    }

    #[test]
    fn knows_every_way_a_game_ends() {
        let game = |text: &str| Game::new(text.parse().unwrap());
        for (position, expected) in [
            ("R5k1/5ppp/8/8/8/8/8/4K3 b - - 0 1", Some("1-0 checkmate")),
            ("k7/8/1Q6/8/8/8/8/4K3 b - - 0 1", Some("1/2-1/2 stalemate")),
            (
                "k7/8/8/8/8/8/8/4K1N1 b - - 0 1",
                Some("1/2-1/2 too few pieces to win"),
            ),
            (
                "k7/8/8/8/8/8/8/4K2R b - - 100 90",
                Some("1/2-1/2 fifty moves without progress"),
            ),
            ("k7/8/8/8/8/8/8/4K2R b - - 99 90", None),
        ] {
            assert_eq!(result(&game(position)), expected, "{position}");
        }
        let around = " g1f3 g8f6 f3g1 f6g8";
        let once = ask(&format!("moves{around}"));
        assert_eq!(fact(&once, "result"), None);
        let twice = ask(&format!("moves{around}{around}"));
        let repeated = Some("1/2-1/2 the same position three times");
        assert_eq!(fact(&twice, "result"), repeated);
    }

    #[test]
    fn plays_a_legal_move_and_says_why() {
        for variety in ["", "variety 1", "variety 2", "variety 3"] {
            let text = ask(&format!("moves e2e4\nthink 50\n{variety}\n"));
            let mv = fact(&text, "move").unwrap();
            let legal = fact(&text, "legal").unwrap();
            assert!(legal.split(' ').any(|other| other == mv), "{text}");
            let thought: Vec<_> = fact(&text, "thought").unwrap().split(' ').collect();
            assert_eq!(thought[0], "1", "{text}");
            assert!(thought[1].starts_with(['+', '-']), "{text}");
            assert!(thought.len() > 4, "{text}");
            // The last thing said is about the move that is played.
            let line = text.lines().rfind(|line| line.starts_with("thought"));
            let first = line.unwrap().split(' ').nth(5).unwrap();
            let after = ask(&format!("moves e2e4 {mv}"));
            assert_eq!(fact(&after, "played"), Some(&*format!("e4 {first}")));
        }
    }

    #[test]
    fn varies_only_between_good_moves() {
        let moves = Position::start().legal_moves();
        let line = |index: usize, pawns: i32| Line {
            score: Score::evaluation(pawns * i32::from(Score::PAWN) / 10),
            moves: vec![moves[index]],
        };
        // The third is half a pawn worse than the best.
        let lines = [line(0, 3), line(1, 2), line(2, -2)];
        let chosen = |variety| choose(&lines, variety).unwrap().moves[0];
        assert_eq!(chosen(0), moves[0]);
        assert_eq!(chosen(1), moves[1]);
        assert_eq!(chosen(2), moves[0]);
        assert_eq!(choose(&[], 1), None);
    }

    #[test]
    fn scores_are_from_whites_side() {
        let pawn = Score::evaluation(i32::from(Score::PAWN));
        assert_eq!(for_white(pawn, Colour::White), "+1.00");
        assert_eq!(for_white(pawn, Colour::Black), "-1.00");
        assert_eq!(for_white(-pawn, Colour::Black), "+1.00");
        assert_eq!(for_white(-Score::mated_at(3), Colour::White), "+#2");
        assert_eq!(for_white(Score::mated_at(2), Colour::White), "-#1");
    }

    #[test]
    fn nonsense_is_refused() {
        for request in [
            "moves e2e5",
            "moves hello",
            "think soon",
            "variety",
            "dance",
        ] {
            let text = ask(request);
            assert!(text.starts_with("error "), "{request}: {text}");
            assert_eq!(text.lines().count(), 1, "{request}");
        }
    }
}
