//! Game play: the board, its state over time and the outcome of a game.
//!
//! [Board] is the type most applications need. It accepts turns, rejects illegal ones, remembers
//! the history of the game and reports who has won. [BoardState] is a read-only snapshot of one
//! point in that history, and [BoardBuilder] sets up custom positions.

use std::collections::VecDeque;

use thiserror::Error;

use crate::bitboard::{BitBoard, MonoBitBoard};
use crate::position::{Move, MoveError, MoveIter, MoveValidator, Square};
use crate::turn::Turn;

/// Where the red pieces start: squares 21-32.
pub const INITIAL_RED_PIECES: BitBoard =
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_10101010_01010101_10101010);
/// Where the black pieces start: squares 1-12.
pub const INITIAL_BLACK_PIECES: BitBoard =
    BitBoard::new(0b01010101_10101010_01010101_00000000_00000000_00000000_00000000_00000000);
/// The kings at the start of a game. There are none.
pub const INITIAL_KINGS: BitBoard = BitBoard::new(0);

/// Both rows on which pieces are crowned: squares 1-4 (for red) and 29-32 (for black).
pub const KING_SQUARES: BitBoard =
    BitBoard::new(0b01010101_00000000_00000000_00000000_00000000_00000000_00000000_10101010);

/// The outcome of a game so far, as returned by [Board::status].
///
/// ```
/// use checke_rs::board::{Board, BoardStatus};
///
/// let message = match Board::default().status() {
///     BoardStatus::OnGoing => "Keep playing".to_string(),
///     BoardStatus::Complete { winner } => format!("{winner:?} wins"),
///     BoardStatus::Draw { reason } => format!("Draw: {reason:?}"),
/// };
/// assert_eq!(message, "Keep playing");
/// ```
#[derive(Debug, PartialEq)]
pub enum BoardStatus {
    /// The player to move has at least one legal move and no draw rule has been met.
    OnGoing,

    /// The player to move has no legal move, either because every piece has been captured or
    /// because the remaining pieces are blocked.
    Complete {
        /// The opponent of the player who cannot move.
        winner: Player,
    },

    /// The game has ended without a winner due to one of the board's [DrawRules].
    Draw {
        /// The rule that was met.
        reason: DrawReason,
    },
}

/// The draw rule that ended a game.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum DrawReason {
    /// Too many moves were made without a capture or an uncrowned piece moving.
    MoveLimit,

    /// The same position, with the same player to move, occurred too many times.
    Repetition,
}

/// Configures when a game is declared a draw. A rule set to `None` is disabled.
///
/// The default is a 40 move limit and threefold repetition. Draws take effect automatically:
/// neither player has to claim them.
///
/// Rules are chosen when a board is created, with [Board::with_draw_rules] or
/// [BoardBuilder::draw_rules], and cannot be changed afterwards.
///
/// ```
/// use checke_rs::board::{Board, DrawRules};
///
/// // Change one rule and keep the default for the other.
/// let rules = DrawRules {
///     move_limit: Some(25),
///     ..DrawRules::default()
/// };
/// let board = Board::with_draw_rules(rules);
///
/// assert_eq!(board.draw_rules().repetition_limit, Some(3));
/// ```
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DrawRules {
    /// Number of turns each player may take without either side capturing or moving an
    /// uncrowned piece. A value of zero draws the game immediately.
    pub move_limit: Option<u32>,

    /// Number of times a position must occur to draw the game. A position is the same only if
    /// the pieces, the kings and the player to move all match. Values below two draw the game
    /// immediately.
    pub repetition_limit: Option<u32>,
}

impl DrawRules {
    /// Disables all draw rules.
    pub fn none() -> Self {
        DrawRules {
            move_limit: None,
            repetition_limit: None,
        }
    }
}

impl Default for DrawRules {
    fn default() -> Self {
        DrawRules {
            move_limit: Some(40),
            repetition_limit: Some(3),
        }
    }
}

