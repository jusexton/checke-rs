//! Game play: the board, its state over time and the outcome of a game.
//!
//! [Board] is the type most applications need. It accepts turns, rejects illegal ones, remembers
//! the history of the game and reports who has won. [BoardState] is a read-only snapshot of one
//! point in that history, and [BoardBuilder] sets up custom positions.

use std::collections::VecDeque;

use thiserror::Error;

use crate::bitboard::{BitBoard, DARK_SQUARES, MonoBitBoard};
use crate::movegen;
use crate::position::{Move, MoveError, MoveValidator, Square};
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
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BoardStatus {
    /// The player to move has at least one legal move and no draw rule has been met.
    OnGoing,

    /// A player has won: the opponent has no legal move, because every piece has been captured
    /// or the remaining pieces are blocked, or the opponent resigned (see
    /// [Board::resigned_player]).
    Complete {
        /// The opponent of the player who cannot move or resigned.
        winner: Player,
    },

    /// The game has ended without a winner.
    Draw {
        /// Why the game was drawn.
        reason: DrawReason,
    },
}

/// Why a game was drawn.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DrawReason {
    /// Too many moves were made without a capture or an uncrowned piece moving.
    MoveLimit,

    /// The same position, with the same player to move, occurred too many times.
    Repetition,

    /// The players agreed to a draw. See [Board::agree_draw].
    Agreement,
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
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Player {
    /// Starts on squares 21-32, moves toward square 1 and moves second.
    Red,
    /// Starts on squares 1-12, moves toward square 32 and moves first.
    Black,
}

impl Player {
    /// Returns the other player.
    pub fn opponent(self) -> Player {
        match self {
            Player::Red => Player::Black,
            Player::Black => Player::Red,
        }
    }
}

/// A piece on the board, as returned by [BoardState::piece_at] and [BoardState::squares].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Piece {
    /// The side the piece belongs to.
    pub player: Player,
    /// Whether the piece has been crowned.
    pub is_king: bool,
}

