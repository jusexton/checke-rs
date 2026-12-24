use checke_rs::bitboard::{BitBoard, MonoBitBoard};
use checke_rs::board::{
    Board, BoardBuilder, BoardCreationError, BoardState, BoardStatus, DrawReason, DrawRules, Piece,
    Player, INITIAL_KINGS, INITIAL_RED_PIECES,
};
use checke_rs::position::{Move, MoveError, MoveIter, Square};
use checke_rs::turn::Turn;

#[test]
fn test_board_initialization() {
    let board = Board::default();

    assert_eq!(board.current_state().current_player, Player::Black);
    assert_eq!(board.status(), BoardStatus::OnGoing);
}

#[test]
fn test_push_turn_with_single_move() {
    let mut board = Board::default();

    let board_state = board.push_turn("11x15").unwrap();

    assert_eq!(board_state.current_player, Player::Red);
    assert_eq!(board_state.red_pieces, INITIAL_RED_PIECES);
    assert_eq!(
        board_state.black_pieces,
        BitBoard::new(0b01010101_10101010_01010001_00001000_00000000_00000000_00000000_00000000)
    );
    assert_eq!(board_state.kings, INITIAL_KINGS);
}

#[test]
fn test_push_turn_with_many_moves() {
    let mut board = Board::default();

    let board_state = board.push_turn("11x16").unwrap();
    assert_eq!(board_state.current_player, Player::Red);
    assert_eq!(board_state.red_pieces, INITIAL_RED_PIECES);
    assert_eq!(
        board_state.black_pieces,
        BitBoard::new(0b01010101_10101010_01010001_00000010_00000000_00000000_00000000_00000000)
    );
    assert_eq!(board_state.kings, INITIAL_KINGS);

    let board_state = board.push_turn("24x19").unwrap();
    assert_eq!(board_state.current_player, Player::Black);
    assert_eq!(
        board_state.red_pieces,
        BitBoard::new(0b00000000_00000000_00000000_00000000_00000100_10101000_01010101_10101010)
    );
    assert_eq!(
        board_state.black_pieces,
        BitBoard::new(0b01010101_10101010_01010001_00000010_00000000_00000000_00000000_00000000)
    );
    assert_eq!(board_state.kings, INITIAL_KINGS);
}

#[test]
fn test_pop_turn() {
    let mut board = Board::default();

    let board_state = board.push_turn("11x16").unwrap();
    assert_eq!(board_state.current_player, Player::Red);
    assert_eq!(board_state.red_pieces, INITIAL_RED_PIECES);
    assert_eq!(
        board_state.black_pieces,
        BitBoard::new(0b01010101_10101010_01010001_00000010_00000000_00000000_00000000_00000000)
    );
    assert_eq!(board_state.kings, INITIAL_KINGS);

    let board_state = board.pop_turn().unwrap();
    assert_eq!(board_state.current_player, Player::Red);
    assert_eq!(board_state.red_pieces, INITIAL_RED_PIECES);
    assert_eq!(
        board_state.black_pieces,
        BitBoard::new(0b01010101_10101010_01010001_00000010_00000000_00000000_00000000_00000000)
    );
    assert_eq!(board_state.kings, INITIAL_KINGS);

    assert_eq!(board.current_state(), &BoardState::default())
}

#[test]
fn test_pop_turn_returns_none_when_no_turns_left_to_pop() {
    let mut board = Board::default();

    let board_state = board.pop_turn();

    assert!(board_state.is_none())
}

#[test]
fn test_push_turn_with_destination_occupied_error() {
    let mut board = Board::default();

    let result = board.push_turn("1x6");

    let error = result
        .expect_err("Expected error to occur when moving a piece to an already occupied square.");
    assert_eq!(error, MoveError::DestinationOccupied)
}

#[test]
fn test_push_turn_with_wrong_player_piece_error() {
    let mut board = Board::default();

    let result = board.push_turn("23x18");

    let error = result.expect_err("Expected error to occur when selecting incorrect player piece.");
    assert_eq!(error, MoveError::WrongPlayerPiece)
}