/// One of the two sides in a game, named after the color of its pieces.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Player {
    /// Starts on squares 21-32, moves toward square 1 and moves second.
    Red,
    /// Starts on squares 1-12, moves toward square 32 and moves first.
    Black,
}

/// A piece on the board, as returned by [BoardState::piece_at] and [BoardState::squares].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Piece {
    /// The side the piece belongs to.
    pub player: Player,
    /// Whether the piece has been crowned.
    pub is_king: bool,
}

/// A snapshot of the game: where the pieces are and whose turn it is.
///
/// Get snapshots from [Board::current_state], [Board::initial_state] or [Board::state_stack].
/// The fields are public, but changing a cloned snapshot does not affect any [Board]. To set up a
/// custom position use [BoardBuilder].
///
/// To see what is on the board use [BoardState::squares], or [BoardState::piece_at] for a single
/// square. Methods that return sets of squares use [BitBoard]s.
///
/// # Example: printing the board
///
/// ```
/// use checke_rs::board::{Board, Player};
///
/// let board = Board::default();
///
/// // The full 8x8 board, with light squares left blank.
/// let mut grid = [[' '; 8]; 8];
/// for (square, piece) in board.current_state().squares() {
///     let symbol = match piece {
///         Some(piece) => {
///             let letter = match piece.player {
///                 Player::Black => 'b',
///                 Player::Red => 'r',
///             };
///             if piece.is_king {
///                 letter.to_ascii_uppercase()
///             } else {
///                 letter
///             }
///         }
///         None => '.',
///     };
///     grid[square.row()][square.column()] = symbol;
/// }
///
/// let picture: Vec<String> = grid.iter().map(|row| row.iter().collect()).collect();
///
/// assert_eq!(picture[0], " b b b b");
/// assert_eq!(picture[3], ". . . . ");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct BoardState {
    /// The player whose turn it is.
    pub current_player: Player,
    /// Every red piece, including kings.
    pub red_pieces: BitBoard,
    /// Every black piece, including kings.
    pub black_pieces: BitBoard,
    /// The kings of both players. Always a subset of the pieces.
    pub kings: BitBoard,
}

impl Default for BoardState {
    fn default() -> Self {
        Self {
            current_player: Player::Black,
            red_pieces: INITIAL_RED_PIECES,
            black_pieces: INITIAL_BLACK_PIECES,
            kings: INITIAL_KINGS,
        }
    }
}

impl BoardState {
    /// Creates a state with no pieces and black to move.
    ///
    /// [BoardState::default] gives the starting position instead.
    pub fn empty() -> Self {
        Self {
            current_player: Player::Black,
            red_pieces: BitBoard::new(0),
            black_pieces: BitBoard::new(0),
            kings: BitBoard::new(0),
        }
    }

    /// Returns what is on the given square, or `None` if it is empty.
    ///
    /// ```
    /// use checke_rs::board::{BoardState, Piece, Player};
    /// use checke_rs::position::Square;
    ///
    /// let state = BoardState::default();
    ///
    /// assert_eq!(
    ///     state.piece_at(Square::One),
    ///     Some(Piece { player: Player::Black, is_king: false })
    /// );
    /// assert_eq!(state.piece_at(Square::Sixteen), None);
    /// ```
    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        let cell = MonoBitBoard::from(square);
        let player = if self.is_red_piece(cell) {
            Player::Red
        } else if self.is_black_piece(cell) {
            Player::Black
        } else {
            return None;
        };

