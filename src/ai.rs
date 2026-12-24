//! A computer opponent.
//!
//! [Ai] picks a turn by searching ahead with the minimax algorithm: it assumes that each player
//! will choose whatever is best for them. Alpha-beta pruning skips the lines that cannot change
//! the result.
//!
//! ```
//! use checke_rs::ai::Ai;
//! use checke_rs::board::Board;
//!
//! let ai = Ai::new(4);
//! let mut board = Board::default();
//!
//! if let Some(turn) = ai.best_turn(&board) {
//!     board.push_turn(turn)?;
//! }
//! # Ok::<(), checke_rs::position::MoveError>(())
//! ```

use crate::board::{Board, BoardState, Player};
use crate::movegen;
use crate::turn::Turn;

// Larger than any evaluation. A loss `ply` turns ahead scores `ply - WIN`.
const WIN: i32 = 1_000_000;

const MAN_VALUE: i32 = 100;
const KING_VALUE: i32 = 160;
// Per row an uncrowned piece has travelled towards being crowned.
const ADVANCEMENT_VALUE: i32 = 3;
// For an uncrowned piece still guarding its home row.
const BACK_ROW_VALUE: i32 = 8;

/// A computer player whose strength is set by how far it looks ahead.
///
/// The choice is deterministic: the same game always gets the same answer.
#[derive(Copy, Clone, Debug)]
pub struct Ai {
    lookahead: u8,
}

impl Ai {
    /// Creates a player that looks `lookahead` turns ahead, counting the turns of both players.
    /// Higher values play better and take exponentially longer. A value of 0 is treated as 1.
    ///
    /// The search goes further than this where needed to finish an exchange of captures, so
    /// that it does not count a piece as won just before it is recaptured.
    pub fn new(lookahead: u8) -> Self {
        Ai {
            lookahead: lookahead.max(1),
        }
    }

    /// Returns how many turns ahead this player looks.
    pub fn lookahead(&self) -> u8 {
        self.lookahead
    }

    /// Returns the best turn found for the current player, or `None` if the game is over.
    ///
    /// The whole [Board] is used rather than a single state, so that the
    /// [DrawRules](crate::board::DrawRules) and earlier positions are taken into account. The
    /// board is not changed.
    ///
    /// ```
    /// use checke_rs::ai::Ai;
    /// use checke_rs::board::{BoardBuilder, Player};
    /// use checke_rs::position::Square;
    /// use checke_rs::turn::Turn;
    ///
    /// let board = BoardBuilder::default()
    ///     .piece(Player::Black, Square::One)
    ///     .piece(Player::Red, Square::Six)
    ///     .piece(Player::Red, Square::Fifteen)
    ///     .build()
    ///     .unwrap();
    ///
    /// // Both jumps are part of the same turn.
    /// assert_eq!(
    ///     Ai::new(1).best_turn(&board),
    ///     Turn::from_notation("1x10,10x19").ok()
    /// );
    /// ```
    pub fn best_turn(&self, board: &Board) -> Option<Turn> {
        if board.is_game_concluded() {
            return None;
        }

        let mut search = board.fork();
        let mut best = None;
        let mut alpha = -WIN;
        for candidate in movegen::successors(board.current_state()) {
            search.push_state(candidate.state);
            let score = -negamax(&mut search, self.lookahead - 1, 1, -WIN, -alpha);
            search.pop_state();

            if score > alpha {
                alpha = score;
                best = Some(candidate.moves);
            }
        }

        best.map(Turn::from_moves)
    }
}

// Scores the position for the player to move. This is minimax written from the point of view of
// whoever is moving: the opponent's best score, negated, is our score.
fn negamax(board: &mut Board, depth: u8, ply: i32, mut alpha: i32, beta: i32) -> i32 {
    let candidates = movegen::successors(board.current_state());
    // Having no legal turn loses, even if a draw rule is met too.
    let Some(first) = candidates.first() else {
        return ply - WIN;
    };
    if board.draw_reason().is_some() {
        return 0;
    }
    // Captures are mandatory, so if one turn is a capture they all are.
    if depth == 0 && first.moves[0].capture().is_none() {
        return evaluate(board.current_state());
    }

    for candidate in candidates {
        board.push_state(candidate.state);
        let score = -negamax(board, depth.saturating_sub(1), ply + 1, -beta, -alpha);
        board.pop_state();

        if score >= beta {
            return beta;
        }
        alpha = alpha.max(score);
    }
    alpha
}

// Estimates how good a position is for the player to move.
fn evaluate(state: &BoardState) -> i32 {
    state
        .squares()
        .filter_map(|(square, piece)| Some((square, piece?)))
        .map(|(square, piece)| {
            let value = if piece.is_king {
                KING_VALUE
            } else {
                let rows_travelled = match piece.player {
                    Player::Black => square.row(),
                    Player::Red => 7 - square.row(),
                } as i32;
                let back_row = if rows_travelled == 0 {
                    BACK_ROW_VALUE
                } else {
                    0
                };
                MAN_VALUE + ADVANCEMENT_VALUE * rows_travelled + back_row
            };

            if piece.player == state.current_player() {
                value
            } else {
                -value
            }
        })
        .sum()
}
