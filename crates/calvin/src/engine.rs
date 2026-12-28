// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the engine does with each command.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::ops::{ControlFlow, RangeInclusive};
use std::panic;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Scope, ScopedJoinHandle};
use std::time::Duration;

use calvin_core::{Move, MoveText, Position};
use calvin_search::{
    Experience, Game, Numbers, Report, Score, Search, StopSignal, TranspositionTable, Tunable,
};
use kira_net::Network;

use crate::bench::{bench, per_second};
use crate::command::{Command, GoParameters, PlayedMove};
use crate::{built_in_network, random_network};

/// The sizes of hash table on offer, in megabytes.
const HASH: RangeInclusive<usize> = 1..=4096;
const DEFAULT_HASH: usize = 16;
/// The numbers of best lines on offer.
const LINES: RangeInclusive<usize> = 1..=256;
/// The allowances for delay on offer, in milliseconds.
const OVERHEAD: RangeInclusive<u64> = 0..=5000;
const DEFAULT_OVERHEAD: u64 = 10;

/// The engine's state between commands.
///
/// Commands are carried out on the thread that reads them. Searches run on a
/// thread of their own, so that `stop` and `isready` get through meanwhile.
pub(crate) struct Engine<'scope, 'env, W> {
    scope: &'scope Scope<'scope, 'env>,
    output: &'env Mutex<W>,
    game: Game,
    kira: Arc<Network>,
    table: Arc<TranspositionTable>,
    /// What the searches of this game have learned about moves. Only the
    /// running search holds the lock, and everything else waits for its end.
    experience: Arc<Mutex<Experience>>,
    lines: usize,
    overhead: Duration,
    /// Whether castling is written the way Chess960 needs.
    chess960: bool,
    numbers: Numbers,
    running: Option<Running<'scope>>,
}

/// A search on its own thread.
struct Running<'scope> {
    thread: ScopedJoinHandle<'scope, io::Result<()>>,
    stop: Arc<StopSignal>,
    /// The answer waits for `stop`, however long the search takes.
    infinite: bool,
}

impl<'scope, 'env, W: Write + Send> Engine<'scope, 'env, W> {
    /// An engine at the start of a game.
    pub(crate) fn new(
        scope: &'scope Scope<'scope, 'env>,
        output: &'env Mutex<W>,
    ) -> io::Result<Self> {
        let table = TranspositionTable::new(DEFAULT_HASH).map_err(io::Error::other)?;
        Ok(Self {
            scope,
            output,
            game: Game::new(Position::start()),
            kira: Arc::new(built_in_network()),
            table: Arc::new(table),
            experience: Arc::default(),
            lines: *LINES.start(),
            overhead: Duration::from_millis(DEFAULT_OVERHEAD),
            chess960: false,
            numbers: Numbers::default(),
            running: None,
        })
    }

    /// Carries out one line of input. `Break` means the engine should exit.
    pub(crate) fn handle(&mut self, line: &str) -> io::Result<ControlFlow<()>> {
        match Command::parse(line) {
            Ok(Some(Command::Quit)) => {
                self.stop()?;
                return Ok(ControlFlow::Break(()));
            }
            Ok(Some(command)) => self.execute(command)?,
            Ok(None) => {}
            Err(error) => self.complain(&error.to_string())?,
        }
        Ok(ControlFlow::Continue(()))
    }

    fn execute(&mut self, command: Command) -> io::Result<()> {
        // These two may come during a search. The rest wait for it to end.
        match command {
            Command::IsReady => return say(self.output, "readyok"),
            Command::Stop => return self.stop(),
            _ => self.finish()?,
        }
        match command {
            Command::Uci => say(self.output, &introduction()),
            Command::UciNewGame => {
                self.forget();
                Ok(())
            }
            Command::SetOption { name, value } => self.set_option(&name, &value),
            Command::Position { start, moves } => self.set_position(*start, &moves),
            Command::Go(parameters) => {
                self.go(&parameters);
                Ok(())
            }
            Command::Bench => say(self.output, &bench().to_string()),
            Command::IsReady | Command::Stop | Command::Quit => Ok(()),
        }
    }

    /// Tells a running search to stop, and waits for its answer.
    fn stop(&mut self) -> io::Result<()> {
        if let Some(running) = &self.running {
            running.stop.give();
        }
        self.join()
    }

    /// Waits for a running search to end by itself, unless it never would.
    pub(crate) fn finish(&mut self) -> io::Result<()> {
        if self.running.as_ref().is_some_and(|search| search.infinite) {
            self.stop()
        } else {
            self.join()
        }
    }