        Some(Piece {
            player,
            is_king: self.is_king(cell),
        })
    }

    /// Iterates over all 32 playable squares, from 1 to 32, with the piece on each.
    ///
    /// ```
    /// use checke_rs::board::{BoardState, Player};
    ///
    /// let state = BoardState::default();
    ///
    /// // Only the squares holding red pieces.
    /// let red: Vec<u8> = state
    ///     .squares()
    ///     .filter(|(_, piece)| piece.is_some_and(|p| p.player == Player::Red))
    ///     .map(|(square, _)| square.to_number())
    ///     .collect();
    ///
    /// assert_eq!(red, (21..=32).collect::<Vec<u8>>());
    /// ```
    pub fn squares(&self) -> impl Iterator<Item = (Square, Option<Piece>)> + '_ {
        Square::iter().map(|square| (square, self.piece_at(square)))
    }

    /// Returns the squares holding red pieces, including kings.
    pub fn red_pieces(&self) -> BitBoard {
        self.red_pieces
    }

    /// Returns the squares holding black pieces, including kings.
    pub fn black_pieces(&self) -> BitBoard {
        self.black_pieces
    }

    /// Returns the squares holding the given player's pieces, including kings.
    ///
    /// ```
    /// use checke_rs::board::{BoardState, Player};
    ///
    /// let state = BoardState::default();
    ///
    /// assert_eq!(state.pieces_by_player(Player::Red).used_cells().count(), 12);
    /// ```
    pub fn pieces_by_player(&self, player: Player) -> BitBoard {
        match player {
            Player::Red => self.red_pieces(),
            Player::Black => self.black_pieces(),
        }
    }

    /// Returns the player whose turn it is.
    pub fn current_player(&self) -> Player {
        self.current_player
    }

    /// Returns the opponent of the player whose turn it is.
    pub fn next_player(&self) -> Player {
        match self.current_player {
            Player::Red => Player::Black,
            Player::Black => Player::Red,
        }
    }

    /// Returns the squares holding pieces of the player whose turn it is.
    pub fn current_player_pieces(&self) -> BitBoard {
        self.pieces_by_player(self.current_player())
    }

    /// Returns true if the square holds a piece of the player whose turn it is.
    pub fn is_current_player_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.current_player_pieces() & bitboard != 0
    }

    /// Returns true if the square holds a piece of the opponent. Empty squares return false.
    pub fn is_other_player_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.pieces_by_player(self.next_player()) & bitboard != 0
    }

    /// Returns true if the square holds a piece of either player.
    ///
    /// ```
    /// use checke_rs::bitboard::MonoBitBoard;
    /// use checke_rs::board::BoardState;
    /// use checke_rs::position::Square;
    ///
    /// let state = BoardState::default();
    ///
    /// assert!(state.is_piece(MonoBitBoard::from(Square::One)));
    /// assert!(!state.is_piece(MonoBitBoard::from(Square::Sixteen)));
    /// ```
    pub fn is_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.all_pieces() & bitboard != 0
    }

    /// Returns the squares holding pieces of either player.
    pub fn all_pieces(&self) -> BitBoard {
        self.red_pieces() | self.black_pieces()
    }

    /// Returns true if the square holds a red piece.
    pub fn is_red_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.red_pieces() & bitboard != 0
    }

    /// Returns true if the square holds a black piece.
    pub fn is_black_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.black_pieces() & bitboard != 0
    }

    /// Returns the squares holding red kings.
    pub fn red_kings(&self) -> BitBoard {
        self.red_pieces() & self.all_kings()
    }

    /// Returns the squares holding black kings.
    pub fn black_kings(&self) -> BitBoard {
        self.black_pieces() & self.all_kings()
    }

    /// Returns the squares holding the given player's kings.
    pub fn kings_by_player(&self, player: Player) -> BitBoard {
        match player {
            Player::Red => self.red_kings(),
            Player::Black => self.black_kings(),
        }
    }

    /// Returns the squares holding kings of either player.
    pub fn all_kings(&self) -> BitBoard {
        self.kings
    }

    /// Returns true if the square holds a king of either player.
    pub fn is_king(&self, bitboard: MonoBitBoard) -> bool {
        self.all_kings() & bitboard != 0
    }

    /// Returns true if the square is on either crowning row (see [KING_SQUARES]).
    ///
    /// This is about the square only: it does not check whether a piece is there, or which
    /// player the row crowns.
    pub fn is_king_row(&self, bitboard: MonoBitBoard) -> bool {
        KING_SQUARES & bitboard != 0
    }

    // True if a capture or an uncrowned piece moving separates the two states.
    fn has_progressed_to(&self, next: &BoardState) -> bool {
        let men = |state: &BoardState, player| {
            let pieces = state.pieces_by_player(player);
            pieces ^ (pieces & state.all_kings())
        };
        let piece_count = |state: &BoardState| state.all_pieces().used_cells().count();

        piece_count(self) != piece_count(next)
            || men(self, Player::Red) != men(next, Player::Red)
            || men(self, Player::Black) != men(next, Player::Black)
    }
}