/// A snapshot of the game: where the pieces are and whose turn it is.
///
/// Get snapshots from [Board::current_state], [Board::initial_state] or [Board::state_stack].
/// The fields are public, but changing a cloned snapshot does not affect any [Board]. To start a
/// game from a custom position use [BoardBuilder] or [Board::from_state]. Single positions can
/// also be written as text: see [fen](crate::fen).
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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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
        self.current_player.opponent()
    }

    /// Returns every complete turn the current player may make, including every jump of each
    /// multi-jump.
    ///
    /// Draw rules are not considered, since a single state has no history. To respect them use
    /// [Board::legal_turns].
    ///
    /// ```
    /// use checke_rs::board::BoardState;
    ///
    /// let turns = BoardState::default().legal_turns();
    ///
    /// assert_eq!(turns.len(), 7);
    /// assert!(turns.iter().any(|turn| turn.to_string() == "11-15"));
    /// ```
    pub fn legal_turns(&self) -> Vec<Turn> {
        movegen::successors(self)
            .into_iter()
            .map(|successor| Turn::from_moves(successor.moves))
            .collect()
    }

    // Checks that the position is one a game could be played from.
    pub(crate) fn check(&self) -> Result<(), BoardCreationError> {
        if !(self.red_pieces & self.black_pieces).empty() {
            return Err(BoardCreationError::DuplicateAssignments);
        }
        if self.all_pieces() & DARK_SQUARES != self.all_pieces() {
            return Err(BoardCreationError::PieceOnLightSquare);
        }
        if self.kings & self.all_pieces() != self.kings {
            return Err(BoardCreationError::KingWithoutPiece);
        }
        for player in [Player::Black, Player::Red] {
            if self.pieces_by_player(player).used_cells().count() > 12 {
                return Err(BoardCreationError::TooManyPieces { player });
            }
        }
        for (square, piece) in self.squares() {
            let crowning_row = |player| match player {
                Player::Black => 7,
                Player::Red => 0,
            };
            if piece.is_some_and(|p| !p.is_king && square.row() == crowning_row(p.player)) {
                return Err(BoardCreationError::UncrownedPieceOnKingRow { square });
            }
        }
        Ok(())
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
        let piece_count = |state: &BoardState| state.all_pieces().bits().count_ones();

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
#[derive(Clone, Debug)]
pub struct Board {
    history: VecDeque<BoardState>,
    turns: Vec<Turn>,
    draw_rules: DrawRules,
    ending: Option<Ending>,
}

// A way for the players to end a game that the position does not show.
#[derive(Copy, Clone, Debug)]
pub(crate) enum Ending {
    Resignation(Player),
    Agreement,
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
            turns: Vec::new(),
            draw_rules,
            ending: None,
        }
    }

    /// Creates a game that starts from the given position.
    ///
    /// # Errors
    ///
    /// Returns a [BoardCreationError] if no game could be played from the position: see
    /// [BoardBuilder] for what is checked.
    ///
    /// ```
    /// use checke_rs::board::{Board, BoardState, DrawRules};
    ///
    /// let state: BoardState = "B:W18:BK10".parse()?;
    /// let board = Board::from_state(state, DrawRules::default())?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn from_state(
        state: BoardState,
        draw_rules: DrawRules,
    ) -> Result<Self, BoardCreationError> {
        state.check()?;
        Ok(Board::new(state, draw_rules))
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
        match self.ending {
            Some(Ending::Resignation(player)) => {
                return BoardStatus::Complete {
                    winner: player.opponent(),
                };
            }
            Some(Ending::Agreement) => {
                return BoardStatus::Draw {
                    reason: DrawReason::Agreement,
                };
            }
            None => {}
        }

        let current_state = self.current_state();
        if !movegen::has_legal_move(current_state) {
            return BoardStatus::Complete {
                winner: current_state.next_player(),
            };
        }

        match self.draw_reason() {
            Some(reason) => BoardStatus::Draw { reason },
            None => BoardStatus::OnGoing,
        }
    }

    /// Returns every complete turn that may be passed to [Board::push_turn]. The list is empty
    /// once the game is over.
    ///
    /// ```
    /// use checke_rs::board::Board;
    ///
    /// let mut board = Board::default();
    /// let turn = board.legal_turns().remove(0);
    /// board.push_turn(turn)?;
    /// # Ok::<(), checke_rs::position::MoveError>(())
    /// ```
    pub fn legal_turns(&self) -> Vec<Turn> {
        if self.is_game_concluded() {
            Vec::new()
        } else {
            self.current_state().legal_turns()
        }
    }

    /// Returns the turns played so far, oldest first.
    ///
    /// ```
    /// use checke_rs::board::Board;
    ///
    /// let mut board = Board::default();
    /// board.push_turn("11-15")?;
    /// board.push_turn("23-19")?;
    ///
    /// let played: Vec<String> = board.turn_history().iter().map(ToString::to_string).collect();
    ///
    /// assert_eq!(played, ["11-15", "23-19"]);
    /// # Ok::<(), checke_rs::position::MoveError>(())
    /// ```
    pub fn turn_history(&self) -> &[Turn] {
        &self.turns
    }

    /// Ends the game with the given player resigning. Either player may resign at any time.
    ///
    /// # Errors
    ///
    /// Returns [MoveError::GameConcluded] if the game is already over.
    ///
    /// ```
    /// use checke_rs::board::{Board, BoardStatus, Player};
    ///
    /// let mut board = Board::default();
    /// board.resign(Player::Black)?;
    ///
    /// assert_eq!(board.status(), BoardStatus::Complete { winner: Player::Red });
    /// # Ok::<(), checke_rs::position::MoveError>(())
    /// ```
    pub fn resign(&mut self, player: Player) -> Result<(), MoveError> {
        self.end(Ending::Resignation(player))
    }

    /// Ends the game as a draw by agreement. Getting both players to agree is up to the caller.
    ///
    /// # Errors
    ///
    /// Returns [MoveError::GameConcluded] if the game is already over.
    pub fn agree_draw(&mut self) -> Result<(), MoveError> {
        self.end(Ending::Agreement)
    }

    /// Returns the player who resigned, if the game ended that way.
    pub fn resigned_player(&self) -> Option<Player> {
        match self.ending {
            Some(Ending::Resignation(player)) => Some(player),
            _ => None,
        }
    }

    pub(crate) fn end(&mut self, ending: Ending) -> Result<(), MoveError> {
        if self.is_game_concluded() {
            return Err(MoveError::GameConcluded);
        }
        self.ending = Some(ending);
        Ok(())
    }

    #[cfg(feature = "serde")]
    pub(crate) fn ending(&self) -> Option<Ending> {
        self.ending
    }

    // A private copy of the game that a search can play ahead on. Only the positions are needed.
    pub(crate) fn fork(&self) -> Board {
        Board {
            history: self.history.clone(),
            turns: Vec::new(),
            draw_rules: self.draw_rules,
            ending: self.ending,
        }
    }

    // Adds a state without validating it. The caller must have derived it from a legal turn, and
    // must remove it with `pop_state`.
    pub(crate) fn push_state(&mut self, state: BoardState) {
        self.history.push_back(state);
    }

    pub(crate) fn pop_state(&mut self) {
        self.history.pop_back();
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
    /// * [MoveError::InvalidNotation] if the text cannot be parsed, with the reason.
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
        T::Error: Into<MoveError>,
    {
        if self.is_game_concluded() {
            return Err(MoveError::GameConcluded);
        }

        let turn: Turn = turn.try_into().map_err(Into::into)?;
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

            MoveValidator::new(&board_state).validate(*m)?;
            crowned = Board::apply_move(&mut board_state, m);
            previous_move = Some(m);
        }

        let last_move = previous_move.ok_or(MoveError::EmptyTurn)?;
        if last_move.capture().is_some()
            && !crowned
            && movegen::can_capture(&board_state, last_move.destination().into())
        {
            return Err(MoveError::IncompleteJump);
        }

        board_state.current_player = board_state.next_player();
        self.history.push_back(board_state);
        self.turns.push(turn);
        Ok(self.current_state())
    }

    // Method used to mutate a board state value with move details.
    // Returns true if the move crowned the piece.
    pub(crate) fn apply_move(board_state: &mut BoardState, m: &Move) -> bool {
        let move_mask = m.mask();
        let source = MonoBitBoard::from(m.source());
        let destination = MonoBitBoard::from(m.destination());
        let capture = m.capture().map(MonoBitBoard::from);
        let was_king = board_state.is_king(source);

        if was_king {
            board_state.kings ^= move_mask;
        }
        if let Some(capture) = capture
            && board_state.is_king(capture)
        {
            board_state.kings ^= capture;
        }

        match board_state.current_player {
            Player::Red => {
                board_state.red_pieces ^= move_mask;
                if let Some(capture) = capture {
                    board_state.black_pieces ^= capture;
                }
            }
            Player::Black => {
                board_state.black_pieces ^= move_mask;
                if let Some(capture) = capture {
                    board_state.red_pieces ^= capture;
                }
            }
        }

        let crowned = !was_king && board_state.is_king_row(destination);
        if crowned {
            board_state.kings ^= destination;
        }
        crowned
    }

    /// Undoes the last turn, and withdraws any resignation or agreed draw.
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
        self.ending = None;
        self.turns.pop()?;
        self.history.pop_back()
    }

    /// Returns every state of the game, oldest first.
    ///
    /// The first item is the starting position and the last is the current one, so it is never
    /// empty.
    pub fn state_stack(&self) -> &VecDeque<BoardState> {
        &self.history
    }
}

