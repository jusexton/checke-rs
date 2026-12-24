//! Sets of board cells stored as the bits of a `u64`.
//!
//! Board queries such as [BoardState::black_pieces](crate::board::BoardState::black_pieces)
//! return a [BitBoard]. A [MonoBitBoard] is a set of exactly one cell, used to ask about a single
//! square. You do not need to know the bit layout for either: convert from a
//! [Square](crate::position::Square) and back.
//!
//! ```
//! use checke_rs::board::BoardState;
//! use checke_rs::position::Square;
//!
//! // Which squares hold black pieces?
//! let state = BoardState::default();
//! let mut squares: Vec<u8> = state
//!     .black_pieces()
//!     .used_cells()
//!     .map(|cell| Square::try_from(cell).unwrap().to_number())
//!     .collect();
//! squares.sort();
//!
//! assert_eq!(squares, (1..=12).collect::<Vec<u8>>());
//! ```
//!
//! # Bit layout
//!
//! All 64 cells of the board have a bit, including the 32 light squares that are never used.
//! Each byte is a row, and the most significant byte is the row holding squares 1-4. Within a
//! byte, the most significant bit is the left edge of the
//! [board diagram](crate#square-numbering). So square 1 is bit 62 and square 32 is bit 1.

use std::ops::{BitAnd, BitOr, BitXor, BitXorAssign, Range, ShlAssign, ShrAssign};

use thiserror::Error;

/// Every even-numbered bit.
///
/// Despite the name, this is **not** the set of dark (playable) squares. It selects alternating
/// columns, which includes squares 1-4, 9-12, 17-20 and 25-28 along with 16 unused cells.
pub const BLACK_SQUARES: BitBoard = BitBoard(0x5555555555555555);

/// Every odd-numbered bit.
///
/// Despite the name, this is **not** the set of light squares. It selects alternating columns,
/// which includes squares 5-8, 13-16, 21-24 and 29-32 along with 16 unused cells.
pub const WHITE_SQUARES: BitBoard = BitBoard(0xAAAAAAAAAAAAAAAA);

/// The four corner cells of the 8x8 board.
pub const CORNER_SQUARES: BitBoard = BitBoard(0x8100000000000081);

/// The left column of the [board diagram](crate#square-numbering).
pub const LEFT_SQUARES: BitBoard = BitBoard(0x8080808080808080);

/// The right column of the [board diagram](crate#square-numbering).
pub const RIGHT_SQUARES: BitBoard = BitBoard(0x101010101010101);

/// The left and right columns together.
pub const LEFT_AND_RIGHT_SQUARES: BitBoard = BitBoard(0x8181818181818181);

/// The top row, which holds squares 1-4.
pub const TOP_SQUARES: BitBoard = BitBoard(0xFF00000000000000);

/// The bottom row, which holds squares 29-32.
pub const BOTTOM_SQUARES: BitBoard = BitBoard(0x00000000000000FF);

/// The top and bottom rows together.
pub const TOP_AND_BOTTOM_SQUARES: BitBoard = BitBoard(0xFF000000000000FF);

/// A set of board cells, one bit per cell. See the [module documentation](self) for the layout.
///
/// Sets can be combined with `&` (intersection), `|` (union) and `^` (cells in exactly one of
/// the two), and compared with each other, with a [MonoBitBoard] or with a `u64`.
///
/// ```
/// use checke_rs::bitboard::{BitBoard, MonoBitBoard};
/// use checke_rs::position::Square;
///
/// let one = MonoBitBoard::from(Square::One);
/// let two = MonoBitBoard::from(Square::Two);
/// let both: BitBoard = one | two;
///
/// assert!(both.contains(one));
/// assert_eq!(both.used_cells().count(), 2);
/// assert_eq!(both ^ (one | one), two);
/// ```
#[derive(Copy, Clone, Debug)]
pub struct BitBoard(u64);

impl BitBoard {
    /// Creates a set from raw bits.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns true if the set has no cells.
    pub fn empty(&self) -> bool {
        self.0 == 0
    }

    /// Iterates over the cells in the set, from the lowest bit to the highest. For playable
    /// squares that is from the highest square number to the lowest.
    ///
    /// Use `used_cells().count()` for the size of the set.
    pub fn used_cells(&self) -> CellIter {
        CellIter::new(*self)
    }

    /// Returns true if the set includes the given cell.
    pub fn contains(&self, bitboard: MonoBitBoard) -> bool {
        *self & bitboard != 0
    }
}

impl BitAnd for BitBoard {
    type Output = BitBoard;

    fn bitand(self, rhs: Self) -> Self::Output {
        BitBoard(self.0 & rhs.0)
    }
}