#[test]
fn test_push_turn_with_no_player_piece_error() {
    let mut board = Board::default();

    let result = board.push_turn("18x15");

    let error = result.expect_err(
        "Expected error to occur when selecting a square that does not contain a piece.",
    );
    assert_eq!(error, MoveError::NoPieceAtSource)
}

#[test]
fn test_simple_board_creation() {
    let board = BoardBuilder::default()
        .current_player(Player::Red)
        .piece(Player::Red, Square::Six)
        .piece(Player::Black, Square::Eighteen)
        .king(Player::Black, Square::Eight)
        .build()
        .unwrap();

    let current_state = board.current_state();
    assert_eq!(current_state.current_player, Player::Red);

    let expected_black_pieces =
        BitBoard::new(0b00000000_00000010_00000000_00000000_00010000_00000000_00000000_00000000);
    assert_eq!(current_state.black_pieces(), expected_black_pieces);

    let expected_red_pieces =
        BitBoard::new(0b00000000_00100000_00000000_00000000_00000000_00000000_00000000_00000000);
    assert_eq!(current_state.red_pieces(), expected_red_pieces);

    let expected_kings =
        BitBoard::new(0b00000000_00000010_00000000_00000000_00000000_00000000_00000000_00000000);
    assert_eq!(current_state.all_kings(), expected_kings);
}

#[test]
fn test_board_builder_returns_error_when_multiple_placements_on_same_square() {
    let build_result = BoardBuilder::default()
        .piece(Player::Red, Square::Six)
        .piece(Player::Black, Square::Six)
        .build();

    assert_eq!(
        build_result.unwrap_err(),
        BoardCreationError::DuplicateAssignments
    );
}

/// Black can capture from nine, either once or (via one and ten) twice.
fn double_jump_board() -> Board {
    BoardBuilder::default()
        .piece(Player::Black, Square::One)
        .piece(Player::Red, Square::Six)
        .piece(Player::Red, Square::Fifteen)
        .piece(Player::Red, Square::ThirtyTwo)
        .build()
        .unwrap()
}

fn assert_turn_rejected(mut board: Board, turn: &str, expected: MoveError) {
    let before = board.current_state().clone();

    assert_eq!(board.push_turn(turn).unwrap_err(), expected);
    assert_eq!(board.current_state(), &before);
}

#[test]
fn test_cannot_jump_an_empty_square() {
    assert_turn_rejected(Board::default(), "9x18", MoveError::InvalidCapture);
}

#[test]
fn test_turn_cannot_move_two_pieces() {
    assert_turn_rejected(
        Board::default(),
        "9x13,10x14",
        MoveError::IllegalContinuation,
    );
}

#[test]
fn test_turn_cannot_move_a_piece_twice_without_capturing() {
    assert_turn_rejected(
        Board::default(),
        "11x15,15x18",
        MoveError::IllegalContinuation,
    );
}

#[test]
fn test_turn_cannot_be_empty() {
    let mut board = Board::default();
    let turn = Turn::new(Vec::<Move>::new()).unwrap();

    assert_eq!(board.push_turn(turn).unwrap_err(), MoveError::EmptyTurn);
}

#[test]
fn test_capture_is_mandatory() {
    assert_turn_rejected(double_jump_board(), "1x5", MoveError::CaptureRequired);
}

#[test]
fn test_multi_jump_must_be_completed() {
    assert_turn_rejected(double_jump_board(), "1x10", MoveError::IncompleteJump);
}

#[test]
fn test_multi_jump_captures_every_jumped_piece() {
    let mut board = double_jump_board();

    let state = board.push_turn("1x10,10x19").unwrap();

    assert_eq!(state.red_pieces, MonoBitBoard::from(Square::ThirtyTwo));
    assert_eq!(state.black_pieces, MonoBitBoard::from(Square::Nineteen));
}