/// A game of checkers: the current position, its history and the rules for changing it.
///
/// Create one with [Board::default] for a normal game, or with [BoardBuilder] for a custom
/// position. Advance the game with [Board::push_turn] and check for a result with
/// [Board::status].
///
/// ```
/// use checke_rs::board::{Board, BoardStatus};
///
/// let mut board = Board::default();
///
/// for turn in ["9-13", "24-20", "5-9"] {
///     assert_eq!(board.status(), BoardStatus::OnGoing);
///     board.push_turn(turn)?;
/// }
///
/// // The starting position plus one state per turn.
/// assert_eq!(board.state_stack().len(), 4);
/// # Ok::<(), checke_rs::position::MoveError>(())
/// ```
#[derive(Debug)]
pub struct Board {
    history: VecDeque<BoardState>,
    draw_rules: DrawRules,
}

impl Default for Board {
    /// Creates a new game: pieces in their starting positions, black to move and the default
    /// [DrawRules].
    fn default() -> Self {
        Board::with_draw_rules(DrawRules::default())
    }
}

impl Board {
    pub(crate) fn new(initial_state: BoardState, draw_rules: DrawRules) -> Self {
        Board {
            history: VecDeque::from([initial_state]),
            draw_rules,
        }
    }

    /// Creates a new game like [Board::default], but with the given draw rules.
    ///
    /// The rules are fixed for the life of the board. For a custom position, use
    /// [BoardBuilder::draw_rules] instead.
    ///
    /// ```
    /// use checke_rs::board::{Board, DrawRules};
    ///
    /// let board = Board::with_draw_rules(DrawRules::none());
    ///
    /// assert_eq!(board.draw_rules().move_limit, None);
    /// ```
    pub fn with_draw_rules(draw_rules: DrawRules) -> Self {
        Board::new(BoardState::default(), draw_rules)
    }

    /// Returns the draw rules this board is played with.
    pub fn draw_rules(&self) -> DrawRules {
        self.draw_rules
    }

    /// Creates a board with no pieces and black to move.
    ///
    /// Because black cannot move, the game is already over and red is reported as the winner.
    /// Use [BoardBuilder] to set up a playable custom position.
    ///
    /// ```
    /// use checke_rs::board::{Board, BoardStatus, Player};
    ///
    /// assert_eq!(
    ///     Board::empty().status(),
    ///     BoardStatus::Complete { winner: Player::Red }
    /// );
    /// ```
    pub fn empty() -> Self {
        Board::new(BoardState::empty(), DrawRules::default())
    }

    /// Returns the position the game started from.
    pub fn initial_state(&self) -> &BoardState {
        match self.history.front() {
            Some(state) => state,
            // Unreachable due to the board always having at least a single state
            None => unreachable!(),
        }
    }

    /// Returns the current position and the player to move.
    ///
    /// The returned reference borrows the board. Clone it if you need to keep it while pushing
    /// further turns.
    pub fn current_state(&self) -> &BoardState {
        match self.history.back() {
            Some(state) => state,
            // Unreachable due to the board always having at least a single state
            None => unreachable!(),
        }
    }

