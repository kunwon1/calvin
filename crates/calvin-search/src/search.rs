// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The search itself.
//!
//! Alpha-beta search, run again and again with one more move of depth each
//! time. Where the depth runs out, exchanges are still played out, because
//! stopping in the middle of one would evaluate a position nobody would leave
//! alone.

use std::mem;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use calvin_core::{Move, MoveKind, MoveList, Position, Square, Undo};

use crate::PIECE_VALUES;
use crate::exchange::{exchange, gain, value};
use crate::experience::Experience;
use crate::game::Game;
use crate::limits::{Limits, TimeBudget};
use crate::numbers::Numbers;
use crate::score::{MAX_PLY, Score};
use crate::stop::StopSignal;
use crate::table::{Bound, Entry, TranspositionTable, brief};

/// The deepest a search goes when nothing else ends it.
const MAX_DEPTH: u8 = 100;

/// How far from the last depth's score the next one is looked for before
/// looking everywhere, in the network's units.
const FAR: i32 = 1000;

/// How many plies may be left at most for a position to be passed over.
const FAR_AHEAD_DEPTH: u8 = 6;

/// How many plies may be left at most for hopeless moves to be left out.
const HOPELESS_DEPTH: u8 = 6;

/// The least depth at which a position with no remembered move is searched a
/// ply less deeply.
const UNKNOWN_DEPTH: u8 = 4;

/// How many moves are made after the depth has run out before only captures on
/// one square are followed.
const FREE_CAPTURES: u8 = 6;

/// After how many depths with the same best move it counts as settled.
const MOST_HELD: i32 = 12;

/// The furthest fall of the score that gives a move more time, in the
/// network's units.
const MOST_FALLEN: i32 = 60;

/// The least part of its share of the clock a move gets, in hundredths.
const LEAST_SHARE: i32 = 20;

/// How many positions to look at between glances at the clock.
const NODES_PER_GLANCE: u64 = 1024;

/// The least depth at which passing is tried.
const PASS_DEPTH: u8 = 3;

/// Something that has an opinion on how good a position is.
///
/// It may keep notes on a position, so that after a move it only has to work
/// out what changed. One that has no use for notes can be a plain function.
pub trait Evaluator {
    /// The notes on one position.
    type State;

    /// The notes on a position, worked out from nothing.
    fn start(&self, position: &Position) -> Self::State;

    /// The notes after a move, given those before it. `position` is the one
    /// the move is about to be played in.
    fn play(&self, state: &Self::State, position: &Position, mv: Move) -> Self::State;

    /// How good a position is for the player to move. Higher is better.
    fn evaluate(&self, state: &Self::State, position: &Position) -> i32;
}

impl<F: Fn(&Position) -> i32> Evaluator for F {
    type State = ();

    fn start(&self, _: &Position) {}

    fn play(&self, (): &(), _: &Position, _: Move) {}

    fn evaluate(&self, (): &(), position: &Position) -> i32 {
        self(position)
    }
}

/// A sequence of best moves, and how good it is for the player to move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// How good the line is.
    pub score: Score,
    /// The moves, as far as they are known. Never empty.
    pub moves: Vec<Move>,
}

/// What a search knows after a depth, or after the part of one it had time for.
#[derive(Clone, Debug)]
pub struct Report<'a> {
    /// How many moves by either side were looked ahead.
    pub depth: u8,
    /// How many positions have been looked at so far.
    pub nodes: u64,
    /// How long the search has taken so far.
    pub time: Duration,
    /// The best lines, best first.
    pub lines: &'a [Line],
}

/// What a search found.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The best lines found, best first. Empty only if there are no legal
    /// moves, or if a limit on positions left no room to look at one.
    pub lines: Vec<Line>,
    /// How many positions were looked at.
    pub nodes: u64,
    /// A legal move to fall back on, if there are any.
    fallback: Option<Move>,
}

impl Outcome {
    /// The move to play. `None` only if there are no legal moves.
    #[must_use]
    pub fn best_move(&self) -> Option<Move> {
        let best = self.lines.first().and_then(|line| line.moves.first());
        best.copied().or(self.fallback)
    }
}

/// Everything a search needs besides the position.
#[derive(Debug)]
pub struct Search<'a, E> {
    evaluator: &'a E,
    table: &'a TranspositionTable,
    stop: &'a StopSignal,
    /// Whether moves late in the order may be searched less deeply or not at
    /// all, and positions far ahead near the end of the depth not at all.
    reduces: bool,
    numbers: Numbers,
}

impl<'a, E: Evaluator> Search<'a, E> {
    /// Prepares a search.
    #[must_use]
    pub const fn new(
        evaluator: &'a E,
        table: &'a TranspositionTable,
        stop: &'a StopSignal,
    ) -> Self {
        Self {
            evaluator,
            table,
            stop,
            reduces: true,
            numbers: Numbers::BEST,
        }
    }

    /// The same search, steered by other numbers.
    #[must_use]
    pub const fn with_numbers(self, numbers: Numbers) -> Self {
        Self { numbers, ..self }
    }

    /// The same search, but one that never looks at a move less deeply than
    /// the others or passes over a position that is far ahead: every move gets
    /// the full depth, so a search `n` plies deep finds every checkmate in
    /// `n`. Slower; for tests.
    #[must_use]
    pub const fn without_reductions(self) -> Self {
        Self {
            reduces: false,
            ..self
        }
    }

    /// Searches until a limit is reached or the signal to stop is given.
    ///
    /// Calls `report` after each depth. Without a time limit or a stop signal,
    /// the same game, limits and table contents give the same outcome.
    pub fn run(&self, game: &Game, limits: &Limits, report: impl FnMut(&Report<'_>)) -> Outcome {
        self.run_with(&mut Experience::new(), game, limits, report)
    }

    /// The same, but starting with half of what earlier searches learned about
    /// moves, to which this one adds. The outcome depends on that too.
    pub fn run_with(
        &self,
        experience: &mut Experience,
        game: &Game,
        limits: &Limits,
        mut report: impl FnMut(&Report<'_>),
    ) -> Outcome {
        self.table.start_search();
        let mut worker = Worker::new(self, limits, game);
        experience.fade();
        mem::swap(&mut worker.experience, experience);
        let root_moves = game.position().legal_moves();
        let mut best: Vec<Line> = Vec::new();
        let mut trend = Trend::default();
        if !root_moves.is_empty() {
            for depth in 1..=limits.depth.unwrap_or(MAX_DEPTH).min(MAX_DEPTH) {
                let began = worker.start.elapsed();
                let (lines, complete) = worker.best_lines(depth, &root_moves, &best);
                let time = worker.start.elapsed();
                if complete || lines != best {
                    best = lines;
                    report(&Report {
                        depth,
                        nodes: worker.nodes,
                        time,
                        lines: &best,
                    });
                }
                worker.has_answer = true;
                trend.note(best.first());
                let last = time.saturating_sub(began);
                let next = last.saturating_mul(self.numbers.growth.unsigned_abs()) / 10;
                let share = trend.share(&self.numbers);
                let another = |time: TimeBudget, now| time.allows_another(now, next, share);
                if !complete || worker.is_done(depth, &root_moves, &best, time, another) {
                    break;
                }
            }
        }
        mem::swap(&mut worker.experience, experience);
        Outcome {
            lines: best,
            nodes: worker.nodes,
            fallback: root_moves.first().copied(),
        }
    }
}

/// How the best move and its score have changed from depth to depth.
#[derive(Default)]
struct Trend {
    best: Option<Move>,
    /// How many depths in a row have had that best move, less one.
    held: i32,
    /// The scores of the last depths, the latest first.
    scores: [Option<Score>; 3],
}

impl Trend {
    /// Notes the best line of the next depth.
    fn note(&mut self, line: Option<&Line>) {
        let best = line.and_then(|line| line.moves.first().copied());
        self.held = if best == self.best { self.held + 1 } else { 0 };
        self.best = best;
        let [last, before, _] = self.scores;
        self.scores = [line.map(|line| line.score), last, before];
    }

    /// How much of its share of the clock the move deserves, in hundredths:
    /// more when the best move is new, because thinking on often changes it
    /// again, and more when the score has fallen over the last two depths.
    fn share(&self, numbers: &Numbers) -> u32 {
        let held = self.held.min(MOST_HELD);
        let fallen = match self.scores {
            [Some(now), _, Some(then)] => i32::from(then.value()) - i32::from(now.value()),
            _ => 0,
        };
        let more = fallen.clamp(0, MOST_FALLEN) * numbers.falling / 100;
        let share = numbers.unsettled - numbers.settling * held + more;
        share.max(LEAST_SHARE).unsigned_abs()
    }
}

/// What the evaluator says about a position the search is at.
#[derive(Clone, Copy)]
struct Outlook {
    /// The evaluation, or nothing in check, where it means little.
    evaluation: Option<i32>,
    /// Whether that is better than when the same side was last to move.
    improving: bool,
}

/// The state of a running search.
///
/// Methods that score a position return `None` if they were interrupted.
struct Worker<'a, E: Evaluator> {
    search: &'a Search<'a, E>,
    limits: &'a Limits,
    start: Instant,
    game: Game,
    /// The evaluator's notes on the positions that led here, the current one
    /// last. Kept in a pile so that none has to be copied to come back to it.
    states: Vec<E::State>,
    /// For each ply, the evaluation of the position there, or nothing in check.
    evaluations: Vec<Option<i32>>,
    nodes: u64,
    /// Whether there is a move to play. Until then, time does not count.
    has_answer: bool,
    /// For each ply, the best moves found from there on.
    lines: Vec<Vec<Move>>,
    /// For each ply, the last two quiet moves that ended a search there.
    killers: Vec<[u16; 2]>,
    /// How moves have done so far.
    experience: Experience,
    /// For each ply, a list to put its moves in order in.
    orders: Vec<Vec<Move>>,
    /// Room to sort moves in.
    ranked: Vec<Ranked>,
    /// How deep the current search from the starting position is.
    depth: u8,
}

impl<'a, E: Evaluator> Worker<'a, E> {
    /// A worker that has searched nothing yet.
    fn new(search: &'a Search<'a, E>, limits: &'a Limits, game: &Game) -> Self {
        Self {
            search,
            limits,
            start: Instant::now(),
            game: game.clone(),
            states: vec![search.evaluator.start(game.position())],
            evaluations: vec![None; usize::from(MAX_PLY) + 1],
            nodes: 0,
            has_answer: false,
            lines: vec![Vec::new(); usize::from(MAX_PLY) + 1],
            killers: vec![[0; 2]; usize::from(MAX_PLY) + 1],
            experience: Experience::new(),
            orders: vec![Vec::new(); usize::from(MAX_PLY) + 1],
            ranked: Vec::new(),
            depth: 0,
        }
    }

