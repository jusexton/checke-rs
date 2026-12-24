//! Squares, moves and the rules for single moves.
//!
//! * [Square] names the 32 playable squares. The [crate documentation](crate#square-numbering)
//!   shows where each one is.
//! * [Move] is one step or one jump from a square to another.
//! * [MoveValidator] explains whether a particular move is legal in a position.
//! * [MoveIter] lists the legal moves in a position.
//!
//! To play a game you normally only need [Board](crate::board::Board). The validator and
//! iterator are useful for things such as highlighting the pieces a player can move.

use std::convert::Infallible;
use std::fmt;
use std::num::IntErrorKind;

use thiserror::Error;

use crate::bitboard::{BitBoard, MonoBitBoard};
use crate::board::{BoardState, Player};
use crate::movegen;

/// Error returned when text or a number cannot be turned into a square or move.
#[derive(Copy, Clone, Debug, Error, PartialEq, Eq)]
pub enum NotationError {
    /// The text is not shaped like a square number or a move.
    #[error("Provided value did not conform to a valid checkers notation format.")]
    InvalidFormat,

    /// A square number is not between 1 and 32.
    #[error("Provided value operates outside the realm of a classical checkers board.")]
    OutOfRange,
}

/// Error returned when a [MonoBitBoard] is not on one of the 32 playable squares.
#[derive(Debug, Error)]
#[error("Square could not be converted")]
pub struct SquareConversionError;

/// One of the 32 playable squares, numbered as in standard checkers notation.
///
/// See the [board diagram](crate#square-numbering) for where each square is.
///
/// A square can be created from its number as a `u8` or a string, and converts into a
/// [MonoBitBoard] for querying a [BoardState].
///
/// ```
/// use checke_rs::bitboard::MonoBitBoard;
/// use checke_rs::position::{NotationError, Square};
///
/// assert_eq!(Square::try_from(11u8), Ok(Square::Eleven));
/// assert_eq!(Square::try_from("11"), Ok(Square::Eleven));
/// assert_eq!(Square::try_from(33u8), Err(NotationError::OutOfRange));
///
/// // To a bitboard and back again.
/// let cell = MonoBitBoard::from(Square::Eleven);
/// assert_eq!(Square::try_from(cell).unwrap(), Square::Eleven);
/// ```
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
// Each variant is simply the square with that number.
#[allow(missing_docs)]
pub enum Square {
    One = 1,
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Eleven = 11,
    Twelve = 12,
    Thirteen = 13,
    Fourteen = 14,
    Fifteen = 15,
    Sixteen = 16,
    Seventeen = 17,
    Eighteen = 18,
    Nineteen = 19,
    Twenty = 20,
    TwentyOne = 21,
    TwentyTwo = 22,
    TwentyThree = 23,
    TwentyFour = 24,
    TwentyFive = 25,
    TwentySix = 26,
    TwentySeven = 27,
    TwentyEight = 28,
    TwentyNine = 29,
    Thirty = 30,
    ThirtyOne = 31,
    ThirtyTwo = 32,
}

impl Square {
    /// Every square in order, from 1 to 32.
    #[rustfmt::skip]
    pub const ALL: [Square; 32] = {
        use Square::*;
        [
            One, Two, Three, Four, Five, Six, Seven, Eight,
            Nine, Ten, Eleven, Twelve, Thirteen, Fourteen, Fifteen, Sixteen,
            Seventeen, Eighteen, Nineteen, Twenty, TwentyOne, TwentyTwo, TwentyThree, TwentyFour,
            TwentyFive, TwentySix, TwentySeven, TwentyEight, TwentyNine, Thirty, ThirtyOne,
            ThirtyTwo,
        ]
    };

    /// Returns every square in order, from 1 to 32.
    pub fn iter() -> impl Iterator<Item = Self> {
        Square::ALL.into_iter()
    }

    // The square on a row and column of the 8x8 board, if that cell is a dark one.
    fn at(row: usize, column: usize) -> Option<Square> {
        ((row + column) % 2 == 1).then(|| Square::ALL[row * 4 + column / 2])
    }

    /// Returns the row of the square on the 8x8 board, from 0 (squares 1-4) to 7 (squares
    /// 29-32), matching the [board diagram](crate#square-numbering) from top to bottom.
    pub fn row(&self) -> usize {
        usize::from(self.to_number() - 1) / 4
    }

