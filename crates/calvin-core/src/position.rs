// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The state of a game at one moment, and how moves change it.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::castling::{CastlingRights, CastlingSide};
use crate::moves::{Move, MoveKind, MoveText};
use crate::piece::{Colour, Piece, PieceKind};
use crate::square::{File, Square};
use crate::zobrist::Key;

/// A chess position: the pieces, who is to move, and what the history of the
/// game still allows.
///
/// Every `Position` has exactly one king for each side and never leaves the
/// side that has just moved in check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub(crate) board: [Option<Piece>; 64],
    pub(crate) kinds: [Bitboard; 6],
    pub(crate) colours: [Bitboard; 2],
    pub(crate) kings: [Square; 2],
    pub(crate) side: Colour,
    pub(crate) castling: CastlingRights,
    /// The square a pawn has just passed over, but only if a pawn can legally
    /// capture it there.
    pub(crate) en_passant: Option<Square>,
    pub(crate) halfmove_clock: u16,
    pub(crate) move_number: u16,
    pub(crate) key: Key,
}

/// A piece that appears on a square, or disappears from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// The piece.
    pub piece: Piece,
    /// The square.
    pub square: Square,
    /// Whether the piece appears. Otherwise it disappears.
    pub appears: bool,
}

/// What [`Position::unmake`] needs to take a move back.
#[derive(Clone, Copy, Debug)]
pub struct Undo {
    captured: Option<Piece>,
    castling: CastlingRights,
    en_passant: Option<Square>,
    halfmove_clock: u16,
    move_number: u16,
    key: Key,
}

impl Position {
    /// The position every game starts from.
    #[must_use]
    pub fn start() -> Self {
        use PieceKind::{Bishop, King, Knight, Queen, Rook};
        let mut position = Self::empty(Square::E1, Square::E8);
        let back_rank = [Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook];
        for (index, kind) in back_rank.into_iter().enumerate() {
            for (first_square, colour, kind) in [
                (0, Colour::White, kind),
                (8, Colour::White, PieceKind::Pawn),
                (48, Colour::Black, PieceKind::Pawn),
                (56, Colour::Black, kind),
            ] {
                position.put(Piece { colour, kind }, Square::ALL[first_square + index]);
            }
        }
        for colour in Colour::ALL {
            for (side, file) in [
                (CastlingSide::King, File::H),
                (CastlingSide::Queen, File::A),
            ] {
                position.castling = position.castling.with(colour, side, file);
            }
        }
        position.key = position.computed_key();
        position
    }

    /// A board with no pieces on it, for building a position.
    ///
    /// The caller must still put the kings on the squares given, and set the
    /// key when everything else is done.
    pub(crate) const fn empty(white_king: Square, black_king: Square) -> Self {
        Self {
            board: [None; 64],
            kinds: [Bitboard::EMPTY; 6],
            colours: [Bitboard::EMPTY; 2],
            kings: [white_king, black_king],
            side: Colour::White,
            castling: CastlingRights::NONE,
            en_passant: None,
            halfmove_clock: 0,
            move_number: 1,
            key: Key::ZERO,
        }
    }

    /// Whose turn it is.
    #[must_use]
    pub const fn side_to_move(&self) -> Colour {
        self.side
    }

    /// The piece on a square, if there is one.
    #[must_use]
    pub const fn piece_on(&self, square: Square) -> Option<Piece> {
        self.board[square as usize]
    }

    /// Every occupied square.
    #[must_use]
    pub fn occupied(&self) -> Bitboard {
        self.colours[0] | self.colours[1]
    }

    /// The squares of one player's pieces.
    #[must_use]
    pub const fn pieces_of(&self, colour: Colour) -> Bitboard {
        self.colours[colour as usize]
    }

    /// The squares of one player's pieces of one type.
    #[must_use]
    pub fn pieces(&self, colour: Colour, kind: PieceKind) -> Bitboard {
        self.colours[colour as usize] & self.kinds[kind as usize]
    }

    /// The square of a player's king.
    #[must_use]
    pub const fn king(&self, colour: Colour) -> Square {
        self.kings[colour as usize]
    }

    /// The castling moves the players still have the right to.
    #[must_use]
    pub const fn castling(&self) -> CastlingRights {
        self.castling
    }

    /// Where the side to move can legally capture en passant, if it can.
    #[must_use]
    pub const fn en_passant(&self) -> Option<Square> {
        self.en_passant
    }

