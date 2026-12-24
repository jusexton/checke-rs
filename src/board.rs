use std::collections::VecDeque;

use thiserror::Error;

use crate::bitboard::{BitBoard, MonoBitBoard};
use crate::position::{Move, MoveError, MoveIter, MoveValidator, Square};
use crate::turn::Turn;

pub const INITIAL_RED_PIECES: BitBoard =
    BitBoard::new(0b00000000_00000000_00000000_00000000_00000000_10101010_01010101_10101010);
pub const INITIAL_BLACK_PIECES: BitBoard =
    BitBoard::new(0b01010101_10101010_01010101_00000000_00000000_00000000_00000000_00000000);
pub const INITIAL_KINGS: BitBoard = BitBoard::new(0);

pub const KING_SQUARES: BitBoard =
    BitBoard::new(0b01010101_00000000_00000000_00000000_00000000_00000000_00000000_10101010);

/// Represents the current status of a board instance.
#[derive(Debug, PartialEq)]
pub enum BoardStatus {
    /// The player to move still has valid moves that can be played and is therefor the game is
    /// still ongoing.
    OnGoing,

    /// The player to move no longer have any valid moves and therefore the game has been
    /// completed.
    Complete { winner: Player },

    /// The game has ended without a winner due to one of the board's [DrawRules].
    Draw { reason: DrawReason },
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
/// The default is a 40 move limit and threefold repetition.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DrawRules {
    /// Number of moves each player may make without either side capturing or moving an
    /// uncrowned piece.
    pub move_limit: Option<u32>,

    /// Number of times a position must occur to draw the game. Values below two draw the game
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

/// Represents the player disc color
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Player {
    Red,
    Black,
}

/// Represents the state a classical checkers board may be in.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardState {
    pub current_player: Player,
    pub red_pieces: BitBoard,
    pub black_pieces: BitBoard,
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
    /// Creates an empty [BoardState] instance.
    pub fn empty() -> Self {
        Self {
            current_player: Player::Black,
            red_pieces: BitBoard::new(0),
            black_pieces: BitBoard::new(0),
            kings: BitBoard::new(0),
        }
    }

    /// Retrieves a bitboard representing where all red pieces are on the board.
    pub fn red_pieces(&self) -> BitBoard {
        self.red_pieces
    }

    /// Retrieves a bitboard representing where all black pieces are on the board.
    pub fn black_pieces(&self) -> BitBoard {
        self.black_pieces
    }

    /// Retrieves a bitboard representing where all pieces of a specified player are on the board.
    pub fn pieces_by_player(&self, player: Player) -> BitBoard {
        match player {
            Player::Red => self.red_pieces(),
            Player::Black => self.black_pieces(),
        }
    }

    /// Retrieves the player that is able to take a turn on this board instance.
    pub fn current_player(&self) -> Player {
        self.current_player
    }

    /// Determines the next player that will be active once a turn is successfully completed.
    pub fn next_player(&self) -> Player {
        match self.current_player {
            Player::Red => Player::Black,
            Player::Black => Player::Red,
        }
    }

    /// Retrieves a bitboard representing where all pieces of the current player are on the board.
    pub fn current_player_pieces(&self) -> BitBoard {
        self.pieces_by_player(self.current_player())
    }

    /// Returns true if there is a piece occupying the given square and it belongs to the current
    /// player. Otherwise, returns false.
    pub fn is_current_player_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.current_player_pieces() & bitboard != 0
    }

    /// Returns true if there is a piece occupying the given square and it belongs to the player
    /// not currently active. Otherwise, returns false.
    pub fn is_other_player_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.pieces_by_player(self.next_player()) & bitboard != 0
    }

    /// Returns true if there is a piece occupying the given square. Otherwise, returns false.
    pub fn is_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.all_pieces() & bitboard != 0
    }

    /// Retrieves a bitboard representing where all pieces are on the board.
    pub fn all_pieces(&self) -> BitBoard {
        self.red_pieces() | self.black_pieces()
    }

    /// Returns true if there is a red piece occupying the given square. Otherwise, returns false.
    pub fn is_red_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.red_pieces() & bitboard != 0
    }

    /// Returns true if there is a black piece occupying the given square. Otherwise, returns false.
    pub fn is_black_piece(&self, bitboard: MonoBitBoard) -> bool {
        self.black_pieces() & bitboard != 0
    }

    /// Retrieves a bitboard representing where the red king pieces are on the board.
    pub fn red_kings(&self) -> BitBoard {
        self.red_pieces() & self.all_kings()
    }

    /// Retrieves a bitboard representing where the black king pieces are on the board.
    pub fn black_kings(&self) -> BitBoard {
        self.black_pieces() & self.all_kings()
    }

    /// Retrieves a bitboard representing where all kings of a specified player are on the board.
    pub fn kings_by_player(&self, player: Player) -> BitBoard {
        match player {
            Player::Red => self.red_kings(),
            Player::Black => self.black_kings(),
        }
    }

    /// Retrieves a bitboard representing all king pieces are on the board.
    pub fn all_kings(&self) -> BitBoard {
        self.kings
    }

    /// Returns true if there is a king occupying the given square. Otherwise, returns false.
    pub fn is_king(&self, bitboard: MonoBitBoard) -> bool {
        self.all_kings() & bitboard != 0
    }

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

