// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! What searches learn about which moves tend to be good.

/// How many counters quiet moves have: sides and pairs of squares.
const QUIETS: usize = 2 * 4096;

/// How many counters captures have: kinds of piece, squares, and kinds of
/// piece taken.
const CAPTURES: usize = 6 * 64 * 6;

/// How moves have done in the searches so far, which says which to try first.
///
/// It only changes the order in which moves are tried and which unlikely ones
/// are left out. Much of it still holds a move later, so within a game one
/// search can hand it to the next, which counts it half.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Experience {
    /// For each side and each pair of squares, how often a quiet move between
    /// them ended a search, weighted by depth.
    pub(crate) history: Vec<i32>,
    /// For each kind of piece, square and kind of piece taken, how often such
    /// a capture ended a search, weighted by depth.
    pub(crate) captures: Vec<i32>,
}

impl Experience {
    /// None yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            history: vec![0; QUIETS],
            captures: vec![0; CAPTURES],
        }
    }

    /// Halves every count, so that what was learned long ago in a game says
    /// less than what was learned since.
    pub(crate) fn fade(&mut self) {
        for count in self.history.iter_mut().chain(&mut self.captures) {
            *count /= 2;
        }
    }

    /// Forgets everything, as for a new game.
    pub fn clear(&mut self) {
        self.history.fill(0);
        self.captures.fill(0);
    }
}

impl Default for Experience {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fading_halves_every_count_towards_none() {
        let mut experience = Experience::new();
        experience.history[..4].copy_from_slice(&[100, -100, 1, -1]);
        experience.captures[CAPTURES - 1] = 7;
        experience.fade();
        assert_eq!(experience.history[..4], [50, -50, 0, 0]);
        assert_eq!(experience.captures[CAPTURES - 1], 3);
        experience.fade();
        experience.fade();
        assert_eq!(experience.captures, Experience::new().captures);
    }
}
