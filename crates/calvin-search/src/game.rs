// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! A position together with how the game reached it.

use calvin_core::{Key, Move, Position, Undo};

/// A game in progress. The earlier positions matter because a position that
/// keeps coming back is a draw.
#[derive(Clone, Debug)]
pub struct Game {
    position: Position,
    /// The key of every position so far, the current one last.
    keys: Vec<Key>,
    /// Where in `keys` the positions right after each pass of a search are.
    passes: Vec<usize>,
}

impl Game {
    /// A game that starts from this position.
    #[must_use]
    pub fn new(position: Position) -> Self {
        let keys = vec![position.key()];
        Self {
            position,
            keys,
            passes: Vec::new(),
        }
    }

    /// The current position.
    #[must_use]
    pub const fn position(&self) -> &Position {
        &self.position
    }

    /// Plays a move, which must be legal here.
    pub fn play(&mut self, mv: Move) -> Undo {
        let undo = self.position.make(mv);
        self.keys.push(self.position.key());
        undo
    }

    /// Passes the turn, for a search's question; see [`Position::pass`].
    pub(crate) fn pass(&mut self) -> Undo {
        let undo = self.position.pass();
        self.passes.push(self.keys.len());
        self.keys.push(self.position.key());
        undo
    }

    /// Takes back a pass.
    pub(crate) fn unpass(&mut self, undo: Undo) {
        self.position.unpass(undo);
        self.keys.pop();
        self.passes.pop();
    }

    /// Whether the last thing that happened was a pass.
    pub(crate) fn was_passed(&self) -> bool {
        self.moves_since_pass() == Some(0)
    }

    /// How many moves were played since the last pass, if there was one.
    fn moves_since_pass(&self) -> Option<usize> {
        self.passes.last().map(|pass| self.keys.len() - 1 - pass)
    }

    /// Takes back the last move.
    pub(crate) fn take_back(&mut self, mv: Move, undo: Undo) {
        self.position.unmake(mv, undo);
        self.keys.pop();
    }

    /// Whether the rules make this a draw, though there may be legal moves:
    /// by repetition, the fifty-move rule or insufficient material.
    #[must_use]
    pub fn is_drawn(&self) -> bool {
        self.is_draw(0)
    }

    /// Whether the position counts as a draw `ply` moves into a search.
    ///
    /// The rules ask for three occurrences. Inside a search, two are enough:
    /// whoever went round once can go round again. Positions from before the
    /// search began still need all three.
    pub(crate) fn is_draw(&self, ply: u8) -> bool {
        self.position.has_insufficient_material()
            || self.is_drawn_by_fifty_moves()
            || self.is_repeated(ply)
    }

    fn is_drawn_by_fifty_moves(&self) -> bool {
        // Checkmate on the last of the moves still wins.
        self.position.halfmove_clock() >= 100
            && !(self.position.in_check() && self.position.legal_moves().is_empty())
    }

    fn is_repeated(&self, ply: u8) -> bool {
        let earlier = self.occurrences(ply);
        earlier.in_search || earlier.before_search >= 2
    }

    /// The key under which to remember what a search finds out about the
    /// position, `ply` moves into the search.
    ///
    /// A position that came up before the search began gets a key of its own.
    /// One more time round and it is a draw, which a score from its first time
    /// knows nothing about.
    pub(crate) fn memory_key(&self, ply: u8) -> Key {
        let key = self.position.key();
        if self.occurrences(ply).before_search > 0 {
            key.recurring()
        } else {
            key
        }
    }

    /// When the current position came up before, since the last capture or
    /// pawn move. Those from before a pass do not count: no game gets from
    /// them to here.
    fn occurrences(&self, ply: u8) -> Occurrences {
        let mut reversible = usize::from(self.position.halfmove_clock());
        if let Some(moves) = self.moves_since_pass() {
            reversible = reversible.min(moves);
        }
        let mut found = Occurrences::default();
        let earlier = (1..).zip(self.keys.iter().rev().skip(1));
        for (distance, &key) in earlier.take(reversible) {
            // Only positions with the same player to move can be the same.
            if distance % 2 == 0 && key == self.position.key() {
                if distance <= usize::from(ply) {
                    found.in_search = true;
                } else {
                    found.before_search += 1;
                }
            }
        }
        found
    }
}

/// Earlier occurrences of a position.
#[derive(Debug, Default)]
struct Occurrences {
    /// Whether there are any among the moves of the search itself.
    in_search: bool,
    /// How many there are from before it.
    before_search: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(game: &mut Game, moves: &str) {
        for text in moves.split(' ') {
            let mv = game.position().find_move(text.parse().unwrap()).unwrap();
            game.play(mv);
        }
    }

    #[test]
    fn repetition_before_the_search_needs_three() {
        let mut game = Game::new(Position::start());
        play(&mut game, "g1f3 g8f6 f3g1 f6g8");
        assert!(!game.is_draw(0));
        // The same position, reached inside the search, is enough.
        assert!(game.is_draw(4));
        assert!(!game.is_draw(3));
        play(&mut game, "g1f3 g8f6 f3g1 f6g8");
        assert!(game.is_drawn());
    }

    #[test]
    fn recurring_positions_are_remembered_separately() {
        let mut game = Game::new(Position::start());
        let first = game.memory_key(0);
        assert_eq!(first, Position::start().key());
        play(&mut game, "g1f3 g8f6 f3g1 f6g8");
        assert_ne!(game.memory_key(0), first);
        // Reached only inside the search, it is the same as ever.
        assert_eq!(game.memory_key(4), first);
        play(&mut game, "e2e4");
        assert_eq!(game.memory_key(0), game.position().key());
    }

    #[test]
    fn pawn_moves_end_the_chance_of_repetition() {
        let mut game = Game::new(Position::start());
        play(&mut game, "g1f3 g8f6 f3g1 f6g8 e2e4");
        assert!(!game.is_draw(5));
    }

    #[test]
    fn nothing_is_repeated_across_a_pass() {
        let mut game = Game::new(Position::start());
        play(&mut game, "g1f3 g8f6");
        assert!(!game.was_passed());
        game.pass();
        assert!(game.was_passed());
        // Black, then White, take their knights back, and the board is the
        // one at the start, but only because White passed.
        play(&mut game, "f6g8 f3g1");
        let again = game.pass();
        assert!(!game.is_draw(6));
        game.unpass(again);
        // A real repetition after the pass still counts.
        play(&mut game, "g8f6 g1f3 f6g8 f3g1");
        assert!(!game.was_passed());
        assert!(game.is_draw(9));
    }

    #[test]
    fn fifty_moves_without_progress() {
        let drawn: Position = "4k3/8/8/8/8/8/8/R3K3 b - - 100 80".parse().unwrap();
        assert!(Game::new(drawn).is_draw(0));
        let not_yet: Position = "4k3/8/8/8/8/8/8/R3K3 b - - 99 80".parse().unwrap();
        assert!(!Game::new(not_yet).is_draw(0));
        let mate: Position = "R5k1/5ppp/8/8/8/8/8/4K3 b - - 100 80".parse().unwrap();
        assert!(!Game::new(mate).is_draw(0));
    }

    #[test]
    fn taking_back_restores_the_history() {
        let mut game = Game::new(Position::start());
        let mv = game.position().find_move("e2e4".parse().unwrap()).unwrap();
        let undo = game.play(mv);
        game.take_back(mv, undo);
        assert_eq!(game.position(), &Position::start());
        assert_eq!(game.keys, [Position::start().key()]);
    }
}
