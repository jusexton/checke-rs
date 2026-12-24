//! Turns: everything one player does before the opponent plays.

use std::fmt;

use crate::position::{Move, NotationError};

/// An ordered list of [Move]s made by one player.
///
/// Most turns are a single move. A multi-jump is one turn with a move for each jump.
///
/// A `Turn` only describes what a player wants to do. It is not checked against the rules until
/// it is passed to [Board::push_turn](crate::board::Board::push_turn), which also accepts
/// notation and arrays directly, so you often do not need to build one yourself.
///
/// ```
/// use checke_rs::position::{Move, Square};
/// use checke_rs::turn::Turn;
///
/// let from_notation = Turn::from_notation("1x10,10x19").unwrap();
/// let from_moves = Turn::from([
///     Move::from_squares(Square::One, Square::Ten),
///     Move::from_squares(Square::Ten, Square::Nineteen),
/// ]);
///
/// assert_eq!(from_notation.moves(), from_moves.moves());
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    moves: Vec<Move>,
}

impl Turn {
    pub(crate) fn from_moves(moves: Vec<Move>) -> Self {
        Turn { moves }
    }

    /// Creates a turn from any sequence of values that convert into [Move]s, such as notation
    /// strings, [Square](crate::position::Square) pairs or moves. Use this when the number of
    /// moves is only known at run time.
    ///
    /// An empty sequence is accepted here but rejected when played.
    ///
    /// # Errors
    ///
    /// Returns the conversion error of the first value that is not a valid move.
    ///
    /// ```
    /// use checke_rs::turn::Turn;
    ///
    /// let turn = Turn::new(vec!["1x10", "10x19"]).unwrap();
    ///
    /// assert_eq!(turn.moves().len(), 2);
    /// ```
    pub fn new<T, I>(moves: I) -> Result<Self, T::Error>
    where
        T: TryInto<Move>,
        I: IntoIterator<Item = T>,
    {
        let move_results = moves
            .into_iter()
            .map(|m| m.try_into())
            .collect::<Result<Vec<Move>, T::Error>>();

        move_results.map(|moves| Turn { moves })
    }

    /// Parses a turn from checkers notation.
    ///
    /// The turn is a comma separated list of moves, each written as described in
    /// [Move::from_notation]. Spaces are not allowed.
    ///
    /// Every jump of a multi-jump is written out in full: use `"1x10,10x19"`. The shorthand
    /// `"1x10x19"` is not supported.
    ///
    /// # Errors
    ///
    /// Returns a [NotationError] if any move cannot be parsed.
    ///
    /// ```
    /// use checke_rs::position::NotationError;
    /// use checke_rs::turn::Turn;
    ///
    /// assert!(Turn::from_notation("11-15").is_ok());
    /// assert_eq!(
    ///     Turn::from_notation("1x10x19").err(),
    ///     Some(NotationError::InvalidFormat)
    /// );
    /// ```
    pub fn from_notation(text: &str) -> Result<Self, NotationError> {
        let parse_result = text
            .split(',')
            .map(Move::try_from)
            .collect::<Result<Vec<Move>, NotationError>>();

        parse_result.map(|moves| Turn { moves })
    }

    /// Returns the moves in the order they are made.
    pub fn moves(&self) -> &Vec<Move> {
        &self.moves
    }
}

/// Writes the turn in the notation read by [Turn::from_notation], such as `"1x10,10x19"`.
///
/// ```
/// use checke_rs::turn::Turn;
///
/// let turn = Turn::from_notation("1-10,10-19").unwrap();
///
/// assert_eq!(turn.to_string(), "1x10,10x19");
/// ```
impl fmt::Display for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, m) in self.moves.iter().enumerate() {
            if index > 0 {
                f.write_str(",")?;
            }
            m.fmt(f)?;
        }
        Ok(())
    }
}

/// Allows strings of checkers notation to be easily converted into turn instances.
impl TryFrom<&str> for Turn {
    type Error = NotationError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Turn::from_notation(value)
    }
}

/// Allows array of any value that can be converted into a [Move]
/// to be easily converted into turn instances.
impl<T, const N: usize> From<[T; N]> for Turn
where
    T: Into<Move>,
{
    fn from(value: [T; N]) -> Self {
        Turn {
            moves: value.into_iter().map(Into::into).collect(),
        }
    }
}