/// Error returned when a game cannot be played from a position.
#[derive(Copy, Clone, Debug, Error, PartialEq, Eq)]
pub enum BoardCreationError {
    /// Two pieces were placed on the same square.
    #[error("Only a single piece can be placed per square.")]
    DuplicateAssignments,

    /// A player has more than 12 pieces.
    #[error("{player:?} cannot have more than 12 pieces.")]
    TooManyPieces {
        /// The player with too many pieces.
        player: Player,
    },

    /// An uncrowned piece is on the row where it would have been crowned.
    #[error("The piece on square {square} must be a king.")]
    UncrownedPieceOnKingRow {
        /// Where the piece is.
        square: Square,
    },

    /// A [BoardState] has a piece on a light square.
    #[error("Pieces can only be on dark squares.")]
    PieceOnLightSquare,

    /// A [BoardState] marks a king where there is no piece.
    #[error("A king was marked on a square without a piece.")]
    KingWithoutPiece,
}

#[derive(Debug)]
struct Placement {
    player: Player,
    square: Square,
    is_king: bool,
}

/// Builds a [Board] with a custom starting position, for puzzles, endgames or tests.
///
/// A new builder has no pieces, black to move and the default [DrawRules]. Building checks that
/// no square is used twice, that neither player has more than 12 pieces and that no uncrowned
/// piece is on its crowning row (squares 29-32 for black, 1-4 for red).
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
    /// Returns a [BoardCreationError] if two pieces share a square, a player has more than 12
    /// pieces or an uncrowned piece is on its crowning row.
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
        Board::from_state(initial_state, self.draw_rules)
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
