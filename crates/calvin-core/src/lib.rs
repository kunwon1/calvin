// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of chess.
//!
//! This crate knows how the pieces move and nothing about which moves are
//! good. It has no dependencies and no `unsafe` code.
//!
//! ```
//! use calvin_core::Position;
//!
//! let mut position = Position::start();
//! assert_eq!(position.legal_moves().len(), 20);
//!
//! let e4 = position.find_move("e2e4".parse()?).ok_or("illegal move")?;
//! position.make(e4);
//! assert_eq!(
//!     position.to_string(),
//!     "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub mod attacks;
mod bitboard;
mod castling;
mod fen;
pub mod magic;
mod magic_numbers;
mod movegen;
mod moves;
mod perft;
mod piece;
mod position;
mod rng;
mod square;
mod zobrist;

pub use bitboard::{Bitboard, Squares};
pub use castling::{CastlingRights, CastlingSide};
pub use fen::FenError;
pub use moves::{Move, MoveKind, MoveList, MoveText, ParseMoveError};
pub use perft::perft;
pub use piece::{Colour, Piece, PieceKind, PromotionPiece};
pub use position::{Change, Position, Undo};
pub use rng::Rng;
pub use square::{File, ParseSquareError, Rank, Square};
pub use zobrist::Key;