    fn join(&mut self) -> io::Result<()> {
        match self.running.take().map(|running| running.thread.join()) {
            None => Ok(()),
            Some(Ok(result)) => result,
            // A bug in the search is not to be hidden.
            Some(Err(panic)) => panic::resume_unwind(panic),
        }
    }

    fn complain(&self, problem: &str) -> io::Result<()> {
        say(self.output, &format!("info string error: {problem}"))
    }

    fn set_option(&mut self, name: &str, value: &str) -> io::Result<()> {
        let refused = || format!("{name} cannot be {value}");
        let problem = match name.to_ascii_lowercase().as_str() {
            "hash" => match in_range(value, &HASH) {
                Some(megabytes) => match TranspositionTable::new(megabytes) {
                    Ok(table) => {
                        self.table = Arc::new(table);
                        None
                    }
                    Err(error) => Some(error.to_string()),
                },
                None => Some(refused()),
            },
            "multipv" => match in_range(value, &LINES) {
                Some(lines) => {
                    self.lines = lines;
                    None
                }
                None => Some(refused()),
            },
            "move overhead" => match in_range(value, &OVERHEAD) {
                Some(milliseconds) => {
                    self.overhead = Duration::from_millis(milliseconds);
                    None
                }
                None => Some(refused()),
            },
            "evalfile" => self.load_network(value).err(),
            "uci_chess960" => match value.to_ascii_lowercase().parse() {
                Ok(chess960) => {
                    self.chess960 = chess960;
                    None
                }
                Err(_) => Some(refused()),
            },
            "threads" => (value != "1").then(refused),
            number if tunables().any(|tunable| tunable.name == number) => match value.parse() {
                Ok(value) if self.numbers.set(number, value) => None,
                _ => Some(refused()),
            },
            _ => Some(format!("no option named {name}")),
        };
        problem.map_or(Ok(()), |problem| self.complain(&problem))
    }

    /// Plays with the network in a file from now on, or with the built-in one
    /// if no file is named. `<random>` means the one of random numbers that
    /// learning started from.
    fn load_network(&mut self, path: &str) -> Result<(), String> {
        let network = if path.is_empty() || path == "<empty>" {
            built_in_network()
        } else if path == "<random>" {
            random_network()
        } else {
            let bytes = fs::read(path).map_err(|error| format!("{path}: {error}"))?;
            Network::from_bytes(&bytes).map_err(|error| format!("{path}: {error}"))?
        };
        self.kira = Arc::new(network);
        // What is remembered are the old network's opinions.
        self.forget();
        Ok(())
    }

    /// Forgets what earlier searches found and learned.
    fn forget(&self) {
        self.table.clear();
        lock(&self.experience).clear();
    }

    /// Moves to a new position, or stays put if any of the moves is illegal.
    fn set_position(&mut self, start: Position, moves: &[PlayedMove]) -> io::Result<()> {
        let mut game = Game::new(start);
        for played in moves {
            let position = game.position();
            let found = match *played {
                PlayedMove::Text(text) => position.find_move(text),
                PlayedMove::Castling(side) => position.find_castling(side),
            };
            let Some(mv) = found else {
                return self.complain(&format!("{played} is illegal in {position}"));
            };
            game.play(mv);
        }
        self.game = game;
        Ok(())
    }

    /// Starts a search. The answer comes from its own thread.
    fn go(&mut self, parameters: &GoParameters) {
        let side = self.game.position().side_to_move();
        let limits = parameters.limits(side, self.overhead, self.lines);
        let infinite = parameters.is_infinite();
        let stop = Arc::new(StopSignal::default());
        let (kira, output, chess960) = (self.kira.clone(), self.output, self.chess960);
        let (numbers, experience) = (self.numbers, self.experience.clone());
        let (game, table, signal) = (self.game.clone(), self.table.clone(), stop.clone());
        let thread = self.scope.spawn(move || {
            let mut result = Ok(());
            let search = Search::new(&*kira, &table, &signal).with_numbers(numbers);
            let outcome = search.run_with(&mut lock(&experience), &game, &limits, |report| {
                if result.is_ok() {
                    result = say(output, &describe(report, game.position(), chess960));
                }
            });
            result?;
            if infinite {
                signal.wait();
            }
            match outcome.best_move() {
                Some(mv) => {
                    let text = move_text(game.position(), mv, chess960);
                    say(output, &format!("bestmove {text}"))
                }
                // The customary answer when the game is already over.
                None => say(output, "bestmove 0000"),
            }
        });
        self.running = Some(Running {
            thread,
            stop,
            infinite,
        });
    }
}

