// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a network can finish a won game.
//!
//! A queen or a rook against a bare king always wins with correct play, and
//! the rules alone say whether it did. So this measures something real without
//! anybody telling Calvin, or Levy, how it is done.

use std::{fmt, panic, thread};

use calvin_core::{Position, Rng, Square};
use calvin_search::{Game, Limits, Search, StopSignal, TableError, TranspositionTable};
use kira_net::Network;

/// How often a network won endgames that are always won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finishing {
    /// Games of each kind.
    pub games: usize,
    /// Wins with king and queen against king.
    pub queen: usize,
    /// Wins with king and rook against king.
    pub rook: usize,
}

impl fmt::Display for Finishing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { games, queen, rook } = self;
        write!(
            f,
            "queen against king {queen} of {games}, rook {rook} of {games}"
        )
    }
}

/// Lets a network play such endgames against itself from random positions,
/// always the same ones, with this many positions to look at for each move.
///
/// # Errors
///
/// Fails if there is not enough memory for the search.
pub fn finishing(network: &Network, games: usize, nodes: u64) -> Result<Finishing, TableError> {
    let count = |piece| -> Result<usize, TableError> {
        let positions = positions(piece, games);
        thread::scope(|scope| {
            let threads: Vec<_> = positions
                .chunks(games.div_ceil(5).max(1))
                .map(|part| scope.spawn(|| count_wins(network, part, nodes)))
                .collect();
            threads
                .into_iter()
                .map(|thread| {
                    let result = thread.join();
                    result.unwrap_or_else(|bug| panic::resume_unwind(bug))
                })
                .sum()
        })
    };
    Ok(Finishing {
        games,
        queen: count('Q')?,
        rook: count('R')?,
    })
}

fn count_wins(network: &Network, starts: &[Position], nodes: u64) -> Result<usize, TableError> {
    let table = TranspositionTable::new(4)?;
    let stop = StopSignal::default();
    let search = Search::new(network, &table, &stop);
    let limits = Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };
    let wins = starts.iter().filter(|start| {
        table.clear();
        let mut game = Game::new((*start).clone());
        // The fifty-move rule ends every game sooner or later.
        while !game.is_drawn() {
            match search.run(&game, &limits, |_| {}).best_move() {
                Some(best) => game.play(best),
                None => return game.position().in_check(),
            };
        }
        false
    });
    Ok(wins.count())
}

/// Random positions with a white king, a white piece and a black king, White
/// to move.
fn positions(piece: char, count: usize) -> Vec<Position> {
    let mut rng = Rng::new(1);
    let mut found = Vec::new();
    while found.len() < count {
        let mut board = ['1'; 64];
        for name in ['K', piece, 'k'] {
            let squares = board.iter_mut().zip(Square::ALL);
            let chosen = rng.choose(&Square::ALL);
            for (here, _) in squares.filter(|(_, square)| Some(square) == chosen) {
                *here = name;
            }
        }
        let ranks: Vec<String> = board.chunks(8).map(|rank| rank.iter().collect()).collect();
        let text = format!("{} w - - 0 1", ranks.join("/"));
        // Two on one square, or Black's king already attacked, is no position.
        if let Ok(position) = text.parse::<Position>()
            && position.occupied().count() == 3
        {
            found.push(position);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::{Colour, PieceKind};

    #[test]
    fn positions_are_what_they_should_be() {
        for (piece, kind) in [('Q', PieceKind::Queen), ('R', PieceKind::Rook)] {
            let positions = positions(piece, 40);
            assert_eq!(positions.len(), 40);
            for position in &positions {
                assert_eq!(position.side_to_move(), Colour::White);
                assert_eq!(position.pieces(Colour::White, kind).count(), 1);
                assert_eq!(position.pieces_of(Colour::Black).count(), 1);
            }
            assert_ne!(positions[0], positions[1]);
        }
    }

    #[test]
    fn wins_are_counted_and_repeatable() {
        let network = Network::random(1);
        let first = finishing(&network, 10, 1500).unwrap();
        assert_eq!(first, finishing(&network, 10, 1500).unwrap());
        assert!(first.queen <= 10 && first.rook <= 10);
        // One move before checkmate, even random numbers win.
        let nearly: Position = "7k/8/6K1/8/8/8/8/R7 w - - 0 1".parse().unwrap();
        assert_eq!(count_wins(&network, &[nearly], 5000).unwrap(), 1);
        assert!(first.to_string().contains("of 10, rook"));
    }
}
