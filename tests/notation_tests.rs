use checke_rs::board::{
    Board, BoardBuilder, BoardCreationError, BoardState, BoardStatus, DrawReason, DrawRules, Player,
};
use checke_rs::fen::FenError;
use checke_rs::pdn::PdnError;
use checke_rs::position::{Move, MoveError, NotationError, Square};
use checke_rs::turn::Turn;
use test_case::test_case;

fn state(fen: &str) -> BoardState {
    fen.parse().unwrap()
}

fn load(pdn: &str) -> Board {
    Board::from_pdn(pdn, DrawRules::default()).unwrap()
}

#[test]
fn test_every_move_round_trips_through_its_notation() {
    for source in Square::iter() {
        for destination in Square::iter() {
            let m = Move::from_squares(source, destination);
            assert_eq!(Move::from_notation(&m.to_string()), Ok(m));
        }
    }
}

#[test]
fn test_only_diagonal_jumps_capture() {
    let jumps = Square::iter()
        .flat_map(|from| Square::iter().map(move |to| Move::from_squares(from, to)))
        .filter(|m| m.capture().is_some())
        .count();

    // 18 starting squares for each of the two diagonals, in both directions.
    assert_eq!(jumps, 72);
    assert_eq!(
        Move::from_squares(Square::One, Square::Nine).capture(),
        None
    );
}

#[test_case("-5", NotationError::InvalidFormat; "no source")]
#[test_case("5-", NotationError::InvalidFormat; "no destination")]
#[test_case("+1-5", NotationError::InvalidFormat)]
#[test_case("1-5-9", NotationError::InvalidFormat)]
#[test_case("0-5", NotationError::InvalidFormat)]
#[test_case("1-33", NotationError::OutOfRange)]
#[test_case("1-999", NotationError::OutOfRange)]
fn test_push_turn_reports_why_notation_is_wrong(text: &str, expected: NotationError) {
    let result = Board::default().push_turn(text).map(|_| ());

    assert_eq!(result, Err(MoveError::InvalidNotation(expected)));
}

#[test]
fn test_fen_of_the_starting_position() {
    let fen = "B:W21,22,23,24,25,26,27,28,29,30,31,32:B1,2,3,4,5,6,7,8,9,10,11,12";

    assert_eq!(BoardState::default().to_fen(), fen);
    assert_eq!(state(fen), BoardState::default());
}

#[test]
fn test_fen_accepts_either_order_kings_and_a_full_stop() {
    let parsed = state("W:B12,K25:WK10,18.");

    assert_eq!(parsed.current_player(), Player::Red);
    assert_eq!(parsed.to_fen(), "W:WK10,18:B12,K25");
}

#[test]
fn test_fen_allows_a_side_without_pieces() {
    assert_eq!(state("B:W:B1").to_fen(), "B:W:B1");
}

#[test_case("")]
#[test_case("B:W18")]
#[test_case("X:W18:B1")]
#[test_case("B:W18:W1")]
#[test_case("B:é:B1")]
fn test_malformed_fen(fen: &str) {
    assert_eq!(fen.parse::<BoardState>(), Err(FenError::InvalidFormat));
}

#[test_case("B:W18:B18", BoardCreationError::DuplicateAssignments)]
#[test_case("B:W18:B4,4", BoardCreationError::DuplicateAssignments)]
#[test_case("B:W1:B10", BoardCreationError::UncrownedPieceOnKingRow { square: Square::One })]
#[test_case("B:W18:B29", BoardCreationError::UncrownedPieceOnKingRow { square: Square::TwentyNine })]
#[test_case(
    "B:W18:B1,2,3,4,5,6,7,8,9,10,11,12,13",
    BoardCreationError::TooManyPieces { player: Player::Black }
)]
fn test_impossible_fen(fen: &str, expected: BoardCreationError) {
    assert_eq!(
        fen.parse::<BoardState>(),
        Err(FenError::InvalidPosition(expected))
    );
}

#[test]
fn test_builder_rejects_impossible_positions() {
    let crowning_row = BoardBuilder::default()
        .piece(Player::Red, Square::Two)
        .build();
    assert_eq!(
        crowning_row.unwrap_err(),
        BoardCreationError::UncrownedPieceOnKingRow {
            square: Square::Two
        }
    );

    let mut builder = BoardBuilder::default();
    for square in Square::iter().skip(4).take(13) {
        builder.piece(Player::Red, square);
    }
    assert_eq!(
        builder.build().unwrap_err(),
        BoardCreationError::TooManyPieces {
            player: Player::Red
        }
    );
}

#[test]
fn test_from_state_checks_the_position() {
    let mut light_square = BoardState::empty();
    light_square.red_pieces = checke_rs::bitboard::BitBoard::new(1);
    assert_eq!(
        Board::from_state(light_square, DrawRules::default()).unwrap_err(),
        BoardCreationError::PieceOnLightSquare
    );

    let mut stray_king = BoardState::empty();
    stray_king.kings = checke_rs::bitboard::BitBoard::new(2);
    assert_eq!(
        Board::from_state(stray_king, DrawRules::default()).unwrap_err(),
        BoardCreationError::KingWithoutPiece
    );
}