    /// Moves by either side since the last capture or pawn move.
    #[must_use]
    pub const fn halfmove_clock(&self) -> u16 {
        self.halfmove_clock
    }

    /// The number of the current full move, starting from 1.
    #[must_use]
    pub const fn move_number(&self) -> u16 {
        self.move_number
    }

    /// The position's fingerprint. It ignores the two move counters.
    #[must_use]
    pub const fn key(&self) -> Key {
        self.key
    }

    /// Whether the side to move is in check.
    #[must_use]
    pub fn in_check(&self) -> bool {
        !self.checkers().is_empty()
    }

    /// The pieces giving check to the side to move.
    #[must_use]
    pub fn checkers(&self) -> Bitboard {
        self.attackers(self.king(self.side), self.side.opponent(), self.occupied())
    }

    /// The pieces of `colour` that attack `square`, with sliding pieces
    /// blocked by the squares in `occupied`.
    #[must_use]
    pub fn attackers(&self, square: Square, colour: Colour, occupied: Bitboard) -> Bitboard {
        let of = |kind: PieceKind| self.kinds[kind as usize];
        let queens = of(PieceKind::Queen);
        // A piece attacks this square if the same kind of piece standing here
        // would attack it. Pawns go the other way, so their colour flips.
        let found = attacks::pawn(colour.opponent(), square) & of(PieceKind::Pawn)
            | attacks::knight(square) & of(PieceKind::Knight)
            | attacks::king(square) & of(PieceKind::King)
            | attacks::bishop(square, occupied) & (of(PieceKind::Bishop) | queens)
            | attacks::rook(square, occupied) & (of(PieceKind::Rook) | queens);
        found & self.pieces_of(colour)
    }

    /// Whether neither side has the pieces to give checkmate, however badly the
    /// other plays. The rules call this a dead position, and it is a draw.
    ///
    /// Covers a lone king against a king with at most one knight or bishop,
    /// and any number of bishops that all stand on squares of one colour.
    #[must_use]
    pub fn has_insufficient_material(&self) -> bool {
        const DARK: Bitboard = Bitboard::from_bits(0xAA55_AA55_AA55_AA55);
        let of = |kind: PieceKind| self.kinds[kind as usize];
        let (knights, bishops) = (of(PieceKind::Knight), of(PieceKind::Bishop));
        let others = of(PieceKind::Pawn) | of(PieceKind::Rook) | of(PieceKind::Queen);
        let one_colour = (bishops & DARK).is_empty() || (bishops & !DARK).is_empty();
        others.is_empty()
            && (!(knights | bishops).has_several() || knights.is_empty() && one_colour)
    }

    /// The legal move that `text` names, if there is one.
    ///
    /// Castling can always be written as in Chess960, see
    /// [`chess960_text`](Self::chess960_text). As the king's own move it can
    /// be written only by a king on the e-file: elsewhere the same text may
    /// mean a step to the next square.
    #[must_use]
    pub fn find_move(&self, text: MoveText) -> Option<Move> {
        self.legal_moves().iter().copied().find(|&mv| {
            let plain = !matches!(mv.kind(), MoveKind::Castle(_)) || mv.from().file() == File::E;
            plain && mv.text() == text || self.chess960_text(mv) == text
        })
    }

    /// Castling on one side, if it is legal now.
    #[must_use]
    pub fn find_castling(&self, side: CastlingSide) -> Option<Move> {
        let moves = self.legal_moves();
        let castles = |mv: &Move| mv.kind() == MoveKind::Castle(side);
        moves.iter().copied().find(castles)
    }

    /// Whether a legal move is castling as only Chess960 knows it: with a king
    /// or a rook that did not start where it usually does.
    #[must_use]
    pub fn is_chess960_castling(&self, mv: Move) -> bool {
        let MoveKind::Castle(side) = mv.kind() else {
            return false;
        };
        let usual = match side {
            CastlingSide::King => File::H,
            CastlingSide::Queen => File::A,
        };
        let rook = self.castling.rook(self.side, side);
        mv.from().file() != File::E || rook.is_some_and(|rook| rook.file() != usual)
    }

    /// A legal move as UCI writes it in Chess960: castling is the king taking
    /// its own rook, which no other move can be. All others are as ever.
    #[must_use]
    pub const fn chess960_text(&self, mv: Move) -> MoveText {
        let mut text = mv.text();
        if let MoveKind::Castle(side) = mv.kind()
            && let Some(rook) = self.castling.rook(self.side, side)
        {
            text.to = rook;
        }
        text
    }