    /// Returns the column of the square on the 8x8 board, from 0 to 7, matching the
    /// [board diagram](crate#square-numbering) from left to right.
    ///
    /// ```
    /// use checke_rs::position::Square;
    ///
    /// assert_eq!((Square::One.row(), Square::One.column()), (0, 1));
    /// assert_eq!((Square::Five.row(), Square::Five.column()), (1, 0));
    /// ```
    pub fn column(&self) -> usize {
        let index_in_row = usize::from(self.to_number() - 1) % 4;
        // Even rows start with a light square.
        let offset = 1 - self.row() % 2;
        index_in_row * 2 + offset
    }

    /// Returns the square's number, from 1 to 32.
    ///
    /// ```
    /// use checke_rs::position::Square;
    ///
    /// assert_eq!(Square::TwentyOne.to_number(), 21);
    /// ```
    pub fn to_number(&self) -> u8 {
        *self as u8
    }
}

/// Writes the square's number.
impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_number().fmt(f)
    }
}

impl From<Square> for MonoBitBoard {
    fn from(value: Square) -> Self {
        MonoBitBoard::from_bit(1 << (63 - (value.row() * 8 + value.column())))
    }
}

impl TryFrom<u8> for Square {
    type Error = NotationError;

    /// Converts a number to its square representation.
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        usize::from(value)
            .checked_sub(1)
            .and_then(|index| Square::ALL.get(index).copied())
            .ok_or(NotationError::OutOfRange)
    }
}

impl TryFrom<&str> for Square {
    type Error = NotationError;

    /// Converts a number in string format to its square representation
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let value = text.parse::<u8>().map_err(|error| match error.kind() {
            IntErrorKind::PosOverflow => NotationError::OutOfRange,
            _ => NotationError::InvalidFormat,
        })?;
        Square::try_from(value)
    }
}

impl TryFrom<MonoBitBoard> for Square {
    type Error = SquareConversionError;

    /// Converts the given [MonoBitBoard] to a [Square] instance. Results in an error when
    /// the given bitboard did not represent one of the 32 classical checker squares.
    fn try_from(bitboard: MonoBitBoard) -> Result<Self, Self::Error> {
        let bit = bitboard.bits().trailing_zeros() as usize;
        Square::at((63 - bit) / 8, 7 - bit % 8).ok_or(SquareConversionError)
    }
}

/// One step or one jump, from a source square to a destination square.
///
/// A `Move` does not know about any board, so creating one says nothing about whether it is
/// legal. Check it with [MoveValidator] or play it with
/// [Board::push_turn](crate::board::Board::push_turn). A multi-jump is several moves in one
/// [Turn](crate::turn::Turn).
///
/// ```
/// use checke_rs::position::{Move, Square};
///
/// let jump = Move::from_notation("1x10").unwrap();
///
/// assert_eq!(jump, Move::from_squares(Square::One, Square::Ten));
/// assert_eq!(jump.capture(), Some(Square::Six));
/// assert_eq!(jump.to_string(), "1x10");
/// ```
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    source: Square,
    destination: Square,
}

impl Move {
    /// Creates a move between two squares. No rules are checked.
    pub fn from_squares(source: Square, destination: Square) -> Self {
        Move {
            source,
            destination,
        }
    }

    /// Parses a single move from checkers notation.
    ///
    /// The format is the source number, a separator and the destination number, with no spaces
    /// or leading zeros. The separator is `-` or `x` (or `X`). It is not significant: whether a
    /// move captures depends only on the squares, so `"1x10"` and `"1-10"` are the same jump.
    ///
    /// # Errors
    ///
    /// * [NotationError::InvalidFormat] if the text is not in this format.
    /// * [NotationError::OutOfRange] if a number is not a square.
    ///
    /// ```
    /// use checke_rs::position::{Move, NotationError};
    ///
    /// assert!(Move::from_notation("11-15").is_ok());
    /// assert_eq!(
    ///     Move::from_notation("11 - 15"),
    ///     Err(NotationError::InvalidFormat)
    /// );
    /// assert_eq!(Move::from_notation("32-33"), Err(NotationError::OutOfRange));
    /// ```
    pub fn from_notation(text: &str) -> Result<Self, NotationError> {
        let is_number = |part: &str| {
            !part.is_empty() && !part.starts_with('0') && part.bytes().all(|b| b.is_ascii_digit())
        };
        let (source, destination) = text
            .split_once(['-', 'x', 'X'])
            .filter(|(source, destination)| is_number(source) && is_number(destination))
            .ok_or(NotationError::InvalidFormat)?;

        Ok(Move::from_squares(
            Square::try_from(source)?,
            Square::try_from(destination)?,
        ))
    }