impl BitOr for BitBoard {
    type Output = BitBoard;

    fn bitor(self, rhs: Self) -> Self::Output {
        BitBoard(self.0 | rhs.0)
    }
}

impl BitAnd<MonoBitBoard> for BitBoard {
    type Output = BitBoard;

    fn bitand(self, rhs: MonoBitBoard) -> Self::Output {
        BitBoard(self.0 & rhs.0)
    }
}

impl BitOr<MonoBitBoard> for BitBoard {
    type Output = BitBoard;

    fn bitor(self, rhs: MonoBitBoard) -> Self::Output {
        BitBoard(self.0 | rhs.0)
    }
}

impl BitXor for BitBoard {
    type Output = BitBoard;

    fn bitxor(self, rhs: Self) -> Self::Output {
        BitBoard(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for BitBoard {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0
    }
}

impl BitXorAssign<MonoBitBoard> for BitBoard {
    fn bitxor_assign(&mut self, rhs: MonoBitBoard) {
        self.0 ^= rhs.0
    }
}

/// Error returned when a value does not have exactly one bit set.
#[derive(Debug, Error)]
#[error("MonoBitBoard can only be constructed with a value that contains a single bit with the value of 1.")]
pub struct MonoBitBoardError;

/// A single board cell, stored as a `u64` with exactly one bit set.
///
/// Usually created from a [Square](crate::position::Square) with `MonoBitBoard::from`. Combining
/// two with `&` or `|` gives a [BitBoard].
///
/// The `<<=` and `>>=` operators move the bit. They do not check the result: shifting the bit
/// off either end leaves an empty value, which breaks the single bit guarantee.
#[derive(Copy, Clone, Debug, PartialOrd)]
pub struct MonoBitBoard(u64);

impl MonoBitBoard {
    /// Creates a cell from raw bits. The cell does not have to be a playable square.
    ///
    /// # Errors
    ///
    /// Returns [MonoBitBoardError] unless exactly one bit is set.
    ///
    /// ```
    /// use checke_rs::bitboard::MonoBitBoard;
    ///
    /// assert!(MonoBitBoard::new(0b100).is_ok());
    /// assert!(MonoBitBoard::new(0b101).is_err());
    /// assert!(MonoBitBoard::new(0).is_err());
    /// ```
    pub fn new(value: u64) -> Result<Self, MonoBitBoardError> {
        let is_single_piece = value != 0 && (value & (value - 1)) == 0;
        match is_single_piece {
            true => Ok(MonoBitBoard(value)),
            false => Err(MonoBitBoardError),
        }
    }
}

impl BitAnd for MonoBitBoard {
    type Output = BitBoard;

    fn bitand(self, rhs: Self) -> Self::Output {
        BitBoard(self.0 & rhs.0)
    }
}

impl BitOr for MonoBitBoard {
    type Output = BitBoard;

    fn bitor(self, rhs: Self) -> Self::Output {
        BitBoard(self.0 | rhs.0)
    }
}

impl ShlAssign<u8> for MonoBitBoard {
    fn shl_assign(&mut self, rhs: u8) {
        self.0 <<= rhs
    }
}

impl ShrAssign<u8> for MonoBitBoard {
    fn shr_assign(&mut self, rhs: u8) {
        self.0 >>= rhs
    }
}

impl TryFrom<BitBoard> for MonoBitBoard {
    type Error = MonoBitBoardError;

    /// Attempts to convert a [BitBoard] into a [MonoBitBoard]
    fn try_from(value: BitBoard) -> Result<Self, Self::Error> {
        MonoBitBoard::new(value.0)
    }
}

macro_rules! impl_equals {
    ($x:ident, $y:ident) => {
        impl PartialEq for $x {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl PartialEq<u64> for $x {
            fn eq(&self, other: &u64) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<$y> for $x {
            fn eq(&self, other: &$y) -> bool {
                self.0 == other.0
            }
        }
    };
}

impl_equals!(MonoBitBoard, BitBoard);
impl_equals!(BitBoard, MonoBitBoard);

/// Iterator over the cells of a [BitBoard], created by [BitBoard::used_cells].
pub struct CellIter {
    bitboard: BitBoard,
    iter: Range<usize>,
}

impl CellIter {
    /// Creates an iterator over the cells of the given set.
    pub fn new(bitboard: BitBoard) -> Self {
        CellIter {
            bitboard,
            iter: 0..64,
        }
    }
}

impl Iterator for CellIter {
    type Item = MonoBitBoard;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter
            .by_ref()
            .find(|index| self.bitboard.0 & (1 << index) != 0)
            .map(|index| MonoBitBoard::new(1 << index).unwrap())
    }
}