/// Waits for its turn to use something shared. A thread that panicked while it
/// had it is no reason to stop, because its panic is passed on when it is
/// joined.
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sends text to the chess program, at once and in one piece.
fn say(output: &Mutex<impl Write>, text: &str) -> io::Result<()> {
    let mut output = lock(output);
    writeln!(output, "{text}")?;
    output.flush()
}

/// The numbers of the search offered as options: all in a program built for
/// tuning them, otherwise none.
fn tunables() -> impl Iterator<Item = Tunable> {
    let offered = cfg!(feature = "tuning");
    Numbers::list().into_iter().filter(move |_| offered)
}

/// The answer to `uci`.
fn introduction() -> String {
    let mut text = format!(
        "id name Calvin {}
id author {}
option name Hash type spin default {DEFAULT_HASH} min {} max {}
option name Threads type spin default 1 min 1 max 1
option name MultiPV type spin default {} min {} max {}
option name Move Overhead type spin default {DEFAULT_OVERHEAD} min {} max {}
option name EvalFile type string default <empty>
option name UCI_Chess960 type check default false
",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_AUTHORS"),
        HASH.start(),
        HASH.end(),
        LINES.start(),
        LINES.start(),
        LINES.end(),
        OVERHEAD.start(),
        OVERHEAD.end(),
    );
    for Tunable { name, value, range } in tunables() {
        let (low, high) = (range.start(), range.end());
        let option = format!("option name {name} type spin default {value} min {low} max {high}");
        text.push_str(&option);
        text.push('\n');
    }
    text + "uciok"
}

/// An option's value, if it is a number in range.
fn in_range<T: std::str::FromStr + PartialOrd>(
    value: &str,
    range: &RangeInclusive<T>,
) -> Option<T> {
    value.parse().ok().filter(|number| range.contains(number))
}

/// A legal move as the chess program wants it written. With the option off,
/// castling is the king's own move, from where it stands to where it lands.
/// That is how normal chess has it, and Arena wants it in Chess960 too, where
/// it does not set the option (`docs/quirks.md`).
const fn move_text(position: &Position, mv: Move, chess960: bool) -> MoveText {
    if chess960 {
        position.chess960_text(mv)
    } else {
        mv.text()
    }
}

/// What the search has found so far, one line of text for each line of play
/// from `position`.
fn describe(report: &Report<'_>, position: &Position, chess960: bool) -> String {
    let speed = per_second(report.nodes, report.time);
    let time = report.time.as_millis();
    let mut text = String::new();
    for (number, line) in (1..).zip(report.lines) {
        // Writing to a string cannot fail.
        let _ = write!(
            text,
            "{}info depth {} multipv {number} score {} nodes {} nps {speed} time {time} pv",
            if number == 1 { "" } else { "\n" },
            report.depth,
            score_text(line.score),
            report.nodes,
        );
        let mut position = position.clone();
        for &mv in &line.moves {
            let _ = write!(text, " {}", move_text(&position, mv, chess960));
            position.make(mv);
        }
    }
    text
}

