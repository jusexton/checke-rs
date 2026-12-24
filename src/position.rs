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

use lazy_static::lazy_static;
use regex::{Captures, Regex};
use thiserror::Error;

use crate::bitboard::{BitBoard, CellIter, MonoBitBoard};
use crate::board::{BoardState, Player};

/// Error returned when text or a number cannot be turned into a square or move.
#[derive(Debug, Error, PartialEq)]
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
#[derive(Copy, Clone, Debug, FromPrimitive, ToPrimitive, PartialEq)]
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
    /// Returns every square in order, from 1 to 32.
    pub fn iter() -> impl Iterator<Item = Self> {
        [
            Square::One,
            Square::Two,
            Square::Three,
            Square::Four,
            Square::Five,
            Square::Six,
            Square::Seven,
            Square::Eight,
            Square::Nine,
            Square::Ten,
            Square::Eleven,
            Square::Twelve,
            Square::Thirteen,
            Square::Fourteen,
            Square::Fifteen,
            Square::Sixteen,
            Square::Seventeen,
            Square::Eighteen,
            Square::Nineteen,
            Square::Twenty,
            Square::TwentyOne,
            Square::TwentyTwo,
            Square::TwentyThree,
            Square::TwentyFour,
            Square::TwentyFive,
            Square::TwentySix,
            Square::TwentySeven,
            Square::TwentyEight,
            Square::TwentyNine,
            Square::Thirty,
            Square::ThirtyOne,
            Square::ThirtyTwo,
        ]
        .iter()
        .copied()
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
        num::ToPrimitive::to_u8(self).unwrap()
    }
}

impl From<Square> for MonoBitBoard {
    fn from(value: Square) -> Self {
        let value = match value {
            Square::One => 0x4000000000000000,
            Square::Two => 0x1000000000000000,
            Square::Three => 0x400000000000000,
            Square::Four => 0x100000000000000,
            Square::Five => 0x80000000000000,
            Square::Six => 0x20000000000000,
            Square::Seven => 0x8000000000000,
            Square::Eight => 0x2000000000000,
            Square::Nine => 0x400000000000,
            Square::Ten => 0x100000000000,
            Square::Eleven => 0x40000000000,
            Square::Twelve => 0x10000000000,
            Square::Thirteen => 0x8000000000,
            Square::Fourteen => 0x2000000000,
            Square::Fifteen => 0x800000000,
            Square::Sixteen => 0x200000000,
            Square::Seventeen => 0x40000000,
            Square::Eighteen => 0x10000000,
            Square::Nineteen => 0x4000000,
            Square::Twenty => 0x1000000,
            Square::TwentyOne => 0x800000,
            Square::TwentyTwo => 0x200000,
            Square::TwentyThree => 0x80000,
            Square::TwentyFour => 0x20000,
            Square::TwentyFive => 0x4000,
            Square::TwentySix => 0x1000,
            Square::TwentySeven => 0x400,
            Square::TwentyEight => 0x100,
            Square::TwentyNine => 0x80,
            Square::Thirty => 0x20,
            Square::ThirtyOne => 0x8,
            Square::ThirtyTwo => 0x2,
        };
        MonoBitBoard::new(value).unwrap()
    }
}

impl TryFrom<u8> for Square {
    type Error = NotationError;

    /// Converts a number to its square representation.
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        num::FromPrimitive::from_u8(value).ok_or(NotationError::OutOfRange)
    }
}

impl TryFrom<&str> for Square {
    type Error = NotationError;

    /// Converts a number in string format to its square representation
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let value = text
            .parse::<u8>()
            .map_err(|_| NotationError::InvalidFormat)?;
        Square::try_from(value)
    }
}

impl TryFrom<MonoBitBoard> for Square {
    type Error = SquareConversionError;