    /// Returns whether the game is ongoing, won or drawn.
    ///
    /// Having no legal move loses the game, even if a draw rule is met at the same time. The
    /// status is calculated on each call.
    ///
    /// ```
    /// use checke_rs::board::{BoardBuilder, BoardStatus, Player};
    /// use checke_rs::position::Square;
    ///
    /// let mut board = BoardBuilder::default()
    ///     .piece(Player::Black, Square::Nine)
    ///     .piece(Player::Red, Square::Fourteen)
    ///     .build()?;
    ///
    /// // Black captures the only red piece.
    /// board.push_turn("9x18")?;
    ///
    /// assert_eq!(
    ///     board.status(),
    ///     BoardStatus::Complete { winner: Player::Black }
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn status(&self) -> BoardStatus {
        let current_state = self.current_state();
        let mut player_moves = MoveIter::new(current_state, current_state.current_player);
        if player_moves.next().is_none() {
            return BoardStatus::Complete {
                winner: current_state.next_player(),
            };
        }

        match self.draw_reason() {
            Some(reason) => BoardStatus::Draw { reason },
            None => BoardStatus::OnGoing,
        }
    }

    // A private copy of the game that a search can play ahead on.
    pub(crate) fn fork(&self) -> Board {
        Board {
            history: self.history.clone(),
            draw_rules: self.draw_rules,
        }
    }

    // Adds a state without validating it. The caller must have derived it from a legal turn.
    pub(crate) fn push_state(&mut self, state: BoardState) {
        self.history.push_back(state);
    }

    pub(crate) fn draw_reason(&self) -> Option<DrawReason> {
        if let Some(limit) = self.draw_rules.repetition_limit {
            let current_state = self.current_state();
            let occurrences = self
                .history
                .iter()
                .filter(|state| *state == current_state)
                .count();
            if occurrences >= limit as usize {
                return Some(DrawReason::Repetition);
            }
        }

        if let Some(limit) = self.draw_rules.move_limit {
            let newer_states = self.history.iter().rev();
            let older_states = self.history.iter().rev().skip(1);
            let turns_without_progress = older_states
                .zip(newer_states)
                .take_while(|(older, newer)| !older.has_progressed_to(newer))
                .count();
            // Each player gets `limit` turns.
            if turns_without_progress >= (limit as usize).saturating_mul(2) {
                return Some(DrawReason::MoveLimit);
            }
        }

        None
    }

    /// Returns true if the game has been won or drawn. Use [Board::status] to find out which.
    pub fn is_game_concluded(&self) -> bool {
        match self.status() {
            BoardStatus::Complete { .. } | BoardStatus::Draw { .. } => true,
            BoardStatus::OnGoing => false,
        }
    }