    /// What a legal move would change on the board. At most four things.
    pub fn changes(&self, mv: Move) -> impl Iterator<Item = Change> + use<> {
        let us = self.side;
        let (from, to) = (mv.from(), mv.to());
        let appears = |kind, square| Change {
            piece: Piece { colour: us, kind },
            square,
            appears: true,
        };
        let disappears = |square| {
            self.piece_on(square).map(|piece| Change {
                piece,
                square,
                appears: false,
            })
        };
        let kind = match mv.kind() {
            MoveKind::Promotion(promotion) => Some(promotion.kind()),
            _ => self.piece_on(from).map(|piece| piece.kind),
        };
        let (other, rook) = match mv.kind() {
            MoveKind::EnPassant => (disappears(from.with_file_of(to)), None),
            MoveKind::Castle(side) => {
                let arrival = appears(PieceKind::Rook, side.rook_to(us));
                let rook = self.castling.rook(us, side);
                (rook.and_then(disappears), Some(arrival))
            }
            _ => (disappears(to), None),
        };
        let arrival = kind.map(|kind| appears(kind, to));
        [disappears(from), other, arrival, rook]
            .into_iter()
            .flatten()
    }

    /// Plays a move.
    ///
    /// The move must come from [`legal_moves`](Self::legal_moves) on this same
    /// position. Any other move leaves a position that makes no sense, though
    /// never undefined behaviour. Test builds check for this.
    pub fn make(&mut self, mv: Move) -> Undo {
        let (from, to) = (mv.from(), mv.to());
        let us = self.side;
        let mut undo = Undo {
            captured: None,
            castling: self.castling,
            en_passant: self.en_passant,
            halfmove_clock: self.halfmove_clock,
            move_number: self.move_number,
            key: self.key,
        };
        if let Some(square) = self.en_passant.take() {
            self.key.toggle_en_passant(square.file());
        }

        undo.captured = match mv.kind() {
            MoveKind::EnPassant => self.take(from.with_file_of(to)),
            // In Chess960 the castling rook may stand there.
            MoveKind::Castle(_) => None,
            _ => self.take(to),
        };
        let moved = self.take(from);
        // Each may arrive where the other stood, so both leave first.
        let rook = match mv.kind() {
            MoveKind::Castle(side) => {
                let home = self.castling.rook(us, side);
                home.and_then(|home| self.take(home))
                    .map(|rook| (rook, side.rook_to(us)))
            }
            _ => None,
        };
        debug_assert!(
            moved.is_some_and(|piece| piece.colour == us),
            "{mv} moves no piece of the side to move"
        );
        if let Some(piece) = moved {
            let arriving = match mv.kind() {
                MoveKind::Promotion(promotion) => promotion.kind(),
                _ => piece.kind,
            };
            self.put(
                Piece {
                    colour: us,
                    kind: arriving,
                },
                to,
            );
            self.halfmove_clock = if piece.kind == PieceKind::Pawn || undo.captured.is_some() {
                0
            } else {
                self.halfmove_clock.saturating_add(1)
            };
        }
        if let Some((rook, square)) = rook {
            self.put(rook, square);
        }

        let king = moved.filter(|piece| piece.kind == PieceKind::King);
        self.key.toggle_castling(self.castling);
        self.castling = self
            .castling
            .after_move(from, to, king.map(|piece| piece.colour));
        self.key.toggle_castling(self.castling);

        if us == Colour::Black {
            self.move_number = self.move_number.saturating_add(1);
        }
        self.side = us.opponent();
        self.key.toggle_side();

        if mv.kind() == MoveKind::DoublePush {
            self.set_en_passant(attacks::between(from, to).first());
        }
        debug_assert!(self.is_consistent(), "{mv} left a broken position");
        undo
    }

    /// Passes the turn without moving: not a legal move, but a question a
    /// search may ask, namely how the other side would do with two moves in
    /// a row. Never in check. Take it back with [`unpass`](Self::unpass).
    pub fn pass(&mut self) -> Undo {
        debug_assert!(!self.in_check(), "passing in check");
        let undo = Undo {
            captured: None,
            castling: self.castling,
            en_passant: self.en_passant,
            halfmove_clock: self.halfmove_clock,
            move_number: self.move_number,
            key: self.key,
        };
        if let Some(square) = self.en_passant.take() {
            self.key.toggle_en_passant(square.file());
        }
        self.halfmove_clock = self.halfmove_clock.saturating_add(1);
        if self.side == Colour::Black {
            self.move_number = self.move_number.saturating_add(1);
        }
        self.side = self.side.opponent();
        self.key.toggle_side();
        undo
    }