/// A score in UCI form. Checkmates are counted in full moves there, and are
/// negative for the player who gets mated.
fn score_text(score: Score) -> String {
    match score.plies_to_mate() {
        Some(plies) if score.value() > 0 => format!("mate {}", plies.div_ceil(2)),
        Some(plies) => format!("mate -{}", plies / 2),
        None => format!("cp {}", score.centipawns()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::CastlingSide;
    use std::io::{BufReader, Read};
    use std::sync::mpsc;

    /// Everything the engine says in answer to some lines of input.
    fn answers(lines: &[&str]) -> String {
        let mut output = Vec::new();
        crate::run(lines.join("\n").as_bytes(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    const MATED: &str = "position fen 7k/8/8/8/8/8/r7/1r5K w - - 0 1";

    #[test]
    fn castling_is_written_as_asked() {
        // The rook can get past its king to give mate only by castling, for
        // which the king stays where it is.
        let position = "position fen 4rkr1/R7/8/8/8/8/4P1PP/6KR w H - 0 1";
        let on = "setoption name UCI_Chess960 value true";
        let off = "setoption name UCI_Chess960 value false";
        for (option, castling) in [(on, "g1h1"), (off, "g1g1")] {
            let text = answers(&[option, position, "go depth 2"]);
            assert!(text.contains(&format!(" pv {castling}")), "{text}");
            assert!(text.contains(&format!("bestmove {castling}")), "{text}");
        }
        for castling in ["g1h1", "O-O", "0-0"] {
            let played = format!("{position} moves {castling}");
            assert!(answers(&[&played, "go depth 1"]).contains("bestmove 0000"));
        }
        let refused = answers(&[&format!("{position} moves O-O-O")]);
        assert!(refused.contains("error: O-O-O is illegal in 4rkr1/"));
        // From the usual squares, it is the option that counts.
        let usual: Position = "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1".parse().unwrap();
        for (side, plain, chess960) in [
            (CastlingSide::King, "e1g1", "e1h1"),
            (CastlingSide::Queen, "e1c1", "e1a1"),
        ] {
            let mv = usual.find_castling(side).unwrap();
            assert_eq!(move_text(&usual, mv, false).to_string(), plain);
            assert_eq!(move_text(&usual, mv, true).to_string(), chess960);
        }
        let refused = answers(&["setoption name UCI_Chess960 value maybe"]);
        assert!(refused.contains("UCI_Chess960 cannot be maybe"));
    }

    #[test]
    fn introduces_itself() {
        let text = answers(&["uci"]);
        assert!(text.starts_with("id name Calvin "));
        assert!(text.contains("\nid author David Moore\n"));
        for option in ["Hash", "Threads", "MultiPV", "Move Overhead"] {
            let line = format!("\noption name {option} type spin default ");
            assert!(text.contains(&line), "{option}");
        }
        assert!(text.ends_with("\nuciok\n"));
    }

    #[test]
    fn finds_checkmate_and_says_so() {
        let text = answers(&[
            "position fen 6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1",
            "go depth 3",
        ]);
        assert!(text.contains(" score mate 1 "), "{text}");
        assert!(text.ends_with(" pv a1a8\nbestmove a1a8\n"), "{text}");
    }

    #[test]
    fn counts_checkmates_in_full_moves() {
        assert_eq!(score_text(-Score::mated_at(1)), "mate 1");
        assert_eq!(score_text(-Score::mated_at(3)), "mate 2");
        assert_eq!(score_text(Score::mated_at(2)), "mate -1");
        let two_pawns = Score::evaluation(2 * i32::from(Score::PAWN));
        assert_eq!(score_text(-two_pawns), "cp -200");
    }

    #[test]
    fn answers_even_when_the_game_is_over() {
        assert_eq!(answers(&[MATED, "go depth 3"]), "bestmove 0000\n");
    }

    #[test]
    fn every_kind_of_limit_ends_the_search() {
        for go in [
            "go nodes 500",
            "go movetime 30",
            "go wtime 300 btime 300 winc 5 binc 5",
            "go wtime 300 btime 300 movestogo 2",
            "go wtime -5 btime -5",
        ] {
            let text = answers(&[go]);
            assert_eq!(text.matches("bestmove ").count(), 1, "{go}: {text}");
            assert!(!text.contains("bestmove 0000"), "{go}");
        }
    }

    /// Input that arrives line by line, as it would from a chess program.
    struct Lines(mpsc::Receiver<&'static str>);

    impl Read for Lines {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let line = self.0.recv().unwrap_or("");
            buffer[..line.len()].copy_from_slice(line.as_bytes());
            Ok(line.len())
        }
    }

    /// Output that a test can wait for.
    struct Sender(mpsc::Sender<String>);

    impl Write for Sender {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let text = String::from_utf8_lossy(bytes).into_owned();
            self.0.send(text).map_err(io::Error::other)?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn listens_while_it_thinks() {
        let (send, input) = mpsc::channel();
        let (output, receive) = mpsc::channel();
        let engine =
            std::thread::spawn(move || crate::run(BufReader::new(Lines(input)), Sender(output)));
        let mut heard = String::new();
        let mut wait_for = |words: &str| {
            while !heard.contains(words) {
                heard.push_str(&receive.recv().unwrap());
            }
            heard.clone()
        };
        send.send("go infinite\n").unwrap();
        wait_for("info depth 2 ");
        send.send("isready\n").unwrap();
        assert!(!wait_for("readyok").contains("bestmove"));
        send.send("stop\n").unwrap();
        wait_for("bestmove ");
        send.send("quit\n").unwrap();
        engine.join().unwrap().unwrap();
    }

    #[test]
    fn endless_searches_wait_for_stop_even_when_there_is_nothing_to_find() {
        let text = answers(&[MATED, "go infinite", "isready", "stop", "stop"]);
        assert_eq!(text, "readyok\nbestmove 0000\n");
        // The end of the input also stops them.
        assert_eq!(answers(&[MATED, "go"]), "bestmove 0000\n");
    }

    #[test]
    fn numbers_are_options_only_when_built_for_tuning() {
        let offered = cfg!(feature = "tuning");
        let listed = answers(&["uci"]);
        for Tunable { name, value, range } in Numbers::list() {
            assert_eq!(listed.contains(&format!("option name {name} ")), offered);
            let set = |value| answers(&[&format!("setoption name {name} value {value}")]);
            assert_eq!(set(value).is_empty(), offered, "{name}");
            assert!(!set(range.end() + 1).is_empty(), "{name}");
        }
        let go = "go depth 8";
        let changed = answers(&["setoption name far_ahead value 200", go]);
        let nodes = |text: &str| {
            text.lines()
                .rev()
                .find_map(|line| Some(line.split_once(" nodes ")?.1.split(' ').next()?.to_owned()))
        };
        assert_eq!(nodes(&changed) != nodes(&answers(&[go])), offered);
    }

    #[test]
    fn options_take_effect() {
        let text = answers(&["setoption name multipv value 3", "go depth 2"]);
        assert!(text.contains("info depth 2 multipv 3 score "), "{text}");
        let quiet = answers(&[
            "setoption name Hash value 2",
            "setoption name Threads value 1",
            "setoption name Move Overhead value 50",
            "ucinewgame",
        ]);
        assert_eq!(quiet, "");
    }

    #[test]
    fn learns_within_a_game_and_forgets_between_games() {
        // How many positions the second search looks at, after `between`.
        let second = |between: &str| {
            let answers = answers(&["go depth 7", between, "go depth 7"]);
            let last = answers.lines().rfind(|line| line.contains(" depth 7 "));
            let words: Vec<&str> = last.unwrap().split(' ').collect();
            let place = words.iter().position(|&word| word == "nodes").unwrap();
            words[place + 1].parse::<u64>().unwrap()
        };
        let fresh = second("ucinewgame");
        assert_eq!(second("setoption name EvalFile value <empty>"), fresh);
        // A new table is empty, so what is left is what was learned.
        assert_ne!(second("setoption name Hash value 16"), fresh);
    }

    #[test]
    fn plays_with_the_network_it_is_given() {
        let path = std::env::temp_dir().join(format!("calvin-{}.kira", std::process::id()));
        fs::write(&path, Network::random(77).to_bytes()).unwrap();
        let load = format!("setoption name EvalFile value {}", path.display());
        let given = answers(&[&load, "go nodes 3000"]);
        let scores = |text: &str| -> Vec<String> {
            let words = text.split(' ').map(str::to_string);
            words.skip_while(|word| word != "score").take(3).collect()
        };
        assert_ne!(scores(&given), scores(&answers(&["go nodes 3000"])));
        // An empty name goes back to the network it began with.
        let back = answers(&[&load, "setoption name EvalFile value", "go nodes 3000"]);
        assert_eq!(scores(&back), scores(&answers(&["go nodes 3000"])));

        fs::write(&path, "rubbish").unwrap();
        assert!(answers(&[&load]).contains("not a Kira network"));
        fs::remove_file(&path).unwrap();
        assert!(answers(&[&load]).starts_with("info string error: "));
    }

    #[test]
    fn mistakes_are_reported_and_change_nothing() {
        for (line, words) in [
            ("position startpos moves e2e5", "e2e5 is illegal"),
            ("position fen junk", "bad position"),
            ("setoption name Style value 16", "no option named Style"),
            ("setoption name Hash value 0", "Hash cannot be 0"),
            ("setoption name MultiPV value x", "MultiPV cannot be x"),
            ("setoption name Threads value 2", "Threads cannot be 2"),
            ("setoption name Move Overhead value -1", "cannot be -1"),
            ("go depth x", "expected a number"),
        ] {
            let text = answers(&[line]);
            assert!(text.starts_with("info string error: "), "{text}");
            assert!(text.contains(words), "{text}");
        }
        // The position from before the mistake is still in place.
        let text = answers(&[MATED, "position startpos moves e2e5", "go depth 1"]);
        assert!(text.ends_with("bestmove 0000\n"));
    }

    #[test]
    fn lost_output_is_an_error() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(crate::run(&b"go depth 1"[..], Broken).is_err());
        assert!(crate::run(&b""[..], Broken).is_ok());
    }
}