/// A board value is used to track and moderate the progress of a checkers game.
#[derive(Debug)]
pub struct Board {
    history: VecDeque<BoardState>,
    draw_rules: DrawRules,
}

impl Default for Board {
    /// Creates a fresh board with pieces in starting positions.
    fn default() -> Self {
        let initial_state = BoardState::default();
        Board::new(initial_state)
    }
}

impl Board {
    pub(crate) fn new(initial_state: BoardState) -> Self {
        Board {
            history: VecDeque::from([initial_state]),
            draw_rules: DrawRules::default(),
        }
    }

    /// Replaces the draw rules of this board. They are applied to the whole history.
    pub fn with_draw_rules(mut self, draw_rules: DrawRules) -> Self {
        self.draw_rules = draw_rules;
        self
    }

    /// Returns the draw rules this board is played with.
    pub fn draw_rules(&self) -> DrawRules {
        self.draw_rules
    }

    /// Creates an empty [Board] instance.
    pub fn empty() -> Self {
        let initial_state = BoardState::empty();
        Board::new(initial_state)
    }

    /// Returns the board's initial state
    pub fn initial_state(&self) -> &BoardState {
        match self.history.front() {
            Some(state) => state,
            // Unreachable due to the board always having at least a single state
            None => unreachable!(),
        }
    }

    /// Returns the current board state
    pub fn current_state(&self) -> &BoardState {
        match self.history.back() {
            Some(state) => state,
            // Unreachable due to the board always having at least a single state
            None => unreachable!(),
        }
    }

    /// Calculates the current status of the game based on if the boards current player
    /// has any available moves to make and on the board's [DrawRules]. Having no moves
    /// loses the game, even if a draw rule is also met.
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

    fn draw_reason(&self) -> Option<DrawReason> {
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

    /// Similar to [Board::status] but provides a simple yes or no answer to if the game
    /// is still in progress.
    pub fn is_game_concluded(&self) -> bool {
        match self.status() {
            BoardStatus::Complete { .. } | BoardStatus::Draw { .. } => true,
            BoardStatus::OnGoing => false,
        }
    }

    /// Attempts to apply a turn to the game board, changing the state of the board if a valid
    /// turn is provided. The board is left untouched if any part of the turn is illegal.
    ///
    /// A turn is either a single non-capturing move, or a chain of captures made by one piece.
    /// The chain must continue until that piece can no longer capture or has been crowned.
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
    fn apply_move(board_state: &mut BoardState, m: &Move) -> bool {
        let move_mask = m.mask();
        let was_king = board_state.is_king(m.source());

        if was_king {
            board_state.kings ^= move_mask;
        }
        if let Some(capture) = m.capture() {
            if board_state.is_king(capture) {
                board_state.kings ^= capture;
            }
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

    /// Removes the last turn and returns the state of the board, or None if only the
    /// initial state remains on the stack.
    pub fn pop_turn(&mut self) -> Option<BoardState> {
        match self.history.len() {
            // There should always be at least one state item on the stack.
            1 => None,
            _ => self.history.pop_back(),
        }
    }

    /// Returns a reference to the boards state stack. Useful for viewing the history of
    /// the board.
    pub fn state_stack(&self) -> &VecDeque<BoardState> {
        &self.history
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum BoardCreationError {
    #[error("Only a single piece can be placed per square.")]
    DuplicateAssignments,
}

#[derive(Debug)]
struct Placement {
    player: Player,
    square: Square,
    is_king: bool,
}

/// Used to create complex but safe board configurations with a builder pattern.
#[derive(Debug)]
pub struct BoardBuilder {
    current_player: Player,
    placements: Vec<Placement>,
    draw_rules: DrawRules,
}

impl BoardBuilder {
    /// Sets the current player the board will be built with.
    pub fn current_player(&mut self, player: Player) -> &mut Self {
        self.current_player = player;
        self
    }

    /// Sets the draw rules the board will be built with.
    pub fn draw_rules(&mut self, draw_rules: DrawRules) -> &mut Self {
        self.draw_rules = draw_rules;
        self
    }

    /// Adds a normal piece on the board.
    pub fn piece(&mut self, player: Player, square: Square) -> &mut Self {
        let placement = Placement {
            player,
            square,
            is_king: false,
        };
        self.placements.push(placement);
        self
    }

    /// Adds a king piece on the board.
    pub fn king(&mut self, player: Player, square: Square) -> &mut Self {
        let placement = Placement {
            player,
            square,
            is_king: true,
        };
        self.placements.push(placement);
        self
    }

    /// Attempts to construct a new [Board] instance given the previous details.
    /// An error will be returned if during the build process multiple pieces were placed
    /// on the same square.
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
        let board = Board::new(initial_state).with_draw_rules(self.draw_rules);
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