    /// Takes back a [`pass`](Self::pass).
    pub fn unpass(&mut self, undo: Undo) {
        self.side = self.side.opponent();
        self.en_passant = undo.en_passant;
        self.halfmove_clock = undo.halfmove_clock;
        self.move_number = undo.move_number;
        self.key = undo.key;
    }

    /// Takes back a move, given what [`make`](Self::make) returned for it.
    pub fn unmake(&mut self, mv: Move, undo: Undo) {
        let (from, to) = (mv.from(), mv.to());
        let us = self.side.opponent();

        let rook = match mv.kind() {
            MoveKind::Castle(side) => {
                let home = undo.castling.rook(us, side);
                home.and_then(|home| Some((self.take(side.rook_to(us))?, home)))
            }
            _ => None,
        };
        if let Some(piece) = self.take(to) {
            let kind = match mv.kind() {
                MoveKind::Promotion(_) => PieceKind::Pawn,
                _ => piece.kind,
            };
            self.put(Piece { colour: us, kind }, from);
        }
        if let Some((rook, home)) = rook {
            self.put(rook, home);
        }
        if let Some(captured) = undo.captured {
            let square = match mv.kind() {
                MoveKind::EnPassant => from.with_file_of(to),
                _ => to,
            };
            self.put(captured, square);
        }

        self.side = us;
        self.castling = undo.castling;
        self.en_passant = undo.en_passant;
        self.halfmove_clock = undo.halfmove_clock;
        self.move_number = undo.move_number;
        self.key = undo.key;
        debug_assert!(self.is_consistent(), "taking back {mv} broke the position");
    }

    /// Records that a pawn has just passed over `square`, if the side to move
    /// can legally capture it there.
    ///
    /// Two positions that differ only in a right nobody can use are the same
    /// position under the repetition rule, so unusable rights are not kept.
    pub(crate) fn set_en_passant(&mut self, square: Option<Square>) {
        let usable = square.filter(|&target| {
            self.en_passant_capturers(target)
                .into_iter()
                .any(|from| self.en_passant_is_legal(from, target))
        });
        if let Some(target) = usable {
            self.en_passant = usable;
            self.key.toggle_en_passant(target.file());
        }
    }

    /// The pawns of the side to move that attack an en passant square.
    pub(crate) fn en_passant_capturers(&self, target: Square) -> Bitboard {
        attacks::pawn(self.side.opponent(), target) & self.pieces(self.side, PieceKind::Pawn)
    }

    /// Whether capturing en passant would leave the mover's king safe.
    ///
    /// Two pawns leave the board's lines at once, so this looks at the board
    /// as it would be after the capture.
    pub(crate) fn en_passant_is_legal(&self, from: Square, target: Square) -> bool {
        let victim = Bitboard::from(from.with_file_of(target));
        let occupied = self.occupied() ^ from.into() ^ victim | target.into();
        let attackers = self.attackers(self.king(self.side), self.side.opponent(), occupied);
        (attackers & !victim).is_empty()
    }

    /// Puts a piece on an empty square.
    pub(crate) fn put(&mut self, piece: Piece, square: Square) {
        self.board[square as usize] = Some(piece);
        self.kinds[piece.kind as usize] |= square.into();
        self.colours[piece.colour as usize] |= square.into();
        if piece.kind == PieceKind::King {
            self.kings[piece.colour as usize] = square;
        }
        self.key.toggle_piece(piece, square);
    }

    /// Takes whatever is on a square off the board.
    fn take(&mut self, square: Square) -> Option<Piece> {
        let piece = self.board[square as usize].take()?;
        self.kinds[piece.kind as usize] ^= square.into();
        self.colours[piece.colour as usize] ^= square.into();
        self.key.toggle_piece(piece, square);
        Some(piece)
    }

    /// The key worked out from nothing, rather than kept up to date.
    pub(crate) fn computed_key(&self) -> Key {
        let mut key = Key::ZERO;
        for square in Square::ALL {
            if let Some(piece) = self.piece_on(square) {
                key.toggle_piece(piece, square);
            }
        }
        key.toggle_castling(self.castling);
        if let Some(square) = self.en_passant {
            key.toggle_en_passant(square.file());
        }
        if self.side == Colour::Black {
            key.toggle_side();
        }
        key
    }

