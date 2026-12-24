#![cfg(feature = "serde")]

use checke_rs::board::{Board, BoardState, DrawRules, Player};
use checke_rs::turn::Turn;

fn round_trip(board: &Board) -> Board {
    serde_json::from_str(&serde_json::to_string(board).unwrap()).unwrap()
}

#[test]
fn test_board_round_trips_with_its_history_and_rules() {
    let mut board = Board::with_draw_rules(DrawRules {
        move_limit: Some(12),
        repetition_limit: None,
    });
    board.push_turn("11-15").unwrap();
    board.resign(Player::Red).unwrap();

    let loaded = round_trip(&board);

    assert_eq!(loaded.draw_rules(), board.draw_rules());
    assert_eq!(loaded.state_stack(), board.state_stack());
    assert_eq!(loaded.turn_history(), board.turn_history());
    assert_eq!(loaded.status(), board.status());
}

#[test]
fn test_agreed_draw_round_trips() {
    let mut board = Board::default();
    board.agree_draw().unwrap();

    assert_eq!(round_trip(&board).status(), board.status());
}

#[test]
fn test_values_are_written_as_notation() {
    let turn = Turn::from_notation("1x10,10x19").unwrap();

    assert_eq!(serde_json::to_string(&turn).unwrap(), "\"1x10,10x19\"");
    assert_eq!(
        serde_json::from_str::<BoardState>("\"B:W18:B1\"")
            .unwrap()
            .to_fen(),
        "B:W18:B1"
    );
}

#[test]
fn test_illegal_saved_games_are_rejected() {
    let json = serde_json::to_string(&Board::default())
        .unwrap()
        .replace("\"turns\":[]", "\"turns\":[\"1-32\"]");

    assert!(serde_json::from_str::<Board>(&json).is_err());
}