    /// Whether there is no point in searching deeper, `elapsed` into the
    /// search. `another` says whether the clock allows it.
    fn is_done(
        &self,
        depth: u8,
        root_moves: &[Move],
        best: &[Line],
        elapsed: Duration,
        another: impl FnOnce(TimeBudget, Duration) -> bool,
    ) -> bool {
        // A checkmate within the depth searched cannot be improved on.
        let settled = best.iter().all(|line| {
            let mate = line.score.plies_to_mate();
            mate.is_some_and(|plies| plies <= u16::from(depth))
        });
        let late = self
            .limits
            .time
            .is_some_and(|time| root_moves.len() == 1 || !another(time, elapsed));
        settled || late || self.search.stop.is_given()
    }

    /// The best lines from the starting position at one depth, and whether the
    /// depth was completed.
    ///
    /// If it was not, what was found still counts. The best move so far is
    /// searched first, so a move that beats it does so at the new depth too.
    /// Lines that were not reached are kept as they were.
    fn best_lines(
        &mut self,
        depth: u8,
        root_moves: &[Move],
        previous: &[Line],
    ) -> (Vec<Line>, bool) {
        let mut order: Vec<Move> = previous
            .iter()
            .filter_map(|line| line.moves.first().copied())
            .collect();
        for &mv in root_moves {
            if !order.contains(&mv) {
                order.push(mv);
            }
        }
        self.depth = depth;
        let wanted = self.limits.lines.max(1);
        let mut found: Vec<Line> = Vec::new();
        let mut complete = true;
        while complete && found.len() < wanted && !order.is_empty() {
            let line;
            let expected = previous.first().map(|line| line.score);
            (line, complete) = match expected {
                Some(score) if wanted == 1 && depth >= 5 && score.plies_to_mate().is_none() => {
                    self.best_line_near(score, depth, &mut order)
                }
                _ => self.best_line(depth, &order, -Score::INFINITE, Score::INFINITE),
            };
            if let Some(line) = line {
                order.retain(|mv| line.moves.first() != Some(mv));
                found.push(line);
            }
        }
        // Within one depth, a later line can come out ahead of an earlier one
        // because the table knew more by then.
        found.sort_by_key(|line| -line.score);
        if !complete {
            let is_open = |line: &&Line| line.moves.first().is_some_and(|mv| order.contains(mv));
            found.extend(previous.iter().filter(is_open).cloned());
            found.truncate(wanted);
        }
        (found, complete)
    }

    /// The best line, looked for first only among scores near the expected
    /// one, then ever further from it on the side where it turned out to be
    /// (aspiration windows).
    fn best_line_near(
        &mut self,
        expected: Score,
        depth: u8,
        order: &mut [Move],
    ) -> (Option<Line>, bool) {
        let expected = i32::from(expected.value());
        let near = self.search.numbers.near;
        let (mut below, mut above) = (near, near);
        loop {
            let alpha = if below > FAR {
                -Score::INFINITE
            } else {
                Score::evaluation(expected - below)
            };
            let beta = if above > FAR {
                Score::INFINITE
            } else {
                Score::evaluation(expected + above)
            };
            let (line, complete) = self.best_line(depth, order, alpha, beta);
            match &line {
                _ if !complete => return (line, complete),
                None if alpha > -Score::INFINITE => below *= 4,
                Some(found) if found.score >= beta && beta < Score::INFINITE => {
                    above *= 4;
                    // It is the likely best, so it goes first.
                    if let Some(place) = order.iter().position(|mv| *mv == found.moves[0]) {
                        order[..=place].rotate_right(1);
                    }
                }
                _ => return (line, complete),
            }
        }
    }

    /// The best line that starts with one of the given moves, as far as there
    /// was time to find one, and whether every move was tried.
    ///
    /// Only a score above `alpha` counts, and one of `beta` or more ends the
    /// search for a better one. As in `node`, moves after the first are first
    /// only asked whether they beat the best so far.
    fn best_line(
        &mut self,
        depth: u8,
        moves: &[Move],
        mut alpha: Score,
        beta: Score,
    ) -> (Option<Line>, bool) {
        let mut best: Option<Line> = None;
        if self.count_node().is_none() {
            return (best, false);
        }
        self.look_out(0);
        for (tried, &mv) in moves.iter().enumerate() {
            let mut score = None;
            if tried > 0 {
                score = self.try_move(mv, depth - 1, 0, alpha, alpha.just_above());
                match score {
                    None => return (best, false),
                    Some(probe) if probe <= alpha => continue,
                    Some(_) => {}
                }
            }
            if score.is_none_or(|probe| probe < beta) {
                score = self.try_move(mv, depth - 1, 0, alpha, beta);
            }
            let Some(score) = score else {
                return (best, false);
            };
            if score > alpha {
                alpha = score;
                self.extend_line(mv, 0);
                let moves = self.lines[0].clone();
                best = Some(Line { score, moves });
                if score >= beta {
                    break;
                }
            }
        }
        (best, true)
    }

    /// The score of playing `mv` at `ply`, for the player who plays it.
    fn try_move(
        &mut self,
        mv: Move,
        depth: u8,
        ply: u8,
        alpha: Score,
        beta: Score,
    ) -> Option<Score> {
        let undo = self.play(mv);
        let reply = self.node(depth, ply + 1, -beta, -alpha);
        self.take_back(mv, undo);
        reply.map(|score| -score)
    }

    /// Plays a move. Returns what is needed to take it back.
    fn play(&mut self, mv: Move) -> Undo {
        let evaluator = self.search.evaluator;
        let state = evaluator.play(self.state(), self.game.position(), mv);
        self.states.push(state);
        self.game.play(mv)
    }

    fn take_back(&mut self, mv: Move, undo: Undo) {
        self.game.take_back(mv, undo);
        self.states.pop();
    }

    /// The evaluator's notes on the current position.
    fn state(&self) -> &E::State {
        &self.states[self.states.len() - 1]
    }

    /// Evaluates the current position, notes that for `ply`, and compares it
    /// with the last time the same side was to move and not in check, two
    /// plies back or four.
    fn look_out(&mut self, ply: u8) -> Outlook {
        let position = self.game.position();
        let evaluation =
            (!position.in_check()).then(|| self.search.evaluator.evaluate(self.state(), position));
        let ply = usize::from(ply);
        self.evaluations[ply] = evaluation;
        let before = [2, 4]
            .into_iter()
            .filter_map(|back| ply.checked_sub(back))
            .find_map(|ply| self.evaluations[ply]);
        let improving = evaluation.zip(before).is_some_and(|(now, then)| now > then);
        Outlook {
            evaluation,
            improving,
        }
    }

    /// The score of the current position.
    ///
    /// The answer is exact between `alpha` and `beta`. At or below `alpha` it
    /// means "no better than this", at or above `beta` "no worse than this":
    /// in both cases the players would avoid this position, so nobody needs
    /// to know more.
    fn node(&mut self, depth: u8, ply: u8, alpha: Score, beta: Score) -> Option<Score> {
        self.node_without(None, depth, ply, alpha, beta)
    }

    /// The same as if the move `without` were not allowed. As that is another
    /// question, the table is neither asked nor told.
    fn node_without(
        &mut self,
        without: Option<u16>,
        depth: u8,
        ply: u8,
        mut alpha: Score,
        beta: Score,
    ) -> Option<Score> {
        // In check there are few moves and the danger is real: look one move
        // further.
        let all = without.is_none();
        let further = all && self.game.position().in_check() && ply < MAX_PLY / 2;
        let depth = depth.saturating_add(u8::from(further));
        if depth == 0 || ply >= MAX_PLY {
            return self.settle(ply, alpha, beta, None);
        }
        self.count_node()?;
        self.lines[usize::from(ply)].clear();
        if self.game.is_draw(ply) {
            return Some(Score::DRAW);
        }

        let key = self.game.memory_key(ply);
        let known = self.search.table.find(key).filter(|_| all);
        let deep = known.filter(|entry| entry.depth >= depth);
        if let Some(score) = deep.and_then(|entry| entry.decides(ply, alpha, beta)) {
            return Some(score);
        }
        // Without a remembered move the order is poor and the search slow, so
        // look less far; the next, deeper search will have a move to start
        // from (internal iterative reduction).
        let remembered = known.map_or(0, |entry| entry.best);
        let unknown = all && remembered == 0 && depth >= UNKNOWN_DEPTH;
        let depth = depth - u8::from(self.search.reduces && unknown);

        let outlook = self.look_out(ply);
        if all
            && beta <= alpha.just_above()
            && let Some(score) = self.far_ahead(depth, beta, outlook)
        {
            return Some(score);
        }
        let moves = self.game.position().legal_moves();
        if moves.is_empty() {
            return Some(self.score_without_moves(ply));
        }
        if all && let Some(score) = self.after_passing(depth, ply, beta, outlook) {
            return Some(score);
        }
        let more = match self.standing(known, &moves, depth, ply, beta)? {
            ControlFlow::Continue(more) => more,
            ControlFlow::Break(score) => return Some(score),
        };
        let mut best = -Score::INFINITE;
        let mut best_move = 0;
        let mut bound = Bound::Upper;
        let mut ordered = self.first_to_try(&moves, remembered, ply);
        let killers = self.killers[usize::from(ply)];
        let main_line = beta > alpha.just_above();
        let worth_trying = self.moves_worth_trying(depth, alpha, beta, outlook);
        // Moves left out are swapped behind those asked, `asked` in number.
        let mut asked = 0;
        for tried in 0..moves.len() {
            if tried == ordered.len() {
                // The remembered move was not enough.
                self.orders[usize::from(ply)] = ordered;
                ordered = self.ordered(&moves, remembered, ply, true);
            }
            let mv = ordered[tried];
            if without == Some(brief(mv)) {
                continue;
            }
            let ordinary = !is_forcing(mv) && !killers.contains(&brief(mv));
            if worth_trying < usize::MAX
                && !best.is_lost()
                && (ordinary && tried >= worth_trying || self.loses_too_much(mv, depth))
                && !self.gives_check(mv)
            {
                continue;
            }
            ordered.swap(asked, tried);
            asked += 1;
            // The first move is searched in full. The others are first only
            // asked whether they beat it, which is quicker; one that does is
            // searched again in full.
            let score = if tried == 0 {
                self.try_move(mv, depth - 1 + more, ply, alpha, beta)?
            } else {
                let less = if ordinary && outlook.evaluation.is_some() {
                    self.reduction(mv, depth, tried, main_line, outlook.improving)
                } else {
                    0
                };
                self.ask(mv, depth - 1, ply, alpha, beta, less)?
            };
            if score > best {
                best = score;
                best_move = brief(mv);
            }
            if score >= beta {
                bound = Bound::Lower;
                self.learn(mv, &ordered[..asked - 1], depth, ply);
                break;
            }
            if score > alpha {
                alpha = score;
                bound = Bound::Exact;
                self.extend_line(mv, ply);
            }
        }
        let left_out = bound != Bound::Lower && asked < moves.len();
        self.orders[usize::from(ply)] = ordered;
        if left_out {
            // All that is known of the moves left out is that they were not
            // expected to beat `alpha`.
            best = best.max(alpha);
        }
        if all {
            let entry = Entry::new(best_move, best, ply, depth, bound);
            self.search.table.store(key, entry);
        }
        Some(best)
    }