#[test]
fn test_crowning_ends_the_turn() {
    let mut board = BoardBuilder::default()
        .piece(Player::Black, Square::TwentyTwo)
        .piece(Player::Red, Square::TwentySix)
        .piece(Player::Red, Square::TwentySeven)
        .build()
        .unwrap();

    assert_eq!(
        board.push_turn("22x31,31x24").unwrap_err(),
        MoveError::IllegalContinuation
    );

    let state = board.push_turn("22x31").unwrap();
    assert!(state.is_king(MonoBitBoard::from(Square::ThirtyOne)));
}

#[test]
fn test_king_stays_crowned_when_entering_a_king_row() {
    let mut board = BoardBuilder::default()
        .king(Player::Black, Square::TwentyFive)
        .piece(Player::Red, Square::TwentyOne)
        .build()
        .unwrap();

    let state = board.push_turn("25x30").unwrap();

    assert!(state.is_king(MonoBitBoard::from(Square::Thirty)));
}

#[test]
fn test_captured_king_loses_its_crown() {
    let mut board = BoardBuilder::default()
        .piece(Player::Black, Square::Nine)
        .king(Player::Red, Square::Fourteen)
        .piece(Player::Red, Square::ThirtyTwo)
        .build()
        .unwrap();

    let state = board.push_turn("9x18").unwrap();

    assert_eq!(state.all_kings(), INITIAL_KINGS);
}

#[test]
fn test_black_kings_only_returns_kings() {
    let board = Board::default();

    assert_eq!(board.current_state().black_kings(), INITIAL_KINGS);
}

#[test]
fn test_move_iter_yields_every_opening_move() {
    let board = Board::default();

    let moves = MoveIter::new(board.current_state(), Player::Black).count();

    assert_eq!(moves, 7);
}

#[test]
fn test_full_game_from_opening_to_win() {
    let turns = [
        "9-13",
        "24-20",
        "5-9",
        "20-16",
        "11x20",
        "27-24",
        "20x27",
        "31x24",
        "10-14",
        "24-20",
        "1-5",
        "21-17",
        "14x21",
        "22-17",
        "13x22,22x31",
        "23-19",
        "6-10",
        "20-16",
        "10-14",
        "30-26",
        "21x30",
        "19-15",
        "12x19",
        "26-22",
        "14-17",
        "22x13,13x6",
        "2x9",
        "32-27",
        "31x24",
        "15-11",
        "8x15",
        "29-25",
        "30x21",
    ];
    let mut board = Board::default();

    for turn in turns {
        assert_eq!(board.status(), BoardStatus::OnGoing);
        board.push_turn(turn).unwrap();
    }

    assert_eq!(
        board.status(),
        BoardStatus::Complete {
            winner: Player::Black
        }
    );
}

/// A lone king each. Repeating [KING_SHUFFLE] returns to this position.
fn two_kings_board(draw_rules: DrawRules) -> Board {
    BoardBuilder::default()
        .king(Player::Black, Square::One)
        .king(Player::Red, Square::ThirtyTwo)
        .draw_rules(draw_rules)
        .build()
        .unwrap()
}

const KING_SHUFFLE: [&str; 4] = ["1-5", "32-28", "5-1", "28-32"];

fn push_all(board: &mut Board, turns: &[&str]) {
    for &turn in turns {
        assert_eq!(board.status(), BoardStatus::OnGoing);
        board.push_turn(turn).unwrap();
    }
}

const DRAW_BY_REPETITION: BoardStatus = BoardStatus::Draw {
    reason: DrawReason::Repetition,
};

const DRAW_BY_MOVE_LIMIT: BoardStatus = BoardStatus::Draw {
    reason: DrawReason::MoveLimit,
};

fn move_limit(limit: u32) -> DrawRules {
    DrawRules {
        move_limit: Some(limit),
        repetition_limit: None,
    }
}

