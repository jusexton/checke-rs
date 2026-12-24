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
use crate::position::{Move, MoveValidator};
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
        for candidate in legal_turns(board.current_state()) {
            search.push_state(candidate.state);
            let score = -negamax(&mut search, self.lookahead - 1, 1, -WIN, -alpha);
            search.pop_turn();

            if score > alpha {
                alpha = score;
                best = Some(candidate.moves);
            }
        }

        best.map(|moves| Turn::new(moves).expect("converting a Move to a Move cannot fail"))
    }
}

// Scores the position for the player to move. This is minimax written from the point of view of
// whoever is moving: the opponent's best score, negated, is our score.
fn negamax(board: &mut Board, depth: u8, ply: i32, mut alpha: i32, beta: i32) -> i32 {
    let candidates = legal_turns(board.current_state());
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
        board.pop_turn();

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

// A complete turn and the position it leads to.
struct Candidate {
    moves: Vec<Move>,
    state: BoardState,
}

// Every complete turn the current player may make.
fn legal_turns(state: &BoardState) -> Vec<Candidate> {
    let validator = MoveValidator::new(state);
    let moves: Vec<Move> = state
        .current_player_pieces()
        .used_cells()
        .flat_map(|cell| validator.moves_from(cell))
        .collect();
    let must_capture = moves.iter().any(|m| m.capture().is_some());

    let mut turns = Vec::new();
    for m in moves {
        if m.capture().is_some() == must_capture {
            complete_turn(state.clone(), vec![m], &mut turns);
        }
    }
    turns
}

// Applies the last of `moves` to `state`, then follows every way of finishing the turn.
fn complete_turn(mut state: BoardState, moves: Vec<Move>, turns: &mut Vec<Candidate>) {
    let last = &moves[moves.len() - 1];
    let crowned = Board::apply_move(&mut state, last);

    if last.capture().is_some() && !crowned {
        let mut jumps = MoveValidator::new(&state).moves_from(last.destination());
        jumps.retain(|m| m.capture().is_some());

        if !jumps.is_empty() {
            for jump in jumps {
                let mut longer = moves.clone();
                longer.push(jump);
                complete_turn(state.clone(), longer, turns);
            }
            return;
        }
    }

    state.current_player = state.next_player();
    turns.push(Candidate { moves, state });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::BoardStatus;
    use crate::position::MoveIter;

    // The search relies on its own turn generation, so check it against the engine's rules in
    // every position of a few games.
    #[test]
    fn test_legal_turns_agree_with_the_board() {
        for seed in 0..20 {
            let mut board = Board::default();
            let mut choice: usize = seed;

            while board.status() == BoardStatus::OnGoing {
                let state = board.current_state().clone();
                let candidates = legal_turns(&state);

                for m in MoveIter::new(&state, state.current_player()) {
                    assert!(candidates.iter().any(|c| c.moves[0] == m));
                }
                for candidate in &candidates {
                    let turn = Turn::new(candidate.moves.clone()).unwrap();
                    assert_eq!(board.push_turn(turn), Ok(&candidate.state));
                    board.pop_turn();
                }

                choice = choice.wrapping_mul(31).wrapping_add(17);
                let chosen = &candidates[choice % candidates.len()];
                board.push_state(chosen.state.clone());
            }
        }
    }
}
