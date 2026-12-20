// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One game of Calvin against itself.

use calvin_core::{Colour, MoveKind, Position, Rng};
use calvin_search::{Evaluator, Game, Limits, Search, StopSignal, TranspositionTable};

use crate::record::{GameResult, Record};

/// Random moves at the start of each game, so that no two are the same. Half
/// the games have one more, so that both players get to start.
const RANDOM_MOVES: u64 = 8;

/// A game this long, in moves by either side, is called a draw.
const LONGEST_GAME: u16 = 600;

/// How the games are played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSettings {
    /// How many positions the search looks at for each move.
    pub nodes: u64,
}

/// Plays one game and writes down the positions worth learning from.
///
/// The table is cleared first, so a game depends only on its seed.
pub fn play(
    evaluator: &impl Evaluator,
    table: &TranspositionTable,
    settings: GameSettings,
    seed: u64,
) -> Vec<Record> {
    table.clear();
    let mut rng = Rng::new(seed);
    let mut game = random_opening(&mut rng);
    let stop = StopSignal::default();
    let search = Search::new(evaluator, table, &stop);
    let limits = Limits {
        nodes: Some(settings.nodes),
        ..Limits::default()
    };

    let mut positions = Vec::new();
    let mut length = 0;
    while length < LONGEST_GAME {
        if game.is_drawn() {
            break;
        }
        let found = search.run(&game, &limits, |_| {});
        let Some(best) = found.best_move() else {
            break;
        };
        if let Some(line) = found.lines.first() {
            // Where a capture or a check is pending, the pieces on the board
            // do not yet tell how things stand. A checkmate in sight needs no
            // opinion.
            let quiet = matches!(
                best.kind(),
                MoveKind::Quiet | MoveKind::DoublePush | MoveKind::Castle(_)
            );
            let settled = quiet && !game.position().in_check();
            if settled && line.score.plies_to_mate().is_none() {
                positions.push((game.position().clone(), line.score.value(), length));
            }
        }
        game.play(best);
        length += 1;
    }

    let end = game.position();
    let mated = end.in_check() && end.legal_moves().is_empty();
    let loser = mated.then_some(end.side_to_move());
    positions
        .iter()
        .map(|(position, score, played)| {
            let result = result_for(position.side_to_move(), loser);
            Record::new(position, *score, result, length - played)
        })
        .collect()
}

fn result_for(player: Colour, loser: Option<Colour>) -> GameResult {
    match loser {
        None => GameResult::Draw,
        Some(loser) if loser == player => GameResult::Loss,
        Some(_) => GameResult::Win,
    }
}

/// A game some random moves in that is not over yet.
fn random_opening(rng: &mut Rng) -> Game {
    loop {
        let mut game = Game::new(Position::start());
        for _ in 0..RANDOM_MOVES + rng.next_u64() % 2 {
            let moves = game.position().legal_moves();
            if let Some(&mv) = rng.choose(&moves) {
                game.play(mv);
            }
        }
        if !game.position().legal_moves().is_empty() {
            return game;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira_net::Network;

    fn games(count: u64) -> Vec<Vec<Record>> {
        let table = TranspositionTable::new(1).unwrap();
        let network = Network::random(1);
        let settings = GameSettings { nodes: 600 };
        (0..count)
            .map(|seed| play(&network, &table, settings, seed))
            .collect()
    }

    #[test]
    fn games_repeat_exactly_and_differ_by_seed() {
        let first = games(3);
        assert_eq!(first, games(3));
        assert_ne!(first[0], first[1]);
    }

    #[test]
    fn records_are_quiet_and_agree_about_the_result() {
        let mut decided = 0;
        for game in games(20) {
            let white = |record: &Record| match record.side_to_move() {
                Colour::White => record.result(),
                Colour::Black => record.result().for_opponent(),
            };
            let result = white(game.first().unwrap());
            decided += u32::from(result != GameResult::Draw);
            assert!(game.is_sorted_by(|a, b| a.plies_left() > b.plies_left()));
            for record in &game {
                assert_eq!(white(record), result);
                assert!(!record.position().unwrap().in_check());
            }
        }
        assert!(decided > 2, "{decided} decided games");
    }

    #[test]
    fn results_belong_to_the_player() {
        assert_eq!(result_for(Colour::White, None), GameResult::Draw);
        assert_eq!(
            result_for(Colour::White, Some(Colour::White)),
            GameResult::Loss
        );
        assert_eq!(
            result_for(Colour::White, Some(Colour::Black)),
            GameResult::Win
        );
    }
}