#[test]
fn test_third_occurrence_of_a_position_is_a_draw_by_default() {
    let mut board = two_kings_board(DrawRules::default());

    push_all(&mut board, &KING_SHUFFLE);
    push_all(&mut board, &KING_SHUFFLE);

    assert_eq!(board.status(), DRAW_BY_REPETITION);
    assert!(board.is_game_concluded());
    assert_eq!(
        board.push_turn("1-5").unwrap_err(),
        MoveError::GameConcluded
    );

    board.pop_turn();
    assert_eq!(board.status(), BoardStatus::OnGoing);
}

#[test]
fn test_repetition_limit_is_configurable() {
    let mut board = two_kings_board(DrawRules {
        repetition_limit: Some(2),
        ..DrawRules::default()
    });

    push_all(&mut board, &KING_SHUFFLE);

    assert_eq!(board.status(), DRAW_BY_REPETITION);
}

#[test]
fn test_draw_rules_can_be_disabled() {
    let mut board = two_kings_board(DrawRules::none());

    for _ in 0..50 {
        push_all(&mut board, &KING_SHUFFLE);
    }

    assert_eq!(board.status(), BoardStatus::OnGoing);
}

#[test]
fn test_default_move_limit_is_forty_moves_each() {
    let mut board = two_kings_board(DrawRules {
        repetition_limit: None,
        ..DrawRules::default()
    });

    for _ in 0..20 {
        push_all(&mut board, &KING_SHUFFLE);
    }

    assert_eq!(board.status(), DRAW_BY_MOVE_LIMIT);
}

#[test]
fn test_uncrowned_piece_moving_resets_move_limit() {
    let mut board = BoardBuilder::default()
        .king(Player::Black, Square::One)
        .piece(Player::Black, Square::Twelve)
        .king(Player::Red, Square::ThirtyTwo)
        .draw_rules(move_limit(2))
        .build()
        .unwrap();

    push_all(
        &mut board,
        &["1-5", "32-28", "12-16", "28-32", "5-1", "32-28", "1-5"],
    );

    assert_eq!(board.status(), DRAW_BY_MOVE_LIMIT);
}

#[test]
fn test_capturing_a_king_resets_move_limit() {
    let mut board = BoardBuilder::default()
        .king(Player::Black, Square::Nine)
        .king(Player::Red, Square::Fourteen)
        .king(Player::Red, Square::ThirtyTwo)
        .draw_rules(move_limit(1))
        .build()
        .unwrap();

    push_all(&mut board, &["9x18", "32-28", "18-22"]);

    assert_eq!(board.status(), DRAW_BY_MOVE_LIMIT);
}

#[test]
fn test_having_no_moves_loses_even_when_a_draw_rule_is_met() {
    let board = BoardBuilder::default()
        .draw_rules(move_limit(0))
        .build()
        .unwrap();

    assert_eq!(
        board.status(),
        BoardStatus::Complete {
            winner: Player::Red
        }
    );
}

#[test]
fn test_squares_yields_every_square_with_its_piece() {
    let board = BoardBuilder::default()
        .piece(Player::Black, Square::Three)
        .king(Player::Red, Square::Twenty)
        .build()
        .unwrap();

    let squares: Vec<_> = board.current_state().squares().collect();
    let occupied: Vec<_> = squares
        .iter()
        .filter_map(|&(square, piece)| Some((square, piece?)))
        .collect();

    assert_eq!(squares.len(), 32);
    assert_eq!(
        occupied,
        [
            (
                Square::Three,
                Piece {
                    player: Player::Black,
                    is_king: false
                }
            ),
            (
                Square::Twenty,
                Piece {
                    player: Player::Red,
                    is_king: true
                }
            ),
        ]
    );
}

#[test]
fn test_capturing_the_last_piece_wins_the_game() {
    let mut board = BoardBuilder::default()
        .piece(Player::Black, Square::Nine)
        .piece(Player::Red, Square::Fourteen)
        .build()
        .unwrap();

    board.push_turn("9x18").unwrap();

    assert_eq!(
        board.status(),
        BoardStatus::Complete {
            winner: Player::Black
        }
    );
    assert_eq!(
        board.push_turn("18x22").unwrap_err(),
        MoveError::GameConcluded
    );
}