    /// Converts the given [MonoBitBoard] to a [Square] instance. Results in an error when
    /// the given bitboard did not represent one of the 32 classical checker squares.
    fn try_from(bitboard: MonoBitBoard) -> Result<Self, Self::Error> {
        Square::iter()
            .find(|square| MonoBitBoard::from(*square) == bitboard)
            .ok_or(SquareConversionError)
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
/// use checke_rs::bitboard::MonoBitBoard;
/// use checke_rs::position::{Move, Square};
///
/// let jump = Move::from_notation("1x10").unwrap();
///
/// assert_eq!(jump, Move::from_squares(Square::One, Square::Ten));
/// assert_eq!(jump.capture(), Some(MonoBitBoard::from(Square::Six)));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    source: MonoBitBoard,
    destination: MonoBitBoard,
    capture: Option<MonoBitBoard>,
}

impl Move {
    /// Creates a move between two cells. No rules are checked.
    ///
    /// [Move::from_squares] is usually more convenient.
    pub fn new(source: MonoBitBoard, destination: MonoBitBoard) -> Self {
        let capture = Move::get_capture(source, destination);
        Move {
            source,
            destination,
            capture,
        }
    }

    fn get_capture(source: MonoBitBoard, destination: MonoBitBoard) -> Option<MonoBitBoard> {
        let mut distance = 0;
        let (mut source, destination) = if source > destination {
            (source, destination)
        } else {
            (destination, source)
        };

        while source != destination {
            source >>= 1;
            distance += 1;
        }

        let is_capture_move = distance > 9;
        match is_capture_move {
            true => {
                source <<= distance / 2;
                Some(source)
            }
            false => None,
        }
    }

    /// Creates a move between two squares. No rules are checked.
    pub fn from_squares(source: Square, destination: Square) -> Self {
        let source = MonoBitBoard::from(source);
        let destination = MonoBitBoard::from(destination);
        Move::new(source, destination)
    }

    /// Parses a single move from checkers notation.
    ///
    /// The format is the source number, a separator and the destination number, with no spaces
    /// or leading zeros. The separator is `-` or `x` (or `X`). It is not significant: whether a
    /// move captures depends only on the distance between the squares, so `"1x10"` and
    /// `"1-10"` are the same jump.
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
        lazy_static! {
            static ref CN_PATTERN: Regex =
                Regex::new(r"^([1-9]+[0-9]*)([-xX])([1-9]+[0-9]*)$").unwrap();
        }

        match CN_PATTERN.captures(text) {
            Some(captures) => Move::parse_captures(captures),
            None => Err(NotationError::InvalidFormat),
        }
    }

    fn parse_captures(captures: Captures) -> Result<Move, NotationError> {
        let source_text = captures.get(1).unwrap().as_str();
        let dest_text = captures.get(3).unwrap().as_str();

        let source = Square::try_from(source_text)?;
        let dest = Square::try_from(dest_text)?;

        Ok(Move::from_squares(source, dest))
    }

    /// Returns the cell the piece moves from.
    pub fn source(&self) -> MonoBitBoard {
        self.source
    }

    /// Returns the cell the piece moves to.
    pub fn destination(&self) -> MonoBitBoard {
        self.destination
    }

    /// Returns the cell that is jumped over, or `None` if the move is not a jump.
    ///
    /// This comes from the shape of the move alone, so it does not mean there is a piece there.
    /// The value is meaningless for moves that are neither a diagonal step nor a diagonal jump.
    pub fn capture(&self) -> Option<MonoBitBoard> {
        self.capture
    }

    /// Returns the source and destination together as one [BitBoard].
    ///
    /// XORing this with the moving player's pieces moves the piece. It does not include the
    /// captured cell.
    pub fn mask(&self) -> BitBoard {
        self.source | self.destination
    }
}

impl TryFrom<&str> for Move {
    type Error = NotationError;

    /// Converts a string slice representing checkers notation into a [Move] instance.
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Move::from_notation(text)
    }
}

impl From<(MonoBitBoard, MonoBitBoard)> for Move {
    /// Converts a tuple of [MonoBitBoard] into a [Move] instance.
    fn from(value: (MonoBitBoard, MonoBitBoard)) -> Self {
        Move::new(value.0, value.1)
    }
}

impl From<(Square, Square)> for Move {
    /// Converts a tuple of [Square] into a [Move] instance.
    fn from(value: (Square, Square)) -> Self {
        Move::from_squares(value.0, value.1)
    }
}

