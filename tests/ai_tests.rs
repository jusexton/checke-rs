use checke_rs::ai::Ai;
use checke_rs::board::{Board, BoardBuilder, BoardStatus, DrawRules, Player};
use checke_rs::position::Square;
use checke_rs::turn::Turn;

fn turn(notation: &str) -> Turn {
    Turn::from_notation(notation).unwrap()
}

#[test]
fn test_zero_lookahead_is_treated_as_one() {
    assert_eq!(Ai::new(0).lookahead(), 1);
}

#[test]
fn test_best_turn_does_not_change_the_board() {
    let board = Board::default();

    assert!(Ai::new(4).best_turn(&board).is_some());

    assert_eq!(board.state_stack().len(), 1);
    assert_eq!(board.current_state(), Board::default().current_state());
}

#[test]
fn test_no_turn_when_player_has_lost() {
    let board = BoardBuilder::default()
        .piece(Player::Red, Square::ThirtyTwo)
        .build()
        .unwrap();

    assert_eq!(Ai::new(3).best_turn(&board), None);
}

#[test]
fn test_no_turn_when_game_is_drawn() {
    let board = BoardBuilder::default()
        .king(Player::Black, Square::One)
        .king(Player::Red, Square::ThirtyTwo)
        .draw_rules(DrawRules {
            move_limit: Some(0),
            repetition_limit: None,
        })
        .build()
        .unwrap();

    assert_eq!(Ai::new(3).best_turn(&board), None);
}

#[test]
fn test_takes_a_winning_turn() {
    let mut board = BoardBuilder::default()
        .piece(Player::Black, Square::Thirteen)
        .piece(Player::Black, Square::Fourteen)
        .piece(Player::Red, Square::TwentyOne)
        .build()
        .unwrap();

    let best = Ai::new(3).best_turn(&board).unwrap();

    assert_eq!(best, turn("13-17"));
    board.push_turn(best).unwrap();
    assert_eq!(
        board.status(),
        BoardStatus::Complete {
            winner: Player::Black
        }
    );
}

#[test]
fn test_looks_past_its_lookahead_to_finish_an_exchange() {
    let board = BoardBuilder::default()
        .piece(Player::Black, Square::Nine)
        .piece(Player::Red, Square::Eighteen)
        .build()
        .unwrap();

    assert_eq!(Ai::new(1).best_turn(&board), Some(turn("9-13")));
}

fn board_where_red_can_repeat(
    black_kings: &[Square],
    red_kings: &[Square],
    turns: [&str; 3],
) -> Board {
    let mut builder = BoardBuilder::default();
    builder.draw_rules(DrawRules {
        move_limit: None,
        repetition_limit: Some(2),
    });
    for &square in black_kings {
        builder.king(Player::Black, square);
    }
    for &square in red_kings {
        builder.king(Player::Red, square);
    }

    let mut board = builder.build().unwrap();
    for turn in turns {
        board.push_turn(turn).unwrap();
    }
    board
}

#[test]
fn test_losing_player_takes_a_draw_by_repetition() {
    let board = board_where_red_can_repeat(
        &[Square::One, Square::Two],
        &[Square::TwentyFour],
        ["1-5", "24-28", "5-1"],
    );

    assert_eq!(Ai::new(1).best_turn(&board), Some(turn("28-24")));
}

#[test]
fn test_winning_player_avoids_a_draw_by_repetition() {
    let board = board_where_red_can_repeat(
        &[Square::One],
        &[Square::TwentyOne, Square::ThirtyTwo],
        ["1-5", "32-28", "5-1"],
    );

    let best = Ai::new(1).best_turn(&board).unwrap();

    assert_ne!(best, turn("28-32"));
}

#[test]
fn test_can_play_a_whole_game() {
    let players = [Ai::new(4), Ai::new(1)];
    let mut board = Board::default();

    while board.status() == BoardStatus::OnGoing {
        let ai = players[(board.state_stack().len() - 1) % 2];
        let best = ai.best_turn(&board).unwrap();
        board.push_turn(best).unwrap();
    }

    assert_eq!(Ai::new(1).best_turn(&board), None);
}
