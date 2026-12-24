//! # checke-rs
//!
//! A checkers engine for American checkers (English draughts). It keeps track of the board,
//! validates every turn against the rules and decides when a game is won or drawn. It also
//! includes a computer opponent.
//!
//! The engine does not draw a user interface. That is left to your application.
//!
//! # Quick start
//!
//! ```
//! use checke_rs::board::{Board, BoardStatus, Player};
//!
//! // Pieces are in their starting positions and black moves first.
//! let mut board = Board::default();
//! assert_eq!(board.current_state().current_player(), Player::Black);
//!
//! // Play turns using checkers notation. Illegal turns return an error.
//! board.push_turn("11-15")?;
//! board.push_turn("23-19")?;
//! assert!(board.push_turn("1-32").is_err());
//!
//! assert_eq!(board.status(), BoardStatus::OnGoing);
//!
//! // Undo the last turn.
//! board.pop_turn();
//! assert_eq!(board.current_state().current_player(), Player::Red);
//! # Ok::<(), checke_rs::position::MoveError>(())
//! ```
//!
//! # Square numbering
//!
//! Only the 32 dark squares are used. They are numbered the standard way, seen here with black's
//! side at the top:
//!
//! ```text
//!   .   1   .   2   .   3   .   4
//!   5   .   6   .   7   .   8   .
//!   .   9   .  10   .  11   .  12
//!  13   .  14   .  15   .  16   .
//!   .  17   .  18   .  19   .  20
//!  21   .  22   .  23   .  24   .
//!   .  25   .  26   .  27   .  28
//!  29   .  30   .  31   .  32   .
//! ```
//!
//! Black starts on squares 1-12 and moves down the diagram. Red starts on squares 21-32 and moves
//! up.
//!
//! # Rules enforced
//!
//! * A piece moves one square diagonally forward. A king may also move backward.
//! * A capture jumps diagonally over an adjacent enemy piece onto an empty square.
//! * Captures are mandatory, but you may choose which one to make.
//! * A piece that can keep capturing after a jump must do so in the same turn.
//! * A piece is crowned on reaching the far row, which ends its turn.
//! * A player with no legal move loses.
//! * Games can be drawn by a move limit or repetition. See [`board::DrawRules`].
//!
//! # Turns and moves
//!
//! A [`position::Move`] is one step or one jump. A [`turn::Turn`] is what a player does before
//! the opponent plays: either a single step, or a chain of one or more jumps by the same piece.
//! In notation, the jumps of a chain are separated by commas, as in `"1x10,10x19"`.
//!
//! # Finding your way around
//!
//! | Module | Start here for |
//! |---|---|
//! | [`board`] | Playing games: [`board::Board`], [`board::BoardBuilder`] and game status |
//! | [`turn`] | Describing what a player does in a turn |
//! | [`position`] | Squares, moves, move validation and move listing |
//! | [`ai`] | Playing against the computer: [`ai::Ai`] |
//! | [`fen`] | Reading and writing single positions |
//! | [`pdn`] | Saving and loading whole games |
//!
//! # Serialization
//!
//! Enable the `serde` feature to serialize boards, positions, turns and related types.
//! | [`bitboard`] | The compact sets of squares returned by board queries |

#![warn(missing_docs)]

pub mod ai;
pub mod bitboard;
pub mod board;
pub mod fen;
mod movegen;
pub mod pdn;
pub mod position;
#[cfg(feature = "serde")]
mod serde_impls;
pub mod turn;

// Compiles and runs the README examples as part of `cargo test`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