const RED_PIECE_MOVES: &[BitBoard; 32] = &[
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b01000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b01010000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00010100_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000101_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00010000_10100000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b01000100_00101000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00010001_00001010_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000100_00000010_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00100000_01000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_10001000_01010000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00100010_00010100_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00001000_00000101_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00010000_10100000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_01000100_00101000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00010001_00001010_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000100_00000010_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00100000_01000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_10001000_01010000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00100010_00010100_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00001000_00000101_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00010000_10100000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_01000100_00101000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00010001_00001010_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000100_00000010_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00100000_01000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_10001000_01010000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00100010_00010100_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00001000_00000101_00000000),
];

const BLACK_PIECE_MOVES: &[BitBoard; 32] = &[
    BitBoard::new(0b00000000_10100000_00010000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00101000_01000100_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00001010_00010001_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000010_00000100_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_01000000_00100000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_01010000_10001000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00010100_00100010_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000101_00001000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_10100000_00010000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00101000_01000100_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00001010_00010001_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000010_00000100_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_01000000_00100000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_01010000_10001000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00010100_00100010_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000101_00001000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_10100000_00010000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00101000_01000100_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00001010_00010001_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000010_00000100_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_01000000_00100000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_01010000_10001000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00010100_00100010),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000101_00001000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_10100000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00101000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00001010),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000010),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00000000_00000000_00000000),
];

const KING_MOVES: &[BitBoard; 32] = &[
    BitBoard::new(0b00000000_10100000_00010000_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00101000_01000100_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00001010_00010001_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00000010_00000100_00000000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b01000000_00000000_01000000_00100000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b01010000_00000000_01010000_10001000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00010100_00000000_00010100_00100010_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00000101_00000000_00000101_00001000_00000000_00000000_00000000_00000000),
    BitBoard::new(0b00010000_10100000_00000000_10100000_00010000_00000000_00000000_00000000),
    BitBoard::new(0b01000100_00101000_00000000_00101000_01000100_00000000_00000000_00000000),
    BitBoard::new(0b00010001_00001010_00000000_00001010_00010001_00000000_00000000_00000000),
    BitBoard::new(0b00000100_00000010_00000000_00000010_00000100_00000000_00000000_00000000),
    BitBoard::new(0b00000000_00100000_01000000_00000000_01000000_00100000_00000000_00000000),
    BitBoard::new(0b00000000_10001000_01010000_00000000_01010000_10001000_00000000_00000000),
    BitBoard::new(0b00000000_00100010_00010100_00000000_00010100_00100010_00000000_00000000),
    BitBoard::new(0b00000000_00001000_00000101_00000000_00000101_00001000_00000000_00000000),
    BitBoard::new(0b00000000_00000000_00010000_10100000_00000000_10100000_00010000_00000000),
    BitBoard::new(0b00000000_00000000_01000100_00101000_00000000_00101000_01000100_00000000),
    BitBoard::new(0b00000000_00000000_00010001_00001010_00000000_00001010_00010001_00000000),
    BitBoard::new(0b00000000_00000000_00000100_00000010_00000000_00000010_00000100_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00100000_01000000_00000000_01000000_00100000),
    BitBoard::new(0b00000000_00000000_00000000_10001000_01010000_00000000_01010000_10001000),
    BitBoard::new(0b00000000_00000000_00000000_00100010_00010100_00000000_00010100_00100010),
    BitBoard::new(0b00000000_00000000_00000000_00001000_00000101_00000000_00000101_00001000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00010000_10100000_00000000_10100000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_01000100_00101000_00000000_00101000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00010001_00001010_00000000_00001010),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000100_00000010_00000000_00000010),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00100000_01000000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_10001000_01010000_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00100010_00010100_00000000),
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_00001000_00000101_00000000),
];

/// Capable of generating all possible moves. The key different between [MoveGenerator]
/// and [MoveIter] is that [MoveIter] only yields valid moves in the context of the provided
/// [BoardState]. [MoveGenerator] blindly yields all the legal moves a particular piece can have.
struct MoveGenerator<'a> {
    board_state: &'a BoardState,
    player: Player,
}