    /// How many plies deeper to look at the remembered move, or a score that
    /// makes looking further needless.
    ///
    /// A shallower search without it tells. If everything else stays well
    /// below the remembered score, the game hangs on this one move, which
    /// deserves a deeper look (singular extension). If instead another move
    /// reaches even `beta`, there are at least two that do, and the position
    /// needs no search (multi-cut).
    fn standing(
        &mut self,
        known: Option<Entry>,
        moves: &MoveList,
        depth: u8,
        ply: u8,
        beta: Score,
    ) -> Option<ControlFlow<Score, u8>> {
        let Some(entry) = known.filter(|entry| {
            self.search.reduces
                && i32::from(depth) >= self.search.numbers.standing_depth
                && ply < self.depth.saturating_mul(2).min(MAX_PLY / 2)
                && entry.bound != Bound::Upper
                && entry.depth + 3 >= depth
                && entry.score.plies_to_mate().is_none()
                && moves.iter().any(|&mv| brief(mv) == entry.best)
        }) else {
            return Some(ControlFlow::Continue(0));
        };
        let margin = self.search.numbers.stands_out * i32::from(depth) / 16;
        let target = Score::evaluation(i32::from(entry.score.value()) - margin);
        let others = self.node_without(
            Some(entry.best),
            (depth - 1) / 2,
            ply,
            target.just_below(),
            target,
        )?;
        self.lines[usize::from(ply)].clear();
        Some(if others >= target && target >= beta {
            ControlFlow::Break(target)
        } else {
            ControlFlow::Continue(u8::from(others < target))
        })
    }

    /// The score of the current position once exchanges have been played out.
    ///
    /// The player to move may capture or promote, or leave things as they are
    /// and take the evaluation. In check there is no leaving things as they
    /// are, so every move is tried.
    ///
    /// Captures that lose material are left out, or positions where many
    /// pieces face each other would take millions of positions. Even trades
    /// alone can do that when there are many queens. So after
    /// [`FREE_CAPTURES`] moves, only captures on the square where the last
    /// move landed are tried. Stalemate is not noticed here. `last` is that square, and how many moves there
    /// have been since the depth ran out.
    fn settle(
        &mut self,
        ply: u8,
        mut alpha: Score,
        beta: Score,
        last: Option<(Square, u8)>,
    ) -> Option<Score> {
        self.count_node()?;
        self.lines[usize::from(ply)].clear();
        if self.game.is_draw(ply) {
            return Some(Score::DRAW);
        }
        let position = self.game.position();
        let evaluate = || Score::evaluation(self.search.evaluator.evaluate(self.state(), position));
        if ply >= MAX_PLY {
            return Some(evaluate());
        }
        // Where only some captures are followed, the score is no use to others.
        let moves_made = last.map_or(0, |(_, count)| count);
        let only = last.filter(|_| moves_made >= FREE_CAPTURES);
        let key = self.game.memory_key(ply);
        let known = self.search.table.find(key).filter(|_| only.is_none());
        if let Some(score) = known.and_then(|entry| entry.decides(ply, alpha, beta)) {
            return Some(score);
        }
        let in_check = position.in_check();
        let mut best = if in_check {
            -Score::INFINITE
        } else {
            evaluate()
        };
        if best >= beta {
            return Some(best);
        }
        let moves = if in_check {
            position.legal_moves()
        } else {
            position.legal_captures()
        };
        if in_check && moves.is_empty() {
            return Some(Score::mated_at(ply));
        }
        let mut best_move = known.map_or(0, |entry| entry.best);
        let mut bound = Bound::Upper;
        if best > alpha {
            alpha = best;
            bound = Bound::Exact;
        }
        let ordered = self.ordered(&moves, best_move, ply, in_check);
        for &mv in &ordered {
            if !in_check && only.is_some_and(|(square, _)| square != mv.to()) {
                continue;
            }
            let undo = self.play(mv);
            let next = Some((mv.to(), moves_made.saturating_add(1)));
            let reply = self.settle(ply + 1, -beta, -alpha, next);
            self.take_back(mv, undo);
            let score = -reply?;
            best = best.max(score);
            if score > alpha {
                best_move = brief(mv);
            }
            if score >= beta {
                bound = Bound::Lower;
                break;
            }
            if score > alpha {
                alpha = score;
                bound = Bound::Exact;
                self.extend_line(mv, ply);
            }
        }
        self.orders[usize::from(ply)] = ordered;
        if only.is_none() {
            let entry = Entry::new(best_move, best, ply, 0, bound);
            self.search.table.store(key, entry);
        }
        Some(best)
    }

    /// The score of playing a move that is not expected to beat `alpha`: at
    /// first it is only asked whether it does, `less` plies less deeply. One
    /// that surprises is asked again at full depth, and then searched in full.
    fn ask(
        &mut self,
        mv: Move,
        depth: u8,
        ply: u8,
        alpha: Score,
        beta: Score,
        less: u8,
    ) -> Option<Score> {
        let mut probe = self.try_move(mv, depth - less, ply, alpha, alpha.just_above())?;
        if less > 0 && probe > alpha {
            probe = self.try_move(mv, depth, ply, alpha, alpha.just_above())?;
        }
        if probe > alpha && probe < beta {
            self.try_move(mv, depth, ply, alpha, beta)
        } else {
            Some(probe)
        }
    }

    /// How many plies less deeply an ordinary quiet move is asked first: some
    /// if it is late in the order, as those rarely turn out best.
    fn reduction(
        &mut self,
        mv: Move,
        depth: u8,
        tried: usize,
        main_line: bool,
        improving: bool,
    ) -> u8 {
        let late = self.search.reduces && depth >= 3 && tried >= 3;
        if late && !self.gives_check(mv) {
            plies_less(&self.search.numbers, depth, tried, main_line, improving)
        } else {
            0
        }
    }

    /// Whether a move puts the other king in check.
    fn gives_check(&mut self, mv: Move) -> bool {
        let undo = self.game.play(mv);
        let check = self.game.position().in_check();
        self.game.take_back(mv, undo);
        check
    }

    /// A score of at least `beta` if the evaluation is so far above it that
    /// the few moves left are unlikely to bring it down (reverse futility
    /// pruning). Not asked in check, nor when a checkmate is at stake.
    ///
    /// Only for windows one point wide, so that the main line is always
    /// searched in full. A side that is improving needs a little less.
    fn far_ahead(&self, depth: u8, beta: Score, outlook: Outlook) -> Option<Score> {
        if !self.search.reduces || depth > FAR_AHEAD_DEPTH || beta.plies_to_mate().is_some() {
            return None;
        }
        let evaluation = outlook.evaluation?;
        let numbers = &self.search.numbers;
        let less = if outlook.improving {
            numbers.better_ahead
        } else {
            0
        };
        let margin = (numbers.far_ahead * i32::from(depth) - less).max(0);
        let sure = Score::evaluation(evaluation - margin);
        (sure >= beta).then_some(sure)
    }

    /// The place in the order from which quiet moves are left out near the end
    /// of the depth: early if there are few plies left (late move pruning), at
    /// once if the evaluation is so far below `alpha` that a quiet move is
    /// unlikely to make up for it (futility pruning). Earlier, too, if the
    /// position is not improving.
    ///
    /// None is left out in check, in the main line, or when a checkmate is at
    /// stake.
    fn moves_worth_trying(&self, depth: u8, alpha: Score, beta: Score, outlook: Outlook) -> usize {
        if !self.search.reduces
            || depth > HOPELESS_DEPTH
            || beta > alpha.just_above()
            || alpha.plies_to_mate().is_some()
        {
            return usize::MAX;
        }
        let Some(evaluation) = outlook.evaluation else {
            return usize::MAX;
        };
        let numbers = &self.search.numbers;
        let depth = i32::from(depth);
        let hope = Score::evaluation(evaluation + numbers.far_behind * (depth + 1));
        if hope <= alpha {
            return 0;
        }
        let share = if outlook.improving {
            100
        } else {
            numbers.worse_moves
        };
        usize::try_from((numbers.late_moves + depth * depth) * share / 100).unwrap_or(0)
    }

    /// Whether a move gives away more material than the plies left are likely
    /// to win back: a share of a pawn for each of them, a smaller one if it
    /// takes nothing (pruning by exchange evaluation).
    fn loses_too_much(&self, mv: Move, depth: u8) -> bool {
        let position = self.game.position();
        let pawns = i32::from(PIECE_VALUES[0]) * i32::from(depth);
        let numbers = &self.search.numbers;
        let share = if is_forcing(mv) {
            numbers.capture_loss
        } else {
            numbers.quiet_loss
        };
        let allowed = pawns * share / 100;
        // No move loses more than the piece that makes it.
        let risked = position.piece_on(mv.from()).map_or(0, |p| value(p.kind));
        risked - gain(position, mv) > allowed && exchange(position, mv) < -allowed
    }