#[test]
fn test_turn_history_follows_pushes_and_pops() {
    let mut board = Board::default();
    board.push_turn("11-15").unwrap();
    board.push_turn("23-19").unwrap();
    board.push_turn("1-32").unwrap_err();
    board.pop_turn();

    assert_eq!(
        board.turn_history(),
        [Turn::from_notation("11-15").unwrap()]
    );
}

#[test]
fn test_resignation_can_be_undone() {
    let mut board = Board::default();
    board.push_turn("11-15").unwrap();
    board.resign(Player::Black).unwrap();

    assert_eq!(board.resigned_player(), Some(Player::Black));
    assert!(board.legal_turns().is_empty());
    assert_eq!(board.agree_draw(), Err(MoveError::GameConcluded));
    assert_eq!(
        board.push_turn("23-19").unwrap_err(),
        MoveError::GameConcluded
    );

    board.pop_turn();
    assert_eq!(board.status(), BoardStatus::OnGoing);
    assert_eq!(board.resigned_player(), None);
}

#[test]
fn test_resignation_can_be_withdrawn_before_any_turn() {
    let mut board = Board::default();
    board.resign(Player::Red).unwrap();

    assert_eq!(board.pop_turn(), None);
    assert_eq!(board.status(), BoardStatus::OnGoing);
}

#[test]
fn test_agreed_draw() {
    let mut board = Board::default();
    board.agree_draw().unwrap();

    assert_eq!(
        board.status(),
        BoardStatus::Draw {
            reason: DrawReason::Agreement
        }
    );
}

#[test]
fn test_pdn_round_trips_a_custom_game() {
    let mut board = Board::from_state(state("W:WK32:BK1,6"), DrawRules::none()).unwrap();
    for _ in 0..12 {
        let turn = board.legal_turns().remove(0);
        board.push_turn(turn).unwrap();
    }

    let pdn = board.to_pdn();
    assert!(pdn.contains("[SetUp \"1\"]\n[FEN \"W:WK32:BK1,6\"]\n"));
    assert!(pdn.contains("\n1... "));
    assert!(pdn.lines().all(|line| line.len() <= 80));

    let loaded = Board::from_pdn(&pdn, DrawRules::none()).unwrap();
    assert_eq!(loaded.turn_history(), board.turn_history());
    assert_eq!(loaded.state_stack(), board.state_stack());
}

#[test_case(Player::Black, "1-0")]
#[test_case(Player::Red, "0-1")]
fn test_pdn_round_trips_a_resignation(player: Player, result: &str) {
    let mut board = Board::default();
    board.push_turn("11-15").unwrap();
    board.resign(player).unwrap();

    let pdn = board.to_pdn();

    assert!(pdn.ends_with(&format!("1. 11-15 {result}\n")));
    assert_eq!(load(&pdn).resigned_player(), Some(player));
}

#[test]
fn test_pdn_reads_comments_variations_annotations_and_only_one_game() {
    let board = load(
        "\u{feff}[Event \"A \\\"game\\\" [with] brackets\"]
         [Black \"Someone\"]

         1. 9-13! {a comment (with brackets)} 24-20 (24-19 {aside} (22-18)) ; rest of line
         2.5-9?? $2 20-16 * [Event \"Next\"] 1. 11-15 *",
    );

    let played: Vec<String> = board
        .turn_history()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(played, ["9-13", "24-20", "5-9", "20-16"]);
    assert_eq!(board.status(), BoardStatus::OnGoing);
}

#[test_case("1x10x19"; "every square")]
#[test_case("1x19"; "start and end only")]
fn test_pdn_reads_multi_jumps(jump: &str) {
    let board = load(&format!("[FEN \"B:W6,15,32:B1\"] {jump}"));

    assert_eq!(board.turn_history()[0].to_string(), "1x10,10x19");
}

#[test]
fn test_pdn_rejects_an_ambiguous_shortened_jump() {
    // The king on 2 can capture all four pieces going either way round, ending where it began.
    let result = Board::from_pdn("[FEN \"B:W6,7,14,15:BK2\"] 2x2", DrawRules::default());

    assert_eq!(
        result.unwrap_err(),
        PdnError::AmbiguousMove {
            text: "2x2".to_string()
        }
    );
}

#[test_case("1. 11-16 11-16")]
#[test_case("1. 9x18")]
fn test_pdn_rejects_illegal_moves(pdn: &str) {
    let result = Board::from_pdn(pdn, DrawRules::default());

    assert!(matches!(result, Err(PdnError::IllegalMove { .. })));
}

#[test_case("[Event \"unclosed"; "tag")]
#[test_case("11-15 {unclosed"; "comment")]
#[test_case("11-15 (unclosed"; "variation")]
#[test_case("11-15 )"; "stray bracket")]
fn test_malformed_pdn(pdn: &str) {
    let result = Board::from_pdn(pdn, DrawRules::default());

    assert_eq!(result.unwrap_err(), PdnError::Malformed);
}
