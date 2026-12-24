use checke_rs::board::{Board, BoardState, BoardStatus, Player};
use checke_rs::position::{Move, MoveIter, MoveValidator, Square};

/// Plays many games, choosing turns in a fixed pseudorandom way, and calls `check` on each
/// position along the way.
fn for_each_position(mut check: impl FnMut(&mut Board)) {
    let mut seed: u64 = 1;
    for _ in 0..200 {
        let mut board = Board::default();
        while board.status() == BoardStatus::OnGoing {
            check(&mut board);

            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let mut turns = board.legal_turns();
            let turn = turns.swap_remove((seed >> 33) as usize % turns.len());
            board.push_turn(turn).unwrap();
        }
    }
}

// Moves are generated from whole bitboards but validated one at a time, so the two can be
// checked against each other.
#[test]
fn test_generated_moves_are_exactly_the_valid_ones() {
    for_each_position(|board| {
        let state: &BoardState = board.current_state();
        let validator = MoveValidator::new(state);
        let generated: Vec<Move> = MoveIter::new(state, state.current_player()).collect();

        for source in Square::iter() {
            for destination in Square::iter() {
                let m = Move::from_squares(source, destination);
                assert_eq!(
                    generated.contains(&m),
                    validator.validate(m).is_ok(),
                    "{m} in {}",
                    state.to_fen()
                );
            }
        }
    });
}

#[test]
fn test_every_legal_turn_can_be_pushed() {
    for_each_position(|board| {
        let turns = board.legal_turns();
        assert!(!turns.is_empty());

        for turn in turns {
            board.push_turn(turn).unwrap();
            board.pop_turn();
        }
    });
}

#[test]
fn test_a_piece_on_a_light_square_is_ignored() {
    let mut state = BoardState::default();
    state.black_pieces = state.black_pieces | checke_rs::bitboard::BitBoard::new(1 << 39);

    assert_eq!(state.legal_turns().len(), 7);
}

#[test]
fn test_move_iter_yields_nothing_for_the_waiting_player() {
    let state = BoardState::default();

    assert_eq!(MoveIter::new(&state, Player::Red).count(), 0);
}