impl<'a> MoveGenerator<'a> {
    /// Creates a new [MoveGenerator] instance given a [BoardState] reference and [Player].
    pub fn new(board_state: &'a BoardState, player: Player) -> Self {
        MoveGenerator {
            board_state,
            player,
        }
    }

    /// Provides an iterator of moves given a specific board cell.
    pub fn by_cell(&self, cell: MonoBitBoard) -> impl Iterator<Item = Move> {
        let inf_cell_iter = [cell].into_iter().cycle();
        let moves_by_cell = self.moves_by_cell(cell);
        inf_cell_iter.zip(moves_by_cell).map(Move::from)
    }

    fn moves_by_cell(&self, cell: MonoBitBoard) -> CellIter {
        self.get_move_bitboard(self.board_state, self.player, cell)
            .unwrap_or(&BitBoard::new(0))
            .used_cells()
    }

    fn get_move_bitboard(
        &self,
        board_state: &BoardState,
        player: Player,
        cell: MonoBitBoard,
    ) -> Option<&BitBoard> {
        let Ok(square) = Square::try_from(cell) else {
            return None;
        };

        let move_index = (square.to_number() - 1) as usize;
        let is_king = board_state.is_king(cell);

        match is_king {
            true => KING_MOVES.get(move_index),
            false => match player {
                Player::Red => RED_PIECE_MOVES.get(move_index),
                Player::Black => BLACK_PIECE_MOVES.get(move_index),
            },
        }
    }
}