    /// Whether every redundant part of the position agrees with the rest.
    pub(crate) fn is_consistent(&self) -> bool {
        let mut kinds = [Bitboard::EMPTY; 6];
        let mut colours = [Bitboard::EMPTY; 2];
        for square in Square::ALL {
            if let Some(piece) = self.piece_on(square) {
                kinds[piece.kind as usize] |= square.into();
                colours[piece.colour as usize] |= square.into();
            }
        }
        let kings_agree = Colour::ALL
            .into_iter()
            .all(|colour| self.pieces(colour, PieceKind::King) == self.king(colour).into());
        kinds == self.kinds
            && colours == self.colours
            && kings_agree
            && self.key == self.computed_key()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn passing_and_taking_it_back_changes_nothing() {
        let mut position: Position = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
            .parse()
            .unwrap();
        let before = position.clone();
        let undo = position.pass();
        assert_eq!(position.side_to_move(), Colour::White);
        assert_eq!(position.en_passant(), None);
        assert_eq!(position.halfmove_clock(), 1);
        assert_ne!(position.key(), before.key());
        // The key is the one the same position would have if reached by moves.
        let reached: Position = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 1 2"
            .parse()
            .unwrap();
        assert_eq!(position.key(), reached.key());
        position.unpass(undo);
        assert_eq!(position, before);
    }

    fn play(position: &mut Position, text: &str) -> (Move, Undo) {
        let mv = position.find_move(text.parse().unwrap()).unwrap();
        (mv, position.make(mv))
    }

    #[test]
    fn start_matches_its_text() {
        let text = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        assert_eq!(Position::start(), text.parse().unwrap());
        assert_eq!(Position::start().to_string(), text);
        assert!(Position::start().is_consistent());
    }

    #[test]
    fn random_games_undo_exactly() {
        let mut rng = Rng::new(11);
        for _ in 0..40 {
            let mut position = Position::start();
            let mut history = Vec::new();
            for _ in 0..200 {
                let moves = position.legal_moves();
                let Some(&mv) = rng.choose(&moves) else {
                    break;
                };
                let before = position.clone();
                history.push((before, mv, position.make(mv)));
            }
            while let Some((before, mv, undo)) = history.pop() {
                position.unmake(mv, undo);
                assert_eq!(position, before);
            }
        }
    }

    #[test]
    fn changes_describe_the_move() {
        let mut rng = Rng::new(13);
        for _ in 0..60 {
            let mut position = Position::start();
            for _ in 0..200 {
                let moves = position.legal_moves();
                let Some(&mv) = rng.choose(&moves) else {
                    break;
                };
                let mut board = position.board;
                for change in position.changes(mv) {
                    let before = if change.appears {
                        None
                    } else {
                        Some(change.piece)
                    };
                    assert_eq!(board[change.square as usize], before, "{mv} in {position}");
                    board[change.square as usize] = change.appears.then_some(change.piece);
                }
                position.make(mv);
                assert_eq!(board, position.board, "{mv} to {position}");
            }
        }
    }

    #[test]
    fn same_position_by_another_route_has_the_same_key() {
        let mut first = Position::start();
        for text in ["g1f3", "g8f6", "b1c3"] {
            play(&mut first, text);
        }
        let mut second = Position::start();
        for text in ["b1c3", "g8f6", "g1f3"] {
            play(&mut second, text);
        }
        assert_eq!(first.key(), second.key());
        play(&mut first, "f6g8");
        assert_ne!(first.key(), second.key());
    }

    #[test]
    fn en_passant_is_kept_only_when_usable() {
        let mut position = Position::start();
        play(&mut position, "e2e4");
        assert_eq!(position.en_passant(), None);

        // The black pawn on d4 can capture on e3.
        let mut usable: Position = "4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1".parse().unwrap();
        play(&mut usable, "e2e4");
        assert_eq!(usable.en_passant(), Some(Square::E3));
        let (mv, _) = play(&mut usable, "d4e3");
        assert_eq!(mv.kind(), MoveKind::EnPassant);
        assert_eq!(usable.to_string(), "4k3/8/8/8/8/4p3/8/4K3 w - - 0 2");

        // Here the capture would open the fourth rank to the rook.
        let mut pinned: Position = "8/8/8/8/k2p3R/8/4P3/4K3 w - - 0 1".parse().unwrap();
        play(&mut pinned, "e2e4");
        assert_eq!(pinned.en_passant(), None);
    }

    #[test]
    fn castling_moves_the_rook() {
        let mut position: Position = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 3 9".parse().unwrap();
        let before = position.clone();
        let (white, undo_white) = play(&mut position, "e1c1");
        let (black, undo_black) = play(&mut position, "e8g8");
        assert_eq!(position.to_string(), "r4rk1/8/8/8/8/8/8/2KR3R w - - 5 10");
        position.unmake(black, undo_black);
        position.unmake(white, undo_white);
        assert_eq!(position, before);
    }

    #[test]
    fn castling_in_chess960_may_swap_or_stay() {
        for (before, text, after) in [
            // King and rook change places.
            (
                "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
                "f1g1",
                "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
            ),
            // The king is already there, and only the rook moves.
            (
                "4k3/8/8/8/8/8/8/1RK5 w B - 0 1",
                "c1b1",
                "4k3/8/8/8/8/8/8/2KR4 b - - 1 1",
            ),
            // The rook is already there, and only the king moves.
            (
                "3rk3/8/8/8/8/8/8/4K3 b d - 0 1",
                "e8d8",
                "2kr4/8/8/8/8/8/8/4K3 w - - 1 2",
            ),
        ] {
            let mut position: Position = before.parse().unwrap();
            let start = position.clone();
            let (mv, undo) = play(&mut position, text);
            assert!(matches!(mv.kind(), MoveKind::Castle(_)), "{mv:?}");
            assert_eq!(position.to_string(), after);
            position.unmake(mv, undo);
            assert_eq!(position, start);
            assert_eq!(start.chess960_text(mv).to_string(), text);
        }
    }

    #[test]
    fn a_step_and_castling_to_the_same_square_are_told_apart() {
        let position: Position = "4k3/8/8/8/8/8/8/5K1R w H - 0 1".parse().unwrap();
        let find = |text: &str| position.find_move(text.parse().unwrap()).unwrap();
        assert_eq!(find("f1g1").kind(), MoveKind::Quiet);
        assert_eq!(find("f1h1").kind(), MoveKind::Castle(CastlingSide::King));
        // From the e-file, both ways of writing it are understood.
        let position: Position = "4k3/8/8/8/8/8/8/4K2R w K - 0 1".parse().unwrap();
        for text in ["e1g1", "e1h1"] {
            let mv = position.find_move(text.parse().unwrap()).unwrap();
            assert_eq!(mv.kind(), MoveKind::Castle(CastlingSide::King));
        }
    }

    #[test]
    fn promotion_replaces_the_pawn() {
        let mut position: Position = "1n2k3/P7/8/8/8/8/8/4K3 w - - 7 1".parse().unwrap();
        play(&mut position, "a7b8r");
        assert_eq!(position.to_string(), "1R2k3/8/8/8/8/8/8/4K3 b - - 0 1");
        assert!(position.in_check());
        assert_eq!(position.checkers(), Square::B8.into());
    }

    #[test]
    fn dead_positions() {
        for (text, dead) in [
            ("4k3/8/8/8/8/8/8/4K3 w - - 0 1", true),
            ("4k3/8/8/8/8/8/8/4KN2 w - - 0 1", true),
            ("4k3/8/8/8/8/8/8/4KB2 w - - 0 1", true),
            // Bishops on f1 and c8 are both on light squares; on f8, dark.
            ("2b1k3/8/8/8/8/8/8/4KB2 w - - 0 1", true),
            ("4kb2/8/8/8/8/8/8/4KB2 w - - 0 1", false),
            ("4k3/8/8/8/8/8/8/4KNN1 w - - 0 1", false),
            ("4kn2/8/8/8/8/8/8/4KB2 w - - 0 1", false),
            ("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", false),
            ("4k3/8/8/8/8/8/8/R3K3 w - - 0 1", false),
            ("4k3/8/8/8/8/8/8/Q3K3 w - - 0 1", false),
        ] {
            let position: Position = text.parse().unwrap();
            assert_eq!(position.has_insufficient_material(), dead, "{text}");
        }
    }

    #[test]
    fn accessors() {
        let position: Position = "4k3/8/8/8/8/8/4P3/4K3 b - - 12 34".parse().unwrap();
        assert_eq!(position.side_to_move(), Colour::Black);
        assert_eq!(position.halfmove_clock(), 12);
        assert_eq!(position.move_number(), 34);
        assert_eq!(position.castling(), CastlingRights::NONE);
        assert_eq!(position.king(Colour::Black), Square::E8);
        assert_eq!(position.occupied().count(), 3);
        assert_ne!(position.key().value(), 0);
    }
}