    /// Plays a turn for the current player and returns the resulting state.
    ///
    /// A turn is either a single non-capturing move, or a chain of captures made by one piece.
    /// The chain must continue until that piece can no longer capture or has been crowned.
    ///
    /// The turn can be anything that converts into a [Turn]:
    ///
    /// * notation, such as `"11-15"` or `"1x10,10x19"`
    /// * an array of [Move]s
    /// * an array of `(source, destination)` [Square] pairs
    /// * a [Turn]
    ///
    /// # Errors
    ///
    /// The board is left unchanged if any part of the turn is rejected.
    ///
    /// * [MoveError::GameConcluded] if the game is already won or drawn.
    /// * [MoveError::InvalidConstruction] if the value cannot be converted into a turn, for
    ///   example because the notation is malformed. Call [Turn::from_notation] yourself to
    ///   find out why.
    /// * [MoveError::EmptyTurn] if the turn has no moves.
    /// * [MoveError::IllegalContinuation] or [MoveError::IncompleteJump] if the moves do not
    ///   form a whole turn.
    /// * Any error from [MoveValidator::validate] if one of the moves is illegal.
    ///
    /// # Examples
    ///
    /// The accepted forms:
    ///
    /// ```
    /// use checke_rs::board::Board;
    /// use checke_rs::position::{Move, Square};
    /// use checke_rs::turn::Turn;
    ///
    /// let mut board = Board::default();
    ///
    /// board.push_turn("11-15")?;
    /// board.push_turn([(Square::TwentyThree, Square::Nineteen)])?;
    /// board.push_turn([Move::from_squares(Square::Eight, Square::Eleven)])?;
    /// board.push_turn(Turn::from_notation("22-17").unwrap())?;
    /// # Ok::<(), checke_rs::position::MoveError>(())
    /// ```
    ///
    /// A double jump, which must be completed:
    ///
    /// ```
    /// use checke_rs::board::{BoardBuilder, Player};
    /// use checke_rs::position::{MoveError, Square};
    ///
    /// let mut board = BoardBuilder::default()
    ///     .piece(Player::Black, Square::One)
    ///     .piece(Player::Red, Square::Six)
    ///     .piece(Player::Red, Square::Fifteen)
    ///     .build()
    ///     .unwrap();
    ///
    /// assert_eq!(board.push_turn("1x10"), Err(MoveError::IncompleteJump));
    /// assert!(board.push_turn("1x10,10x19").is_ok());
    /// ```
    pub fn push_turn<T>(&mut self, turn: T) -> Result<&BoardState, MoveError>
    where
        T: TryInto<Turn>,
    {
        if self.is_game_concluded() {
            return Err(MoveError::GameConcluded);
        }

        let turn = turn
            .try_into()
            .map_err(|_| MoveError::InvalidConstruction)?;
        let mut board_state = self.current_state().clone();
        let mut previous_move: Option<&Move> = None;
        let mut crowned = false;
        for m in turn.moves() {
            if let Some(previous) = previous_move {
                let continues_jump = previous.capture().is_some()
                    && m.capture().is_some()
                    && m.source() == previous.destination();
                if crowned || !continues_jump {
                    return Err(MoveError::IllegalContinuation);
                }
            }

            MoveValidator::new(&board_state).validate(m.clone())?;
            crowned = Board::apply_move(&mut board_state, m);
            previous_move = Some(m);
        }

        let last_move = previous_move.ok_or(MoveError::EmptyTurn)?;
        if last_move.capture().is_some()
            && !crowned
            && MoveValidator::new(&board_state).can_capture(last_move.destination())
        {
            return Err(MoveError::IncompleteJump);
        }

        board_state.current_player = board_state.next_player();
        self.history.push_back(board_state);
        Ok(self.current_state())
    }

    // Method used to mutate a board state value with move details.
    // Returns true if the move crowned the piece.
    pub(crate) fn apply_move(board_state: &mut BoardState, m: &Move) -> bool {
        let move_mask = m.mask();
        let was_king = board_state.is_king(m.source());

        if was_king {
            board_state.kings ^= move_mask;
        }
        if let Some(capture) = m.capture()
            && board_state.is_king(capture)
        {
            board_state.kings ^= capture;
        }

        match board_state.current_player {
            Player::Red => {
                board_state.red_pieces ^= move_mask;
                if let Some(capture) = m.capture() {
                    board_state.black_pieces ^= capture;
                }
            }
            Player::Black => {
                board_state.black_pieces ^= move_mask;
                if let Some(capture) = m.capture() {
                    board_state.red_pieces ^= capture;
                }
            }
        }

        let crowned = !was_king && board_state.is_king_row(m.destination());
        if crowned {
            board_state.kings ^= m.destination();
        }
        crowned
    }

    /// Undoes the last turn.
    ///
    /// Returns the state that was removed (the position *after* the undone turn), or `None` if
    /// no turns have been played. A finished game can be undone too.
    ///
    /// ```
    /// use checke_rs::board::{Board, BoardState};
    ///
    /// let mut board = Board::default();
    /// board.push_turn("11-15")?;
    ///
    /// let undone = board.pop_turn();
    ///
    /// assert!(undone.is_some());
    /// assert_eq!(board.current_state(), &BoardState::default());
    /// assert_eq!(board.pop_turn(), None);
    /// # Ok::<(), checke_rs::position::MoveError>(())
    /// ```
    pub fn pop_turn(&mut self) -> Option<BoardState> {
        match self.history.len() {
            // There should always be at least one state item on the stack.
            1 => None,
            _ => self.history.pop_back(),
        }
    }

    /// Returns every state of the game, oldest first.
    ///
    /// The first item is the starting position and the last is the current one, so it is never
    /// empty.
    pub fn state_stack(&self) -> &VecDeque<BoardState> {
        &self.history
    }
}