    /// A score of at least `beta` if passing the turn is already that good.
    ///
    /// If the other side, given two moves in a row, still cannot bring the
    /// score below `beta`, a real move would do at least as well, so the
    /// position needs no full search. A shallower search answers the
    /// question. It is wrong where every move makes things worse
    /// (zugzwang), which happens mostly when only kings and pawns are left,
    /// so it is not asked then, nor in check, nor near the root. Nor is it
    /// asked right after a pass: two in a row only lead back to where they
    /// began. And only a side whose evaluation is at `beta` already is likely
    /// to pass this, so the others save the search.
    fn after_passing(
        &mut self,
        depth: u8,
        ply: u8,
        beta: Score,
        outlook: Outlook,
    ) -> Option<Score> {
        // A side that is not there yet will hardly get there by passing.
        if Score::evaluation(outlook.evaluation?) < beta {
            return None;
        }
        let position = self.game.position();
        if depth < PASS_DEPTH
            || ply == 0
            || self.game.was_passed()
            || beta.plies_to_mate().is_some()
        {
            return None;
        }
        let side = position.side_to_move();
        let pieces = position.pieces_of(side)
            & !position.pieces(side, calvin_core::PieceKind::Pawn)
            & !position.pieces(side, calvin_core::PieceKind::King);
        if pieces.is_empty() {
            return None;
        }
        let undo = self.game.pass();
        let reply = self.node(
            depth_after_passing(depth),
            ply + 1,
            -beta,
            -beta.just_below(),
        );
        self.game.unpass(undo);
        let score = -reply?;
        // A checkmate found after a pass is not proven, so it is not claimed.
        (score >= beta).then_some(if score.plies_to_mate().is_some() {
            beta
        } else {
            score
        })
    }

    /// Where a quiet move of the side to move is counted in the history.
    fn history_index(&self, mv: Move) -> usize {
        let side = usize::from(self.game.position().side_to_move() == calvin_core::Colour::Black);
        side * 4096 + usize::from(brief(mv) & 0x0fff)
    }

    /// Learns from a move that ended a search `depth` deep at `ply`, after
    /// others were tried in vain.
    fn learn(&mut self, mv: Move, tried: &[Move], depth: u8, ply: u8) {
        if is_forcing(mv) {
            self.remember_capture(mv, depth);
        } else {
            self.remember_quiet(mv, depth, ply);
            self.hold_against(tried, depth);
        }
    }

    /// Remembers a quiet move that ended a search `depth` deep at `ply`.
    fn remember_quiet(&mut self, mv: Move, depth: u8, ply: u8) {
        let killers = &mut self.killers[usize::from(ply)];
        if killers[0] != brief(mv) {
            killers[1] = killers[0];
            killers[0] = brief(mv);
        }
        let index = self.history_index(mv);
        let lesson = self.lesson(depth);
        adjust(&mut self.experience.history[index], lesson);
    }

    /// How much a search of some depth says about a quiet move.
    fn lesson(&self, depth: u8) -> i32 {
        let depth = i32::from(depth);
        (self.search.numbers.lesson * depth * depth).min(MOST_HISTORY / 8)
    }

    /// Notes that quiet moves were tried in vain before the one that ended the
    /// search.
    fn hold_against(&mut self, tried: &[Move], depth: u8) {
        let lesson = self.lesson(depth);
        for &mv in tried.iter().filter(|&&mv| !is_forcing(mv)) {
            let index = self.history_index(mv);
            adjust(&mut self.experience.history[index], -lesson);
        }
    }

    /// Where the experience counts a move that captures or promotes. A
    /// promotion that takes nothing counts as one that takes a pawn.
    fn capture_index(&self, mv: Move) -> usize {
        let position = self.game.position();
        let kind = |square| position.piece_on(square).map(|piece| piece.kind as usize);
        let taken = kind(mv.to()).unwrap_or(0);
        (kind(mv.from()).unwrap_or(0) * 64 + mv.to() as usize) * 6 + taken
    }

    /// Notes that a capture or promotion ended a search.
    fn remember_capture(&mut self, mv: Move, depth: u8) {
        let index = self.capture_index(mv);
        remember(&mut self.experience.captures, index, depth);
    }

    /// Only the remembered move, or all in order if it is not among `moves`.
    ///
    /// It often ends the search by itself, and then putting the others in
    /// order would be wasted. If not, `ordered` lists it first again, and the
    /// others by what its search has taught.
    ///
    /// The list is to be given back as that of `ordered` is.
    fn first_to_try(&mut self, moves: &MoveList, remembered: u16, ply: u8) -> Vec<Move> {
        let Some(&first) = moves.iter().find(|&&mv| brief(mv) == remembered) else {
            return self.ordered(moves, remembered, ply, true);
        };
        let mut order = mem::take(&mut self.orders[usize::from(ply)]);
        order.clear();
        order.push(first);
        order
    }

    /// The moves in the order to try them:
    ///
    /// 1. the one remembered as best;
    /// 2. captures and promotions that do not lose material, those that win
    ///    the most valuable piece first, and among equals those that ended
    ///    searches most often;
    /// 3. the quiet moves that ended searches at this ply lately;
    /// 4. captures and promotions that lose material, in the same order;
    /// 5. the other quiet moves, those that ended searches most often first.
    ///
    /// Without `all`, only the captures and promotions that do not lose
    /// material are listed.
    ///
    /// The list is one used before, so that no memory has to be found for it.
    /// Give it back to `orders` when done.
    fn ordered(&mut self, moves: &MoveList, remembered: u16, ply: u8, all: bool) -> Vec<Move> {
        let ply = usize::from(ply);
        let mut order = mem::take(&mut self.orders[ply]);
        let mut ranked = mem::take(&mut self.ranked);
        order.clear();
        ranked.clear();
        for (place, &mv) in (0..).zip(moves.iter()) {
            let brief = brief(mv);
            let position = self.game.position();
            if !all && (!is_forcing(mv) || loses_material(position, mv)) {
                continue;
            }
            let turn = if brief == remembered {
                turn(Stage::Remembered, 0, 0, place)
            } else if is_forcing(mv) {
                let stage = if all && loses_material(position, mv) {
                    Stage::LosingCapture
                } else {
                    Stage::Capture
                };
                let count = self.experience.captures[self.capture_index(mv)];
                turn(stage, gain(position, mv), count, place)
            } else if brief == self.killers[ply][0] {
                turn(Stage::Killer, 1, 0, place)
            } else if brief == self.killers[ply][1] {
                turn(Stage::Killer, 0, 0, place)
            } else {
                {
                    let count = self.experience.history[self.history_index(mv)];
                    turn(Stage::Quiet, 0, MOST_HISTORY + count, place)
                }
            };
            ranked.push((turn, mv));
        }
        ranked.sort_unstable_by_key(|&(turn, _)| turn);
        order.extend(ranked.iter().map(|&(_, mv)| mv));
        self.ranked = ranked;
        order
    }

    /// Checkmate or stalemate.
    fn score_without_moves(&self, ply: u8) -> Score {
        if self.game.position().in_check() {
            Score::mated_at(ply)
        } else {
            Score::DRAW
        }
    }

    /// Records that the best line at `ply` is `mv` and then the best line of
    /// the next ply.
    fn extend_line(&mut self, mv: Move, ply: u8) {
        let ply = usize::from(ply);
        let mut line = mem::take(&mut self.lines[ply]);
        line.clear();
        line.push(mv);
        line.extend(self.lines.get(ply + 1).into_iter().flatten());
        self.lines[ply] = line;
    }

    /// Counts a position, or returns `None` if it is time to stop.
    fn count_node(&mut self) -> Option<()> {
        if self.limits.nodes.is_some_and(|most| self.nodes >= most) {
            return None;
        }
        if self.has_answer && self.nodes.is_multiple_of(NODES_PER_GLANCE) {
            let time = self.limits.time;
            let out_of_time = time.is_some_and(|time| self.start.elapsed() >= time.limit);
            if out_of_time || self.search.stop.is_given() {
                return None;
            }
        }
        self.nodes += 1;
        Some(())
    }
}

/// How deep to look after a pass: three plies less than otherwise, and one
/// more for every four plies of depth, as a deep search has more to save and
/// still looks far enough.
const fn depth_after_passing(depth: u8) -> u8 {
    depth.saturating_sub(PASS_DEPTH + depth / 4)
}

/// How many plies less deeply to look at a late move first: more the deeper
/// the search and the later the move, growing with the logarithm of each, and
/// one less in the main line. More, too, if the position is not improving. At
/// least one ply is always left.
fn plies_less(numbers: &Numbers, depth: u8, tried: usize, main_line: bool, improving: bool) -> u8 {
    let place = u32::try_from(tried).unwrap_or(u32::MAX - 1) + 1;
    // In 256ths of a ply.
    let both = doublings(u32::from(depth)) * doublings(place);
    let growth = i32::try_from(both).unwrap_or(0) * numbers.late_growth / 1000;
    let worse = if improving { 0 } else { numbers.worse_less };
    let less = u8::try_from((numbers.late_less + growth + worse) / 256).unwrap_or(u8::MAX);
    less.saturating_sub(u8::from(main_line))
        .min(depth.saturating_sub(2))
}

/// How often 1 must be doubled to reach a number, in sixteenths: the logarithm
/// to base 2, with straight lines between the powers of 2. Whole numbers only,
/// so that every computer searches the same.
const fn doublings(number: u32) -> u32 {
    let number = if number == 0 { 1 } else { number };
    let whole = number.ilog2();
    let part = if whole < 4 {
        number << (4 - whole)
    } else {
        number >> (whole - 4)
    };
    whole * 16 + part - 16
}

/// The furthest a quiet move's history goes, either way.
const MOST_HISTORY: i32 = 1 << 14;

/// Moves a count up or down, less the further it already is that way, so it
/// never passes `MOST_HISTORY` and old experience fades.
const fn adjust(count: &mut i32, by: i32) {
    *count += by - *count * by.abs() / MOST_HISTORY;
}

/// Counts a move that ended a search `depth` deep.
fn remember(counts: &mut [i32], index: usize, depth: u8) {
    counts[index] += i32::from(depth) * i32::from(depth);
    // Older experience counts for less as new comes in.
    if counts[index] > 1 << 20 {
        for count in counts {
            *count /= 2;
        }
    }
}

/// The parts of the order moves are tried in, first to last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Remembered,
    Capture,
    Killer,
    LosingCapture,
    Quiet,
}

