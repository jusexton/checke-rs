# checke-rs

![](https://github.com/jsextonn/checke-rs/workflows/build/badge.svg)

Feature rich and easy to use checkers engine written in the rust programming language.

## Quick Look

```rust
use checke_rs::board::Board;

fn main() {
    // Initializes a new board with classical checkers starting positions.
    let mut board = Board::default();

    // Commence the game by pushing turns. Black moves first.
    // Turns can be represented by many different types. A multi-jump is written as
    // a comma separated list of captures, such as "1x10,10x19".
    board.push_turn("11-15").unwrap();

    // Easily revert turns by popping the last turn made.
    let popped_state = board.pop_turn();

    // The state of the game can easily be iterated via history.
    for state in board.state_stack() {
        // Iterate each state the board was ever in
    }

    // Convenient methods for retrieving commonly accessed state.
    let initial_state = board.initial_state();
    let current_state = board.current_state();

    // Board state contains the state of the game at a given point in time.
    let black_pieces = current_state.black_pieces();
    let red_kings = current_state.red_kings();
}
```

## Computer Opponent

`Ai` chooses turns using minimax with alpha-beta pruning. Its difficulty is the number of turns it
looks ahead, counting the turns of both players.

```rust
use checke_rs::ai::Ai;
use checke_rs::board::Board;

fn main() {
    let ai = Ai::new(6);
    let mut board = Board::default();

    // `None` means the game is over.
    if let Some(turn) = ai.best_turn(&board) {
        board.push_turn(turn).unwrap();
    }
}
```

## Listing and Recording Turns

```rust
use checke_rs::board::{Board, DrawRules};

fn main() {
    let mut board = Board::default();

    // Every complete turn, including multi-jumps.
    for turn in board.legal_turns() {
        println!("{turn}");
    }
    board.push_turn("11-15").unwrap();

    // Save the game as PDN and load it again.
    let saved = board.to_pdn();
    let loaded = Board::from_pdn(&saved, DrawRules::default()).unwrap();
    assert_eq!(loaded.turn_history(), board.turn_history());

    // Single positions can be written as FEN.
    println!("{}", board.current_state().to_fen());
}
```

Games can also end by `Board::resign` or `Board::agree_draw`.

Enable the `serde` feature to serialize boards, positions and turns.

## Documentation

Run `cargo doc --open` for the full API guide, including square numbering, how turns are written
and examples for each type.

## Rules

Turns are validated against American checkers rules: captures are mandatory, a multi-jump must be
completed, and crowning a piece ends the turn. A player with no legal move loses.

### Draws

By default a game is drawn once each player has made 40 moves without a capture or an uncrowned
piece moving, or once a position occurs three times. Both limits can be changed, or disabled with
`None`. The rules are set when a board is created and cannot be changed afterwards.

```rust
use checke_rs::board::{Board, DrawRules};

fn main() {
    let custom = Board::with_draw_rules(DrawRules {
        move_limit: Some(25),
        repetition_limit: None,
    });

    let no_draws = Board::with_draw_rules(DrawRules::none());
}
```

## Warning

This library is still under heavy development and breaking changes to the API are almost a certainty!

## License

This project is licensed under the [MIT license].

[mit license]: https://github.com/jusexton/checke-rs/blob/master/LICENSE