    /// Returns the square the piece moves from.
    pub fn source(&self) -> Square {
        self.source
    }

    /// Returns the square the piece moves to.
    pub fn destination(&self) -> Square {
        self.destination
    }

    /// Returns the square that is jumped over, or `None` if the move is not a diagonal jump.
    ///
    /// This comes from the shape of the move alone, so it does not mean there is a piece there.
    pub fn capture(&self) -> Option<Square> {
        let (from, to) = (self.source, self.destination);
        if from.row().abs_diff(to.row()) != 2 || from.column().abs_diff(to.column()) != 2 {
            return None;
        }
        Square::at(
            (from.row() + to.row()) / 2,
            (from.column() + to.column()) / 2,
        )
    }

    /// Returns the source and destination together as one [BitBoard].
    ///
    /// XORing this with the moving player's pieces moves the piece. It does not include the
    /// captured cell.
    pub fn mask(&self) -> BitBoard {
        MonoBitBoard::from(self.source) | MonoBitBoard::from(self.destination)
    }
}

/// Writes the move in checkers notation, with `x` for jumps: `"11-15"` or `"1x10"`.
impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let separator = if self.capture().is_some() { 'x' } else { '-' };
        write!(f, "{}{separator}{}", self.source, self.destination)
    }
}

impl TryFrom<&str> for Move {
    type Error = NotationError;

    /// Converts a string slice representing checkers notation into a [Move] instance.
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Move::from_notation(text)
    }
}

impl From<(Square, Square)> for Move {
    /// Converts a tuple of [Square] into a [Move] instance.
    fn from(value: (Square, Square)) -> Self {
        Move::from_squares(value.0, value.1)
    }
}

/// The reason a move or turn was rejected.
///
/// The `Display` text of each error is suitable for logging or showing to a player.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum MoveError {
    /// The notation given for a move or turn could not be parsed.
    #[error(transparent)]
    InvalidNotation(#[from] NotationError),

    /// The source square is empty.
    #[error("A piece did not exist at the provided source square.")]
    NoPieceAtSource,

    /// The source square holds the opponent's piece.
    #[error(
        "The selected piece to move did not belong to the player color that was allowed to move."
    )]
    WrongPlayerPiece,

    /// The piece cannot travel that way: not a diagonal step or jump, or backward for an
    /// uncrowned piece.
    #[error(
        "The provided destination was illegal. The selected piece can not legally move to the provided destination."
    )]
    IllegalDestination,

    /// The game has already been won or drawn.
    #[error("Moves can no longer be made on a board that been completed.")]
    GameConcluded,

    /// The destination square is not empty.
    #[error("The destination was already occupied by a player piece.")]
    DestinationOccupied,

    /// A jump passes over an empty square or a friendly piece.
    #[error("A capture move must jump a square containing an enemy piece.")]
    InvalidCapture,

    /// A non-capturing move was tried while the player can capture.
    #[error("A capture is available and must be taken.")]
    CaptureRequired,

    /// The turn has no moves.
    #[error("A turn must contain at least one move.")]
    EmptyTurn,

    /// A turn has a move that cannot follow the one before it. Only a jump can follow a jump,
    /// it must be made by the same piece, and nothing can follow crowning.
    #[error("Only further captures by the same uncrowned piece can follow a capture.")]
    IllegalContinuation,

    /// The turn stops while the jumping piece can still capture.
    #[error("The jumping piece can still capture and must continue.")]
    IncompleteJump,
}

// Lets values that always convert into a move or turn be passed where errors are expected.
impl From<Infallible> for MoveError {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

/// Checks whether a single move is legal for the current player of a [BoardState].
///
/// This looks at one move in one position. It does not check that a whole turn is complete or
/// whether the game has been drawn; [Board::push_turn](crate::board::Board::push_turn) does.
///
/// ```
/// use checke_rs::board::BoardState;
/// use checke_rs::position::{MoveError, MoveValidator};
///
/// let state = BoardState::default();
/// let validator = MoveValidator::new(&state);
///
/// assert_eq!(validator.validate("11-15"), Ok(()));
/// assert_eq!(validator.validate("23-19"), Err(MoveError::WrongPlayerPiece));
/// ```
pub struct MoveValidator<'a> {
    board_state: &'a BoardState,
}