/// The reason a move or turn was rejected.
///
/// The `Display` text of each error is suitable for logging or showing to a player.
#[derive(Debug, Error, PartialEq)]
pub enum MoveError {
    /// The value given could not be converted into a move or turn, such as malformed notation.
    #[error(
        "Move data was incorrectly formed. Ensure that the source and destination values are valid squares."
    )]
    InvalidConstruction,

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
    /// 1. [MoveError::InvalidConstruction]: the value is not a move.
    /// 2. [MoveError::NoPieceAtSource] or [MoveError::WrongPlayerPiece].
    /// 3. [MoveError::IllegalDestination] or [MoveError::DestinationOccupied].
    /// 4. [MoveError::InvalidCapture]: nothing to capture.
    /// 5. [MoveError::CaptureRequired]: a capture is available elsewhere.
    pub fn validate<T>(&self, m: T) -> Result<(), MoveError>
    where
        T: TryInto<Move>,
    {
        let m = m.try_into().map_err(|_| MoveError::InvalidConstruction)?;

        self.valid_piece_selection(&m)?;
        self.valid_destination(&m)?;

        if m.capture().is_none() && self.capture_available() {
            return Err(MoveError::CaptureRequired);
        }

        Ok(())
    }

    /// Returns true if the current player's piece on the given square is able to capture.
    pub(crate) fn can_capture(&self, cell: MonoBitBoard) -> bool {
        self.moves_from(cell).iter().any(|m| m.capture().is_some())
    }

    /// Returns the moves of the current player's piece on the given square, without requiring
    /// that a capture be taken if there is one.
    pub(crate) fn moves_from(&self, cell: MonoBitBoard) -> Vec<Move> {
        MoveGenerator::new(self.board_state, self.board_state.current_player)
            .by_cell(cell)
            .filter(|m| self.valid_destination(m).is_ok())
            .collect()
    }

    fn capture_available(&self) -> bool {
        self.board_state
            .current_player_pieces()
            .used_cells()
            .any(|cell| self.can_capture(cell))
    }

    fn valid_piece_selection(&self, m: &Move) -> Result<(), MoveError> {
        if !self.board_state.is_piece(m.source) {
            return Err(MoveError::NoPieceAtSource);
        }
        if !self.board_state.is_current_player_piece(m.source) {
            return Err(MoveError::WrongPlayerPiece);
        }
        Ok(())
    }

    fn valid_destination(&self, m: &Move) -> Result<(), MoveError> {
        let generator = MoveGenerator::new(self.board_state, self.board_state.current_player);
        let mut destinations = generator.by_cell(m.source).map(|m| m.destination);

        if destinations.all(|dest| dest != m.destination) {
            return Err(MoveError::IllegalDestination);
        }
        if self.board_state.all_pieces() & m.destination != 0 {
            return Err(MoveError::DestinationOccupied);
        }
        if let Some(piece) = m.capture()
            && !self.board_state.is_other_player_piece(piece)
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
/// use checke_rs::position::{MoveIter, Square};
///
/// let state = BoardState::default();
///
/// let mut movable: Vec<u8> = MoveIter::new(&state, state.current_player())
///     .map(|m| Square::try_from(m.source()).unwrap().to_number())
///     .collect();
/// movable.sort();
/// movable.dedup();
///
/// assert_eq!(movable, [9, 10, 11, 12]);
/// ```
///
/// # Listing complete turns
///
/// A computer opponent needs whole turns, including every jump of a multi-jump. One way to
/// build them is to extend each first move for as long as the board reports
/// [MoveError::IncompleteJump]:
///
/// ```
/// use checke_rs::board::{Board, BoardBuilder, Player};
/// use checke_rs::position::{Move, MoveError, MoveIter, Square};
/// use checke_rs::turn::Turn;
///
/// fn complete_turns(board: &mut Board) -> Vec<Vec<Move>> {
///     let state = board.current_state();
///     let first_moves: Vec<Move> = MoveIter::new(state, state.current_player()).collect();
///
///     let mut turns = Vec::new();
///     for first in first_moves {
///         extend(board, vec![first], &mut turns);
///     }
///     turns
/// }
///
/// fn extend(board: &mut Board, moves: Vec<Move>, turns: &mut Vec<Vec<Move>>) {
///     let turn = Turn::new(moves.clone()).unwrap();
///     match board.push_turn(turn).map(|_| ()) {
///         Ok(()) => {
///             board.pop_turn();
///             turns.push(moves);
///         }
///         Err(MoveError::IncompleteJump) => {
///             let landed = moves.last().unwrap().destination();
///             let from = Square::try_from(landed).unwrap();
///             for to in Square::iter() {
///                 let mut longer = moves.clone();
///                 longer.push(Move::from_squares(from, to));
///                 extend(board, longer, turns);
///             }
///         }
///         Err(_) => {}
///     }
/// }
///
/// let mut board = BoardBuilder::default()
///     .piece(Player::Black, Square::One)
///     .piece(Player::Red, Square::Six)
///     .piece(Player::Red, Square::Fifteen)
///     .build()
///     .unwrap();
///
/// let turns = complete_turns(&mut board);
///
/// assert_eq!(turns.len(), 1);
/// assert_eq!(turns[0].len(), 2);
/// ```
pub struct MoveIter<'a> {
    player_pieces: CellIter,
    piece_moves: std::vec::IntoIter<Move>,
    generator: MoveGenerator<'a>,
    validator: MoveValidator<'a>,
}

impl<'a> MoveIter<'a> {
    /// Creates an iterator over the given player's legal moves. Pass
    /// [BoardState::current_player]; the opponent has no legal moves until it is their turn.
    pub fn new(board_state: &'a BoardState, player: Player) -> Self {
        let player_pieces = board_state.pieces_by_player(player).used_cells();
        let generator = MoveGenerator::new(board_state, player);
        let validator = MoveValidator::new(board_state);

        MoveIter {
            player_pieces,
            piece_moves: Vec::new().into_iter(),
            generator,
            validator,
        }
    }
}

impl<'a> Iterator for MoveIter<'a> {
    type Item = Move;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let validator = &self.validator;
            let next_move = self
                .piece_moves
                .find(|m| validator.validate(m.clone()).is_ok());
            if next_move.is_some() {
                return next_move;
            }

            let piece = self.player_pieces.next()?;
            self.piece_moves = self
                .generator
                .by_cell(piece)
                .collect::<Vec<_>>()
                .into_iter();
        }
    }
}
