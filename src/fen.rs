//! Single positions written as text, in the FEN format used by checkers programs.
//!
//! A position lists whose turn it is, then each side's pieces: `"B:W18,K10:B12,16"`. `B` is
//! black and `W` is the side this library calls red. A `K` marks a king.
//!
//! ```
//! use checke_rs::board::{BoardState, Player};
//!
//! let state: BoardState = "W:W18,K10:B12,16".parse()?;
//! assert_eq!(state.current_player(), Player::Red);
//! assert_eq!(state.to_fen(), "W:WK10,18:B12,16");
//! # Ok::<(), checke_rs::fen::FenError>(())
//! ```
//!
//! FEN holds a single position. To save a game with its history see [pdn](crate::pdn). Ranges of
//! squares such as `1-12` are not supported.

use std::str::FromStr;

use thiserror::Error;

use crate::bitboard::{BitBoard, MonoBitBoard};
use crate::board::{BoardCreationError, BoardState, Player};
use crate::position::{NotationError, Square};

/// Why text could not be read as a position.
#[derive(Copy, Clone, Debug, Error, PartialEq, Eq)]
pub enum FenError {
    /// The text is not three `:` separated parts: the player to move and both sides' pieces.
    #[error("A position must be written as turn, pieces and pieces, separated by colons.")]
    InvalidFormat,

    /// A square could not be parsed.
    #[error(transparent)]
    InvalidSquare(#[from] NotationError),

    /// The text was understood but no game could be played from the position.
    #[error(transparent)]
    InvalidPosition(#[from] BoardCreationError),
}

fn letter(player: Player) -> char {
    match player {
        Player::Black => 'B',
        Player::Red => 'W',
    }
}

fn player(letter: &str) -> Result<Player, FenError> {
    match letter {
        "B" => Ok(Player::Black),
        "W" => Ok(Player::Red),
        _ => Err(FenError::InvalidFormat),
    }
}

impl BoardState {
    /// Writes the position as FEN. See the [fen module](crate::fen) for the format.
    pub fn to_fen(&self) -> String {
        let pieces = |side: Player| {
            let squares: Vec<String> = self
                .squares()
                .filter_map(|(square, piece)| {
                    let piece = piece.filter(|piece| piece.player == side)?;
                    let king = if piece.is_king { "K" } else { "" };
                    Some(format!("{king}{square}"))
                })
                .collect();
            format!("{}{}", letter(side), squares.join(","))
        };

        format!(
            "{}:{}:{}",
            letter(self.current_player()),
            pieces(Player::Red),
            pieces(Player::Black)
        )
    }
}

/// Reads a position written as FEN.
impl FromStr for BoardState {
    type Err = FenError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        let text = text.strip_suffix('.').unwrap_or(text);
        let parts: Vec<&str> = text.split(':').collect();
        let [turn, first, second] = parts[..] else {
            return Err(FenError::InvalidFormat);
        };

        let mut state = BoardState::empty();
        state.current_player = player(turn)?;

        let mut previous_side = None;
        for part in [first, second] {
            let (side, squares) = part.split_at_checked(1).ok_or(FenError::InvalidFormat)?;
            let side = player(side)?;
            if previous_side.replace(side) == Some(side) {
                return Err(FenError::InvalidFormat);
            }

            for entry in squares.split(',').filter(|_| !squares.is_empty()) {
                let (number, is_king) = match entry.strip_prefix('K') {
                    Some(number) => (number, true),
                    None => (entry, false),
                };
                let cell = MonoBitBoard::from(Square::try_from(number)?);
                if state.is_piece(cell) {
                    return Err(BoardCreationError::DuplicateAssignments.into());
                }
                add(
                    match side {
                        Player::Red => &mut state.red_pieces,
                        Player::Black => &mut state.black_pieces,
                    },
                    cell,
                );
                if is_king {
                    add(&mut state.kings, cell);
                }
            }
        }

        state.check()?;
        Ok(state)
    }
}

fn add(set: &mut BitBoard, cell: MonoBitBoard) {
    *set = *set | cell;
}