impl<'a> MoveValidator<'a> {
    /// Creates a validator for the given position.
    pub fn new(board_state: &'a BoardState) -> Self {
        MoveValidator { board_state }
    }

    /// Returns `Ok` if the current player may make this move.
    ///
    /// The move can be a [Move], notation such as `"11-15"`, or a `(source, destination)` pair
    /// of [Square]s.
    ///
    /// # Errors
    ///
    /// Returns the first problem found, checked in this order:
    ///
    /// 1. [MoveError::InvalidNotation]: the text is not a move.
    /// 2. [MoveError::NoPieceAtSource] or [MoveError::WrongPlayerPiece].
    /// 3. [MoveError::IllegalDestination] or [MoveError::DestinationOccupied].
    /// 4. [MoveError::InvalidCapture]: nothing to capture.
    /// 5. [MoveError::CaptureRequired]: a capture is available elsewhere.
    pub fn validate<T>(&self, m: T) -> Result<(), MoveError>
    where
        T: TryInto<Move>,
        T::Error: Into<MoveError>,
    {
        let m: Move = m.try_into().map_err(Into::into)?;

        self.valid_piece_selection(&m)?;
        self.valid_destination(&m)?;

        if m.capture().is_none() && movegen::has_capture(self.board_state) {
            return Err(MoveError::CaptureRequired);
        }

        Ok(())
    }

    fn valid_piece_selection(&self, m: &Move) -> Result<(), MoveError> {
        let source = MonoBitBoard::from(m.source);
        if !self.board_state.is_piece(source) {
            return Err(MoveError::NoPieceAtSource);
        }
        if !self.board_state.is_current_player_piece(source) {
            return Err(MoveError::WrongPlayerPiece);
        }
        Ok(())
    }

    fn valid_destination(&self, m: &Move) -> Result<(), MoveError> {
        let source = MonoBitBoard::from(m.source);
        let destination = MonoBitBoard::from(m.destination);
        let reach = movegen::reach(
            source,
            self.board_state.current_player,
            self.board_state.is_king(source),
        );

        if !reach.contains(destination) {
            return Err(MoveError::IllegalDestination);
        }
        if self.board_state.is_piece(destination) {
            return Err(MoveError::DestinationOccupied);
        }
        if let Some(piece) = m.capture()
            && !self
                .board_state
                .is_other_player_piece(MonoBitBoard::from(piece))
        {
            return Err(MoveError::InvalidCapture);
        }

        Ok(())
    }
}

/// Iterator over the legal moves in a position.
///
/// * Each item is a single move. For a multi-jump only the first jump is listed.
/// * Because captures are mandatory, if any capture exists then only captures are listed.
/// * Only the current player has legal moves: asking for the other player yields nothing.
/// * Draw rules are not considered, since a [BoardState] has no history.
///
/// # Listing the pieces that can move
///
/// ```
/// use checke_rs::board::BoardState;
/// use checke_rs::position::MoveIter;
///
/// let state = BoardState::default();
///
/// let mut movable: Vec<u8> = MoveIter::new(&state, state.current_player())
///     .map(|m| m.source().to_number())
///     .collect();
/// movable.sort();
/// movable.dedup();
///
/// assert_eq!(movable, [9, 10, 11, 12]);
/// ```
///
/// For complete turns, including every jump of a multi-jump, use
/// [BoardState::legal_turns].
pub struct MoveIter {
    moves: std::vec::IntoIter<Move>,
}

impl MoveIter {
    /// Creates an iterator over the given player's legal moves. Pass
    /// [BoardState::current_player]; the opponent has no legal moves until it is their turn.
    pub fn new(board_state: &BoardState, player: Player) -> Self {
        let moves = if player == board_state.current_player() {
            movegen::moves(board_state)
        } else {
            Vec::new()
        };

        MoveIter {
            moves: moves.into_iter(),
        }
    }
}

impl Iterator for MoveIter {
    type Item = Move;

    fn next(&mut self) -> Option<Self::Item> {
        self.moves.next()
    }
}