/// Error returned by [BoardBuilder::build].
#[derive(Debug, Error, PartialEq)]
pub enum BoardCreationError {
    /// Two pieces were placed on the same square.
    #[error("Only a single piece can be placed per square.")]
    DuplicateAssignments,
}

#[derive(Debug)]
struct Placement {
    player: Player,
    square: Square,
    is_king: bool,
}

/// Builds a [Board] with a custom starting position, for puzzles, endgames or tests.
///
/// A new builder has no pieces, black to move and the default [DrawRules]. The only check made
/// is that no square is used twice: piece counts and placement are otherwise up to you.
///
/// ```
/// use checke_rs::board::{BoardBuilder, DrawRules, Player};
/// use checke_rs::position::Square;
///
/// let board = BoardBuilder::default()
///     .current_player(Player::Red)
///     .piece(Player::Black, Square::Six)
///     .king(Player::Red, Square::TwentySeven)
///     .draw_rules(DrawRules::none())
///     .build()?;
///
/// assert_eq!(board.current_state().current_player(), Player::Red);
/// # Ok::<(), checke_rs::board::BoardCreationError>(())
/// ```
///
/// The methods borrow the builder, so to add pieces in a loop keep it in a variable:
///
/// ```
/// use checke_rs::board::{BoardBuilder, Player};
/// use checke_rs::position::Square;
///
/// let mut builder = BoardBuilder::default();
/// for square in Square::iter().take(4) {
///     builder.piece(Player::Black, square);
/// }
/// let board = builder.build()?;
///
/// assert_eq!(board.current_state().black_pieces().used_cells().count(), 4);
/// # Ok::<(), checke_rs::board::BoardCreationError>(())
/// ```
#[derive(Debug)]
pub struct BoardBuilder {
    current_player: Player,
    placements: Vec<Placement>,
    draw_rules: DrawRules,
}

impl BoardBuilder {
    /// Sets which player moves first. Black by default.
    pub fn current_player(&mut self, player: Player) -> &mut Self {
        self.current_player = player;
        self
    }

    /// Sets when the game is drawn. See [DrawRules] for the default.
    pub fn draw_rules(&mut self, draw_rules: DrawRules) -> &mut Self {
        self.draw_rules = draw_rules;
        self
    }

    /// Places an uncrowned piece.
    pub fn piece(&mut self, player: Player, square: Square) -> &mut Self {
        let placement = Placement {
            player,
            square,
            is_king: false,
        };
        self.placements.push(placement);
        self
    }

    /// Places a king.
    pub fn king(&mut self, player: Player, square: Square) -> &mut Self {
        let placement = Placement {
            player,
            square,
            is_king: true,
        };
        self.placements.push(placement);
        self
    }

    /// Creates a [Board] from the placed pieces. The builder can be reused afterwards.
    ///
    /// # Errors
    ///
    /// Returns [BoardCreationError::DuplicateAssignments] if two pieces share a square.
    pub fn build(&self) -> Result<Board, BoardCreationError> {
        let mut red_pieces = BitBoard::new(0);
        let mut black_pieces = BitBoard::new(0);
        let mut kings = BitBoard::new(0);

        for placement in &self.placements {
            let piece = MonoBitBoard::from(placement.square);
            if (red_pieces | black_pieces).contains(piece) {
                return Err(BoardCreationError::DuplicateAssignments);
            }

            match placement.player {
                Player::Red => red_pieces = red_pieces | piece,
                Player::Black => black_pieces = black_pieces | piece,
            }

            if placement.is_king {
                kings = kings | piece
            }
        }

        let current_player = self.current_player;
        let initial_state = BoardState {
            current_player,
            red_pieces,
            black_pieces,
            kings,
        };
        let board = Board::new(initial_state, self.draw_rules);
        Ok(board)
    }
}

impl Default for BoardBuilder {
    fn default() -> Self {
        BoardBuilder {
            current_player: Player::Black,
            placements: vec![],
            draw_rules: DrawRules::default(),
        }
    }
}