/// A move and its turn: lower comes sooner.
type Ranked = (u64, Move);

/// The turn of a move. The stage decides; then the higher `first`, then the
/// higher `second`, then the earlier place among the moves. One number,
/// because this is sorted at every position.
fn turn(stage: Stage, first: i32, second: i32, place: u8) -> u64 {
    let first = u16::try_from(first).unwrap_or(u16::MAX);
    let second = u32::try_from(second).unwrap_or(0);
    let rank = u64::from(first) << 24 | u64::from(second);
    (stage as u64) << 48 | (!rank & 0xff_ffff_ffff) << 8 | u64::from(place)
}

/// Whether a capture or promotion loses material in the end.
fn loses_material(position: &Position, mv: Move) -> bool {
    // Taking something worth no less than the piece that takes it cannot.
    let risked = position.piece_on(mv.from()).map_or(0, |p| value(p.kind));
    let safe = !matches!(mv.kind(), MoveKind::Promotion(_)) && gain(position, mv) >= risked;
    !safe && exchange(position, mv) < 0
}

/// Whether a move changes which pieces are on the board.
const fn is_forcing(mv: Move) -> bool {
    matches!(
        mv.kind(),
        MoveKind::Capture | MoveKind::EnPassant | MoveKind::Promotion(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Reverse;

    /// An evaluator with opinions that mean nothing but never change.
    fn arbitrary(position: &Position) -> i32 {
        let [low, high, ..] = position.key().value().to_le_bytes();
        i32::from(i16::from_le_bytes([low, high])) / 64
    }

    fn search(text: &str, limits: &Limits) -> Outcome {
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let game = Game::new(text.parse().unwrap());
        Search::new(&arbitrary, &table, &stop).run(&game, limits, |_| {})
    }

    const MIDDLEGAME: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    /// Runs a question past a worker that has searched nothing yet, and that
    /// leaves nothing out.
    fn ask<T>(text: &str, question: impl FnOnce(&mut Worker<'_, fn(&Position) -> i32>) -> T) -> T {
        let table = TranspositionTable::new(0).unwrap();
        let stop = StopSignal::default();
        let evaluator: fn(&Position) -> i32 = arbitrary;
        let search = Search::new(&evaluator, &table, &stop).without_reductions();
        let limits = Limits::default();
        let game = Game::new(text.parse().unwrap());
        question(&mut Worker::new(&search, &limits, &game))
    }

    fn find(position: &Position, text: &str) -> Move {
        position.find_move(text.parse().unwrap()).unwrap()
    }

    #[test]
    fn every_move_is_tried_once_in_order() {
        ask(MIDDLEGAME, |worker| {
            let position = worker.game.position().clone();
            let moves = position.legal_moves();
            // The bishop takes a bishop, protected by a pawn: an even trade.
            // The knight takes a pawn, and so does the queen, at a loss.
            let remembered = find(&position, "e1g1");
            let (second, killer) = (find(&position, "a2a3"), find(&position, "b2b3"));
            let often = find(&position, "g2g4");
            for _ in 0..3 {
                worker.remember_quiet(often, 4, 0);
            }
            worker.remember_quiet(second, 1, 3);
            worker.remember_quiet(killer, 1, 3);
            worker.remember_quiet(killer, 1, 3);
            let ordered = worker.ordered(&moves, brief(remembered), 3, true);
            assert_eq!(ordered.len(), moves.len());
            assert!(moves.iter().all(|mv| ordered.contains(mv)));

            let stage = |mv: &Move| {
                if *mv == remembered {
                    Stage::Remembered
                } else if is_forcing(*mv) && loses_material(&position, *mv) {
                    Stage::LosingCapture
                } else if is_forcing(*mv) {
                    Stage::Capture
                } else if [killer, second].contains(mv) {
                    Stage::Killer
                } else {
                    Stage::Quiet
                }
            };
            assert!(ordered.is_sorted_by_key(stage));
            let part = |wanted: Stage| -> Vec<Move> {
                let ordered = ordered.iter().copied();
                ordered.filter(|mv| stage(mv) == wanted).collect()
            };
            for captures in [part(Stage::Capture), part(Stage::LosingCapture)] {
                assert!(captures.len() > 1);
                assert!(captures.is_sorted_by_key(|mv| Reverse(gain(&position, *mv))));
            }
            assert_eq!(part(Stage::Killer), [killer, second]);
            assert_eq!(part(Stage::Quiet)[0], often);

            let safe = worker.ordered(&moves, 0, 3, false);
            assert_eq!(safe, part(Stage::Capture));
        });
    }

    #[test]
    fn the_others_are_put_in_order_only_after_the_remembered_move() {
        ask(MIDDLEGAME, |worker| {
            let position = worker.game.position().clone();
            let moves = position.legal_moves();
            let remembered = brief(find(&position, "e1g1"));
            let first = worker.first_to_try(&moves, remembered, 3);
            assert_eq!(first, [find(&position, "e1g1")]);
            assert_eq!(worker.ordered(&moves, remembered, 3, true)[0], first[0]);
            // Nothing remembered, or a move from another position.
            for unknown in [0, brief(find(&Position::start(), "e2e4"))] {
                let all = worker.first_to_try(&moves, unknown, 3);
                assert_eq!(all, worker.ordered(&moves, unknown, 3, true));
                assert_eq!(all.len(), moves.len());
            }
        });
    }

    #[test]
    fn a_remembered_move_that_disappoints_hides_no_other() {
        // The queen can be taken, but a quiet move is remembered.
        let text = "4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1";
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let search = Search::new(&material, &table, &stop);
        let limits = Limits::default();
        let game = Game::new(text.parse().unwrap());
        let mut worker = Worker::new(&search, &limits, &game);
        let key = worker.game.memory_key(1);
        let entry = Entry {
            best: brief(find(game.position(), "e1f2")),
            score: Score::DRAW,
            depth: 1,
            bound: Bound::Upper,
        };
        table.store(key, entry);
        worker.node(3, 1, -Score::INFINITE, Score::INFINITE);
        let takes = brief(find(game.position(), "e4d5"));
        assert_eq!(table.find(key).unwrap().best, takes);
    }

    #[test]
    fn captures_that_ended_searches_come_first_among_equals() {
        // Either rook can take a free pawn.
        ask("4k3/8/8/p6p/8/8/8/R3K2R w - - 0 1", |worker| {
            let moves = worker.game.position().legal_moves();
            let one = find(worker.game.position(), "a1a5");
            let other = find(worker.game.position(), "h1h5");
            for (ended, waits) in [(one, other), (other, one)] {
                worker.remember_capture(ended, 5);
                worker.remember_capture(ended, 5);
                assert_eq!(worker.ordered(&moves, 0, 0, false), [ended, waits]);
                worker.remember_capture(waits, 5);
            }
        });
    }

    /// Counts pieces by their values.
    fn material(position: &Position) -> i32 {
        let worth = |side| -> i32 {
            let kinds = calvin_core::PieceKind::ALL.into_iter();
            let each = kinds.map(|kind| (value(kind), position.pieces(side, kind)));
            each.map(|(value, pieces)| value * i32::try_from(pieces.count()).unwrap())
                .sum()
        };
        let side = position.side_to_move();
        worth(side) - worth(side.opponent())
    }

    /// What a search without any depth says, as more than the material there
    /// is, and how many positions it takes.
    fn settled(text: &str) -> (i32, u64) {
        let table = TranspositionTable::new(0).unwrap();
        let stop = StopSignal::default();
        let search = Search::new(&material, &table, &stop);
        let limits = Limits::default();
        let game = Game::new(text.parse().unwrap());
        let mut worker = Worker::new(&search, &limits, &game);
        let score = worker.node(0, 0, -Score::INFINITE, Score::INFINITE);
        let more = i32::from(score.unwrap().value()) - material(game.position());
        (more, worker.nodes)
    }

    /// Before step B4, only captures on the square of the last one were
    /// followed, so the reply that wins the knight was not seen.
    #[test]
    fn a_capture_is_answered_on_another_square() {
        let [pawn, ..] = PIECE_VALUES.map(i32::from);
        // The rook can take a free pawn on a7, but then Black takes the knight.
        let hanging = settled("6k1/p7/8/4p3/3N4/8/8/R5K1 w - - 0 1").0;
        assert_eq!(hanging, 0);
        // With the knight out of danger, the pawn is won.
        let safe = settled("6k1/p7/8/4p3/8/3N4/8/R5K1 w - - 0 1").0;
        assert_eq!(safe, pawn);
    }

    /// Found on 2026-12-22, while step B4 was written: with no limit on how
    /// long every capture is followed, the second of these did not end within
    /// minutes. Time does not count until one depth is done, so that would
    /// lose a game.
    #[test]
    fn crowded_positions_stay_small() {
        let queens = "qqqqkqqq/qq6/8/8/8/8/QQ6/QQQQKQQQ w - - 0 1";
        for (text, most) in [(MIDDLEGAME, 1000), (queens, 50_000)] {
            let (_, nodes) = settled(text);
            assert!(nodes < most, "{nodes} positions in {text}");
        }
    }

    /// Wherever the score is expected, the same one is found in the end, by
    /// a search that leaves out nothing that could change it.
    #[test]
    fn a_wrong_expectation_does_not_change_the_score() {
        for text in [MIDDLEGAME, "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"] {
            let look = |expected: Option<i32>| {
                ask(text, |worker| {
                    let mut order = worker.game.position().legal_moves().to_vec();
                    let (all, far) = (Score::INFINITE, order.len());
                    let (line, complete) = match expected {
                        Some(value) => {
                            let score = Score::evaluation(value);
                            worker.best_line_near(score, 2, &mut order)
                        }
                        None => worker.best_line(2, &order, -all, all),
                    };
                    assert!(complete && order.len() == far);
                    line.unwrap()
                })
            };
            let right = look(None);
            let score = i32::from(right.score.value());
            for off in [-20_000, -500, -100, -40, -1, 0, 1, 40, 100, 500, 20_000] {
                let found = look(Some(score + off));
                assert_eq!(found.score, right.score, "{off} off in {text}");
            }
        }
    }

    #[test]
    fn positions_far_ahead_are_passed_over() {
        let ahead_if = |text: &str, depth, beta, exact: bool, improving| {
            let table = TranspositionTable::new(0).unwrap();
            let stop = StopSignal::default();
            let evaluator = |_: &Position| 1000;
            let mut search = Search::new(&evaluator, &table, &stop);
            if exact {
                search = search.without_reductions();
            }
            let limits = Limits::default();
            let game = Game::new(text.parse().unwrap());
            let mut worker = Worker::new(&search, &limits, &game);
            let outlook = worker.look_out(0);
            worker.far_ahead(
                depth,
                beta,
                Outlook {
                    improving,
                    ..outlook
                },
            )
        };
        let ahead = |text, depth, beta, exact| ahead_if(text, depth, beta, exact, false);
        for depth in 1..=FAR_AHEAD_DEPTH {
            let sure = Score::evaluation(1000 - Numbers::BEST.far_ahead * i32::from(depth));
            assert_eq!(ahead(MIDDLEGAME, depth, sure, false), Some(sure));
            assert_eq!(ahead(MIDDLEGAME, depth, sure.just_above(), false), None);
            assert_eq!(ahead(MIDDLEGAME, depth, sure, true), None);
            let better = Score::evaluation(i32::from(sure.value()) + Numbers::BEST.better_ahead);
            assert_eq!(
                ahead_if(MIDDLEGAME, depth, better, false, true),
                Some(better)
            );
            assert_eq!(
                ahead_if(MIDDLEGAME, depth, better.just_above(), false, true),
                None
            );
        }
        let low = Score::DRAW;
        assert_eq!(ahead(MIDDLEGAME, FAR_AHEAD_DEPTH + 1, low, false), None);
        assert_eq!(ahead(MIDDLEGAME, 1, Score::mated_at(4), false), None);
        let in_check = "4k3/8/8/8/8/8/4r3/4K3 w - - 0 1";
        assert_eq!(ahead(in_check, 1, low, false), None);
    }

    #[test]
    fn a_position_is_compared_with_the_same_sides_last_one() {
        // The evaluation is the number of the move, or less with `sign` -1.
        for sign in [1, -1] {
            let judge = |position: &Position| {
                let text = position.to_string();
                sign * text.rsplit(' ').next().unwrap().parse::<i32>().unwrap()
            };
            let table = TranspositionTable::new(0).unwrap();
            let stop = StopSignal::default();
            let search = Search::new(&judge, &table, &stop);
            let limits = Limits::default();
            let looks = |start: &str, moves: &[&str]| {
                let game = Game::new(start.parse().unwrap());
                let mut worker = Worker::new(&search, &limits, &game);
                let first = worker.look_out(0);
                assert!(!first.improving, "nothing to compare with");
                let mut last = first;
                for (ply, mv) in (1..).zip(moves) {
                    let mv = find(worker.game.position(), mv);
                    worker.play(mv);
                    last = worker.look_out(ply);
                }
                (last.evaluation, last.improving)
            };
            let kings = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1";
            assert!(!looks(kings, &["e1e2"]).1, "one ply says nothing");
            assert_eq!(looks(kings, &["e1e2", "e8e7"]), (Some(2 * sign), sign > 0));
            // Black is in check after two plies, so the first counts again.
            let check = ["e1e2", "e8e7", "a1a7"];
            assert_eq!(looks(kings, &check), (None, false));
            let late = ["e1e2", "e8e7", "a1a7", "e7e6", "a7a1"];
            assert_eq!(looks(kings, &late), (Some(3 * sign), sign > 0));
        }
    }

    #[test]
    fn hopeless_quiet_moves_are_left_out() {
        let worth_if = |text: &str, depth, alpha: Score, beta, exact: bool, improving| {
            let table = TranspositionTable::new(0).unwrap();
            let stop = StopSignal::default();
            let evaluator = |_: &Position| 0;
            let mut search = Search::new(&evaluator, &table, &stop);
            if exact {
                search = search.without_reductions();
            }
            let limits = Limits::default();
            let game = Game::new(text.parse().unwrap());
            let mut worker = Worker::new(&search, &limits, &game);
            let evaluation = worker.look_out(0).evaluation;
            let outlook = Outlook {
                evaluation,
                improving,
            };
            worker.moves_worth_trying(depth, alpha, beta, outlook)
        };
        let worth =
            |text, depth, alpha, beta, exact| worth_if(text, depth, alpha, beta, exact, true);
        let near = |text, depth, alpha: Score| worth(text, depth, alpha, alpha.just_above(), false);
        for depth in 1..=HOPELESS_DEPTH {
            let far = Score::evaluation(Numbers::BEST.far_behind * (i32::from(depth) + 1));
            assert_eq!(near(MIDDLEGAME, depth, far), 0);
            let least = usize::try_from(Numbers::BEST.late_moves).unwrap();
            let some = least + usize::from(depth * depth);
            assert_eq!(near(MIDDLEGAME, depth, far.just_below()), some);
            let share = usize::try_from(Numbers::BEST.worse_moves).unwrap();
            assert_eq!(
                worth_if(MIDDLEGAME, depth, far.just_below(), far, false, false),
                some * share / 100
            );
            // Not in the main line, nor in an exact search.
            let wide = far.just_above().just_above();
            assert_eq!(worth(MIDDLEGAME, depth, far, wide, false), usize::MAX);
            let narrow = far.just_above();
            assert_eq!(worth(MIDDLEGAME, depth, far, narrow, true), usize::MAX);
        }
        let deep = HOPELESS_DEPTH + 1;
        assert_eq!(near(MIDDLEGAME, deep, Score::DRAW), usize::MAX);
        assert_eq!(near(MIDDLEGAME, 1, Score::mated_at(4)), usize::MAX);
        assert_eq!(near(MIDDLEGAME, 1, -Score::mated_at(4)), usize::MAX);
        let in_check = "4k3/8/8/8/8/8/4r3/4K3 w - - 0 1";
        assert_eq!(near(in_check, 1, Score::DRAW), usize::MAX);
    }

    #[test]
    fn a_position_where_moves_are_left_out_claims_no_more_than_the_target() {
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let evaluator = |_: &Position| 0;
        let search = Search::new(&evaluator, &table, &stop);
        let limits = Limits::default();
        let game = Game::new(Position::start());
        let mut worker = Worker::new(&search, &limits, &game);
        // Every move scores 0, but only one was asked.
        let alpha = Score::evaluation(500);
        let found = worker.node(1, 1, alpha, alpha.just_above());
        assert_eq!(found, Some(alpha));
        assert!(worker.nodes < 5, "{} positions", worker.nodes);
        // A move that was never asked is not held against.
        assert!(worker.experience.history.iter().all(|&count| count == 0));
    }

    #[test]
    fn a_remembered_move_that_stands_out_is_searched_deeper() {
        let standing = |text: &str, best: &str, change: &dyn Fn(&mut Entry), beta: i32| {
            let table = TranspositionTable::new(1).unwrap();
            let stop = StopSignal::default();
            let search = Search::new(&material, &table, &stop);
            let limits = Limits::default();
            let game = Game::new(text.parse().unwrap());
            let mut worker = Worker::new(&search, &limits, &game);
            worker.depth = 8;
            let moves = game.position().legal_moves();
            let mut entry = Entry {
                best: brief(find(game.position(), best)),
                score: Score::DRAW,
                depth: 8,
                bound: Bound::Lower,
            };
            change(&mut entry);
            let key = worker.game.memory_key(1);
            table.store(key, entry);
            let known = table.find(key);
            let answer = worker.standing(known, &moves, 8, 1, Score::evaluation(beta));
            // The search without the move leaves no trace of itself.
            assert_eq!(table.find(key), known);
            assert_eq!(worker.lines[1].len(), 0);
            answer.unwrap()
        };
        let asis = |_: &mut Entry| {};
        // Only the pawn can take the queen; all else leaves it to win.
        let back = "4k3/8/8/8/3q4/4P3/8/4K3 w - - 0 1";
        let deeper = ControlFlow::Continue(1);
        let no = ControlFlow::Continue(0);
        assert_eq!(standing(back, "e3d4", &asis, 5000), deeper);
        // Not known well enough.
        let shallow = |entry: &mut Entry| entry.depth = 4;
        assert_eq!(standing(back, "e3d4", &shallow, 5000), no);
        let above = |entry: &mut Entry| entry.bound = Bound::Upper;
        assert_eq!(standing(back, "e3d4", &above, 5000), no);
        let mate = |entry: &mut Entry| entry.score = Score::mated_at(9);
        assert_eq!(standing(back, "e3d4", &mate, 5000), no);
        // With only kings and rooks, any move will do.
        let calm = "r3k3/8/8/8/8/8/8/R3K3 w - - 0 1";
        assert_eq!(standing(calm, "e1e2", &asis, 5000), no);
        // And if any will do for beta too, the position needs no search.
        let enough = standing(calm, "e1e2", &asis, -5000);
        assert!(matches!(enough, ControlFlow::Break(score) if score < Score::DRAW));
    }

    #[test]
    fn a_position_without_a_remembered_move_is_searched_less_deeply() {
        let depth_stored = |known: bool, exact: bool, depth: u8| {
            let table = TranspositionTable::new(1).unwrap();
            let stop = StopSignal::default();
            let mut search = Search::new(&arbitrary, &table, &stop);
            if exact {
                search = search.without_reductions();
            }
            let limits = Limits::default();
            let game = Game::new(MIDDLEGAME.parse().unwrap());
            let mut worker = Worker::new(&search, &limits, &game);
            let key = worker.game.memory_key(1);
            if known {
                let entry = Entry {
                    best: brief(find(game.position(), "e1g1")),
                    score: Score::DRAW,
                    depth: 1,
                    bound: Bound::Exact,
                };
                table.store(key, entry);
            }
            worker.node(depth, 1, -Score::INFINITE, Score::INFINITE);
            table.find(key).unwrap().depth
        };
        let depth = UNKNOWN_DEPTH;
        assert_eq!(depth_stored(false, false, depth), depth - 1);
        assert_eq!(depth_stored(true, false, depth), depth);
        assert_eq!(depth_stored(false, true, depth - 1), depth - 1);
        assert_eq!(depth_stored(false, false, depth - 1), depth - 1);
    }

    #[test]
    fn moves_that_lose_more_than_can_be_won_back_are_known() {
        // Black's pawns guard d5, b5 and e4. The rook and the knight can both
        // take on d5, so one protects the other there.
        let text = "4k3/8/2p5/3p4/8/2N5/7Q/3RK3 w - - 0 1";
        let loses = |mv, depth| {
            ask(text, |worker| {
                let mv = find(worker.game.position(), mv);
                worker.loses_too_much(mv, depth)
            })
        };
        let [pawn, knight, _, rook, _] = PIECE_VALUES.map(i32::from);
        let lasts = |loss: i32, each: i32| {
            // Up to which depth a loss is too much.
            u8::try_from(
                (1..=60)
                    .take_while(|&depth| loss > each * depth / 100)
                    .count(),
            )
            .unwrap()
        };
        let capture = pawn * Numbers::BEST.capture_loss;
        let quiet = pawn * Numbers::BEST.quiet_loss;
        for (mv, loss, each) in [
            ("d1d5", rook - 2 * pawn, capture),
            ("c3d5", knight - 2 * pawn, capture),
            ("h2d6", 0, quiet),
            ("d1d4", 0, quiet),
            ("c3e4", knight, quiet),
            ("c3b5", knight, quiet),
        ] {
            let most = lasts(loss, each);
            for depth in 1..=20 {
                assert_eq!(loses(mv, depth), depth <= most, "{mv} at depth {depth}");
            }
        }
    }

    #[test]
    fn a_position_is_settled_only_once() {
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let search = Search::new(&arbitrary, &table, &stop);
        let limits = Limits::default();
        let game = Game::new(MIDDLEGAME.parse().unwrap());
        let settle = |alpha, beta| {
            let mut worker = Worker::new(&search, &limits, &game);
            let score = worker.settle(1, alpha, beta, None).unwrap();
            (score, worker.nodes)
        };
        let (score, nodes) = settle(-Score::INFINITE, Score::INFINITE);
        assert!(nodes > 1);
        assert_eq!(settle(-Score::INFINITE, Score::INFINITE), (score, 1));
        assert_eq!(settle(score, score.just_above()), (score, 1));
    }

    #[test]
    fn a_promotion_can_lose_material() {
        let loses = |text: &str| {
            let position: Position = text.parse().unwrap();
            loses_material(&position, find(&position, "a7a8q"))
        };
        assert!(!loses("8/P3k3/8/8/8/8/8/4K3 w - - 0 1"));
        assert!(loses("7r/P3k3/8/8/8/8/8/4K3 w - - 0 1"));
    }

    #[test]
    fn passing_is_asked_only_where_it_is_safe() {
        // One point for each own piece, minus one for each of the other side's.
        let count = |position: &Position| {
            let mine = position.pieces_of(position.side_to_move()).count();
            let theirs = position
                .pieces_of(position.side_to_move().opponent())
                .count();
            (i32::try_from(mine).unwrap() - i32::try_from(theirs).unwrap()) * 100
        };
        let table = TranspositionTable::new(0).unwrap();
        let stop = StopSignal::default();
        let search = Search::new(&count, &table, &stop);
        let limits = Limits::default();
        let ask = |text: &str, depth: u8, ply: u8, beta: Score| {
            let game = Game::new(text.parse().unwrap());
            let mut worker = Worker::new(&search, &limits, &game);
            let outlook = worker.look_out(ply);
            let answer = worker.after_passing(depth, ply, beta, outlook);
            assert_eq!(
                worker.game.position(),
                game.position(),
                "the pass is taken back"
            );
            answer
        };
        let ahead = "4k3/8/8/8/8/8/PPP5/Q3K3 w - - 0 1";
        let level = Score::evaluation(0);
        let passed = ask(ahead, 4, 1, level).unwrap();
        assert!(passed >= level);
        // Not too shallow, not at the root, not with only king and pawns,
        // not in check, and not when a checkmate is at stake.
        assert_eq!(ask(ahead, 2, 1, level), None);
        assert_eq!(ask(ahead, 4, 0, level), None);
        assert_eq!(ask("4k3/8/8/8/8/8/PPP5/4K3 w - - 0 1", 4, 1, level), None);
        assert_eq!(ask("4k3/8/8/8/8/8/4r3/Q3K3 w - - 0 1", 4, 1, level), None);
        assert_eq!(ask(ahead, 4, 1, -Score::mated_at(9)), None);
        // Nothing is claimed when passing is not good enough.
        assert_eq!(ask(ahead, 4, 1, Score::evaluation(1000)), None);
    }

    #[test]
    fn passing_is_not_tried_from_below_the_target() {
        let table = TranspositionTable::new(0).unwrap();
        let stop = StopSignal::default();
        let game = Game::new("4k3/8/8/8/8/8/PPP5/Q3K3 w - - 0 1".parse().unwrap());
        let limits = Limits::default();
        let looked = |evaluation: i32| {
            let judge = move |_: &Position| evaluation;
            let search = Search::new(&judge, &table, &stop);
            let mut worker = Worker::new(&search, &limits, &game);
            let outlook = worker.look_out(1);
            worker.after_passing(4, 1, Score::evaluation(50), outlook);
            worker.nodes > 0
        };
        assert!(looked(50));
        assert!(!looked(49));
    }

    #[test]
    fn a_pass_is_looked_at_less_deeply_the_deeper_the_search() {
        let depths = [3, 4, 7, 8, 11, 12, 20].map(depth_after_passing);
        assert_eq!(depths, [0, 0, 3, 3, 6, 6, 12]);
    }

    /// Found on 2026-12-21: from depth 6, the other side could answer a pass
    /// with a pass. The position was then the one before both, which counted
    /// as a draw by repetition, so passing never helped the side ahead.
    #[test]
    fn passing_is_not_answered_by_passing() {
        // White is three pieces up, and counts pieces.
        let count = |position: &Position| {
            let own = position.pieces_of(position.side_to_move()).count();
            let all = own
                + position
                    .pieces_of(position.side_to_move().opponent())
                    .count();
            (2 * i32::try_from(own).unwrap() - i32::try_from(all).unwrap()) * 100
        };
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let search = Search::new(&count, &table, &stop);
        let limits = Limits::default();
        let text = "1n2k3/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQ - 0 1";
        let game = Game::new(text.parse().unwrap());
        for (depth, beta) in [(5, 100), (6, 0), (6, 1), (7, 100)] {
            table.clear();
            let beta = Score::evaluation(beta);
            let mut worker = Worker::new(&search, &limits, &game);
            let outlook = worker.look_out(1);
            let answer = worker.after_passing(depth, 1, beta, outlook);
            assert!(answer.is_some_and(|score| score >= beta), "depth {depth}");
        }
    }

    /// Found on 2026-12-21: with late move reductions, this checkmate in three
    /// moves needed a search six plies deep instead of five.
    #[test]
    fn reductions_can_be_switched_off_for_exact_depth() {
        let text = "8/R7/3p3K/8/8/Q6r/7N/4k3 w - - 0 1";
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let game = Game::new(text.parse().unwrap());
        let exact = Search::new(&arbitrary, &table, &stop).without_reductions();
        let found = exact.run(&game, &Limits::depth(5), |_| {});
        assert_eq!(found.lines[0].score.plies_to_mate(), Some(5));
        table.clear();
        let reduced = Search::new(&arbitrary, &table, &stop);
        let found = reduced.run(&game, &Limits::depth(5 + 2), |_| {});
        assert!(found.lines[0].score.plies_to_mate().is_some());
    }

    #[test]
    fn reductions_grow_slowly_and_leave_a_ply() {
        assert_eq!(
            [0, 1, 2, 3, 4, 6, 8, 64].map(doublings),
            [0, 0, 16, 24, 32, 40, 48, 96]
        );
        let fixed = Numbers {
            late_less: 200,
            late_growth: 200,
            ..Numbers::BEST
        };
        assert_eq!(
            [(3, 3), (6, 8), (12, 19), (20, 40)]
                .map(|(depth, tried)| plies_less(&fixed, depth, tried, false, true)),
            [1, 2, 3, 5]
        );
        for (depth, tried) in (3..=100).flat_map(|depth| (3..218).map(move |tried| (depth, tried)))
        {
            for improving in [false, true] {
                let less =
                    |depth, tried| plies_less(&Numbers::BEST, depth, tried, false, improving);
                let here = less(depth, tried);
                assert!(here < depth - 1, "depth {depth}, move {tried}");
                assert!(here <= less(depth + 1, tried) && here <= less(depth, tried + 1));
                let main_line = plies_less(&Numbers::BEST, depth, tried, true, improving);
                assert!(main_line <= here && main_line + 1 >= here);
                assert!(plies_less(&Numbers::BEST, depth, tried, false, true) <= here);
            }
        }
    }

    #[test]
    fn old_experience_of_captures_fades() {
        let mut counts = [100, 0];
        for _ in 0..20_000 {
            remember(&mut counts, 1, 20);
        }
        assert!(counts[1] <= 1 << 20);
        assert!(counts[0] < 100, "{}", counts[0]);
    }

    #[test]
    fn history_goes_both_ways_and_fades() {
        ask(MIDDLEGAME, |worker| {
            let moves = worker.game.position().legal_moves();
            let quiet: Vec<Move> = moves
                .iter()
                .copied()
                .filter(|&mv| !is_forcing(mv))
                .collect();
            let count =
                |worker: &Worker<'_, _>, mv| worker.experience.history[worker.history_index(mv)];
            worker.remember_quiet(quiet[0], 3, 0);
            worker.hold_against(&moves[..], 2);
            let lesson = Numbers::BEST.lesson;
            assert_eq!(count(worker, quiet[0]), lesson * 9 - lesson * 4);
            assert_eq!(count(worker, quiet[1]), -lesson * 4);
            let other = moves.iter().copied().find(|&mv| is_forcing(mv)).unwrap();
            assert_eq!(count(worker, other), 0, "captures have their own");
            // What was tried in vain comes last, though all else is level.
            let ordered = worker.ordered(&moves, 0, 5, true);
            let place = |mv| ordered.iter().position(|&other| other == mv);
            assert!(place(quiet[0]) < place(quiet[1]));
            for _ in 0..1000 {
                worker.remember_quiet(quiet[0], 100, 0);
                worker.hold_against(&quiet[1..2], 100);
            }
            let ends = [quiet[0], quiet[1]].map(|mv| count(worker, mv));
            assert!(ends[0] > MOST_HISTORY * 9 / 10 && ends[0] <= MOST_HISTORY);
            assert!(ends[1] < -MOST_HISTORY * 9 / 10 && ends[1] >= -MOST_HISTORY);
            for _ in 0..40 {
                worker.hold_against(&quiet[..1], 100);
            }
            assert!(count(worker, quiet[0]) < 0, "old experience fades");
        });
    }

    #[test]
    fn a_search_builds_on_the_experience_it_is_given() {
        let stop = StopSignal::default();
        let game = Game::new(MIDDLEGAME.parse().unwrap());
        // Each search has a table of its own, so only experience is handed on.
        let nodes = |experience: &mut Experience| {
            let table = TranspositionTable::new(1).unwrap();
            let search = Search::new(&material, &table, &stop);
            let found = search.run_with(experience, &game, &Limits::depth(5), |_| {});
            assert!(found.best_move().is_some());
            found.nodes
        };
        let table = TranspositionTable::new(1).unwrap();
        let alone = Search::new(&material, &table, &stop).run(&game, &Limits::depth(5), |_| {});

        let mut experience = Experience::new();
        assert_eq!(nodes(&mut experience), alone.nodes);
        let learned = experience.clone();
        assert!(learned.history.iter().any(|&count| count != 0));
        assert!(learned.captures.iter().any(|&count| count != 0));
        assert_ne!(nodes(&mut experience), alone.nodes);
        assert_ne!(experience, learned);
        experience.clear();
        assert_eq!(experience, Experience::new());
    }

    #[test]
    fn finished_games_have_no_best_move() {
        let mated = search("R5k1/5ppp/8/8/8/8/8/4K3 b - - 0 1", &Limits::depth(3));
        assert_eq!(mated.best_move(), None);
        assert_eq!(mated.nodes, 0);
    }

    #[test]
    fn node_limit_is_exact_and_still_gives_a_move() {
        for nodes in [0, 1, 500, 20_000] {
            let limits = Limits {
                nodes: Some(nodes),
                ..Limits::default()
            };
            let outcome = search(MIDDLEGAME, &limits);
            assert_eq!(outcome.nodes, nodes);
            assert!(outcome.best_move().is_some());
        }
    }

    /// Found on 2026-12-20: with a few milliseconds left, Calvin answered
    /// 1. e4 e5 with Ke2, the first legal move there is.
    #[test]
    fn no_time_at_all_still_gives_a_searched_move() {
        let limits = Limits {
            time: Some(TimeBudget::fixed(Duration::ZERO, Duration::ZERO)),
            ..Limits::default()
        };
        let one_ahead = search(MIDDLEGAME, &Limits::depth(1));
        assert_eq!(search(MIDDLEGAME, &limits).lines, one_ahead.lines);
    }

    #[test]
    fn stopped_at_once_still_gives_a_searched_move() {
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        stop.give();
        let game = Game::new(MIDDLEGAME.parse().unwrap());
        let found = Search::new(&arbitrary, &table, &stop).run(&game, &Limits::default(), |_| {});
        assert_eq!(found.lines, search(MIDDLEGAME, &Limits::depth(1)).lines);
    }

    /// Found on 2026-12-20: three quarters of the thinking in a game went into
    /// depths that were never finished, and all of it was thrown away.
    #[test]
    fn an_unfinished_depth_still_counts() {
        let mut changes = 0;
        for depth in 2..=4 {
            let before = search(MIDDLEGAME, &Limits::depth(depth - 1));
            let after = search(MIDDLEGAME, &Limits::depth(depth));
            // Stopped one position short of finishing the depth.
            let limits = Limits {
                nodes: Some(after.nodes - 1),
                ..Limits::default()
            };
            let cut_short = search(MIDDLEGAME, &limits);
            assert_eq!(cut_short.best_move(), after.best_move());
            changes += u32::from(before.best_move() != after.best_move());
        }
        assert!(changes > 0, "nothing to notice");
    }

    #[test]
    fn a_settled_move_gets_less_time_and_a_falling_score_more() {
        let position = Position::start();
        let line = |mv: &str, score: i32| Line {
            score: Score::evaluation(score),
            moves: vec![find(&position, mv)],
        };
        let numbers = Numbers {
            unsettled: 160,
            settling: 8,
            falling: 100,
            ..Numbers::BEST
        };
        let share = |lines: &[Line]| {
            let mut trend = Trend::default();
            for line in lines {
                trend.note(Some(line));
            }
            trend.share(&numbers)
        };
        assert_eq!(share(&[line("e2e4", 0)]), 160);
        let held = vec![line("e2e4", 0); 4];
        assert_eq!(share(&held), 160 - 3 * 8);
        // It does not go on for ever, and a new move starts again.
        assert_eq!(share(&vec![line("e2e4", 0); 40]), 160 - 12 * 8);
        assert_eq!(share(&[held, vec![line("d2d4", 0)]].concat()), 160);
        // A rise gives nothing, a fall more, a great fall no more than that.
        let after = |last: i32| share(&[line("e2e4", 0), line("e2e4", 0), line("e2e4", last)]);
        assert_eq!(after(25), 144);
        assert_eq!(after(-25), 144 + 25);
        assert_eq!(after(-5000), 144 + 60);
    }

    #[test]
    fn stop_signal_ends_an_endless_search() {
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let game = Game::new(MIDDLEGAME.parse().unwrap());
        let mut depths = 0;
        let outcome =
            Search::new(&arbitrary, &table, &stop).run(&game, &Limits::default(), |report| {
                depths = report.depth;
                if report.depth == 2 {
                    stop.give();
                }
            });
        assert_eq!(depths, 2);
        assert_eq!(outcome.lines.len(), 1);
    }

    #[test]
    fn searches_repeat_exactly() {
        let first = search(MIDDLEGAME, &Limits::depth(4));
        let second = search(MIDDLEGAME, &Limits::depth(4));
        assert_eq!(first.lines, second.lines);
        assert_eq!(first.nodes, second.nodes);
    }

    #[test]
    fn lines_are_legal_different_and_sorted() {
        let limits = Limits {
            lines: 3,
            ..Limits::depth(3)
        };
        let outcome = search(MIDDLEGAME, &limits);
        assert_eq!(outcome.lines.len(), 3);
        assert!(outcome.lines.is_sorted_by_key(|line| -line.score));
        let mut firsts = Vec::new();
        for line in &outcome.lines {
            let mut position: Position = MIDDLEGAME.parse().unwrap();
            for &mv in &line.moves {
                assert!(position.legal_moves().contains(&mv));
                position.make(mv);
            }
            assert!(!firsts.contains(&line.moves[0]));
            firsts.push(line.moves[0]);
        }
    }

    #[test]
    fn a_search_cut_short_keeps_all_its_lines() {
        let complete = search(MIDDLEGAME, &Limits::depth(2)).nodes;
        let step = usize::try_from(complete / 5).unwrap();
        for nodes in (complete * 3..complete * 12).step_by(step) {
            let limits = Limits {
                nodes: Some(nodes),
                lines: 3,
                ..Limits::default()
            };
            let mut firsts: Vec<Move> = search(MIDDLEGAME, &limits)
                .lines
                .iter()
                .map(|line| line.moves[0])
                .collect();
            assert_eq!(firsts.len(), 3);
            firsts.dedup();
            assert_eq!(firsts.len(), 3);
            assert_ne!(firsts[0], firsts[2]);
        }
    }

    #[test]
    fn more_lines_than_moves_is_fine() {
        let limits = Limits {
            lines: 100,
            ..Limits::depth(2)
        };
        let outcome = search("7k/8/8/8/8/8/r7/7K w - - 0 1", &limits);
        assert_eq!(outcome.lines.len(), 1);
    }

    /// From a game Calvin played against itself on 2026-12-20. White was
    /// winning, checked the king back and forth, and let Black claim a draw:
    /// the score remembered from the first time round hid the repetition.
    #[test]
    fn remembered_scores_do_not_hide_a_repetition() {
        use calvin_core::{Colour, PieceKind};
        // White is ahead, and likes its queen on e5 best of all.
        let ahead = |position: &Position| {
            let queens = position.pieces(Colour::White, PieceKind::Queen);
            let score = if queens.contains(Square::E5) {
                200
            } else {
                100
            };
            match position.side_to_move() {
                Colour::White => score,
                Colour::Black => -score,
            }
        };
        let table = TranspositionTable::new(16).unwrap();
        let stop = StopSignal::default();
        let search = Search::new(&ahead, &table, &stop);
        let start = "r1bq1kr1/pp1pb2p/8/4Q1p1/P1N2nN1/2P5/1P2BPPP/R3K2R w KQ - 4 16";
        let mut game = Game::new(start.parse().unwrap());
        // Every position is searched, as in a real game.
        for text in ["e5f5", "f8g7", "f5e5", "g7f8", "e5f5", "f8g7"] {
            search.run(&game, &Limits::depth(4), |_| {});
            let mv = game.position().find_move(text.parse().unwrap()).unwrap();
            game.play(mv);
        }
        // After Qe5+, Black plays Kf8 and it is the third time.
        let found = search.run(&game, &Limits::depth(4), |_| {});
        assert_ne!(found.best_move().unwrap().to_string(), "f5e5");
        assert!(found.lines[0].score > Score::DRAW);
    }

    #[test]
    fn takes_a_draw_over_a_loss() {
        // White is far behind, as this evaluator sees it, but can repeat.
        let behind = |position: &Position| match position.side_to_move() {
            calvin_core::Colour::White => -500,
            calvin_core::Colour::Black => 500,
        };
        let table = TranspositionTable::new(1).unwrap();
        let stop = StopSignal::default();
        let mut game = Game::new("6k1/8/8/8/8/8/r7/5K1R w - - 0 1".parse().unwrap());
        for text in [
            "h1h2", "a2a1", "f1g2", "a1a2", "g2f1", "a2a1", "f1g2", "a1a2",
        ] {
            let mv = game.position().find_move(text.parse().unwrap()).unwrap();
            game.play(mv);
        }
        let outcome = Search::new(&behind, &table, &stop).run(&game, &Limits::depth(3), |_| {});
        assert_eq!(outcome.lines[0].score, Score::DRAW);
    }
}
