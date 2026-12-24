//! Saving and loading games in Portable Draughts Notation (PDN).
//!
//! ```
//! use checke_rs::board::{Board, DrawRules};
//!
//! let mut board = Board::default();
//! board.push_turn("11-15")?;
//! board.push_turn("23-19")?;
//!
//! let saved = board.to_pdn();
//! assert!(saved.ends_with("1. 11-15 23-19 *\n"));
//!
//! let loaded = Board::from_pdn(&saved, DrawRules::default())?;
//! assert_eq!(loaded.current_state(), board.current_state());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Results
//!
//! `W` and "white" in PDN are the side this library calls red. A result of `1-0` is read and
//! written as a win for white (red), and `0-1` as a win for black. Some English draughts
//! software orders results the other way round.
//!
//! # What is kept
//!
//! The starting position, the turns and the result are kept. Player names and other tags are
//! ignored when reading and written as unknown. PDN has no way to record [DrawRules], so they
//! are given when loading.

use thiserror::Error;

use crate::board::{Board, BoardState, BoardStatus, DrawRules, Ending, Player};
use crate::fen::FenError;
use crate::position::{NotationError, Square};
use crate::turn::Turn;

const LINE_WIDTH: usize = 80;

/// Why a game could not be loaded.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum PdnError {
    /// A tag, comment or variation is not closed, or a tag has no quoted value.
    #[error("The game contains a malformed tag, comment or variation.")]
    Malformed,

    /// The starting position given by the `FEN` tag could not be read.
    #[error("Invalid starting position: {0}")]
    InvalidPosition(#[from] FenError),

    /// A word in the game is not a move.
    #[error("Could not read the move \"{text}\": {error}")]
    InvalidNotation {
        /// The word as written.
        text: String,
        /// What is wrong with it.
        error: NotationError,
    },

    /// A move cannot be played at that point of the game.
    #[error("The move \"{text}\" is not legal.")]
    IllegalMove {
        /// The move as written.
        text: String,
    },

    /// A multi-jump was shortened to its first and last square, and more than one fits.
    #[error("The move \"{text}\" could mean more than one turn.")]
    AmbiguousMove {
        /// The move as written.
        text: String,
    },
}

// The squares a turn visits, in order.
fn path(turn: &Turn) -> Vec<Square> {
    let mut path: Vec<Square> = turn
        .moves()
        .first()
        .map(|m| m.source())
        .into_iter()
        .collect();
    path.extend(turn.moves().iter().map(|m| m.destination()));
    path
}

fn movetext_turn(turn: &Turn) -> String {
    let is_jump = turn.moves().iter().any(|m| m.capture().is_some());
    let squares: Vec<String> = path(turn).iter().map(Square::to_string).collect();
    squares.join(if is_jump { "x" } else { "-" })
}

// Finds the turn a move in the movetext stands for.
fn find_turn(state: &BoardState, text: &str) -> Result<Turn, PdnError> {
    let squares = text
        .split(['-', 'x', 'X'])
        .map(Square::try_from)
        .collect::<Result<Vec<Square>, NotationError>>()
        .map_err(|error| PdnError::InvalidNotation {
            text: text.to_string(),
            error,
        })?;

    let mut turns = state.legal_turns();
    if let Some(index) = turns.iter().position(|turn| path(turn) == squares) {
        return Ok(turns.swap_remove(index));
    }

    // A multi-jump may be given as just where it starts and ends.
    let ends = |squares: &[Square]| (squares.first().copied(), squares.last().copied());
    if squares.len() == 2 {
        turns.retain(|turn| ends(&path(turn)) == ends(&squares));
    } else {
        turns.clear();
    }

    let text = text.to_string();
    match turns.len() {
        0 => Err(PdnError::IllegalMove { text }),
        1 => Ok(turns.remove(0)),
        _ => Err(PdnError::AmbiguousMove { text }),
    }
}

// The parts of a game that are used when loading it.
#[derive(Default)]
struct Game<'a> {
    fen: Option<&'a str>,
    result: Option<&'a str>,
    moves: Vec<&'a str>,
}

fn is_result(word: &str) -> bool {
    matches!(word, "1-0" | "0-1" | "1/2-1/2" | "*")
}

// Reads the first game in the text, skipping comments, variations and move numbers.
fn parse(mut text: &str) -> Result<Game<'_>, PdnError> {
    text = text.trim_start_matches('\u{feff}');
    let mut game = Game::default();
    let mut variation_depth = 0usize;

    loop {
        text = text.trim_start();
        let Some(first) = text.chars().next() else {
            break;
        };

        match first {
            // A tag after the moves starts the next game.
            '[' if !game.moves.is_empty() => break,
            '[' => {
                let (name, value, rest) = parse_tag(&text[1..])?;
                match name {
                    "FEN" => game.fen = Some(value),
                    "Result" => game.result = Some(value),
                    _ => {}
                }
                text = rest;
            }
            '{' => {
                let end = text.find('}').ok_or(PdnError::Malformed)?;
                text = &text[end + 1..];
            }
            ';' => text = text.find('\n').map_or("", |end| &text[end..]),
            '(' => {
                variation_depth += 1;
                text = &text[1..];
            }
            ')' => {
                variation_depth = variation_depth.checked_sub(1).ok_or(PdnError::Malformed)?;
                text = &text[1..];
            }
            _ => {
                let end = text
                    .find(|c: char| c.is_whitespace() || "[{(;)".contains(c))
                    .unwrap_or(text.len());
                let (mut word, rest) = text.split_at(end);
                text = rest;
                if variation_depth > 0 {
                    continue;
                }
                if is_result(word) {
                    game.result = Some(word);
                    break;
                }
                // Move numbers, such as "1." or "1...", may be attached to the move.
                if let Some(dot) = word.rfind('.') {
                    word = &word[dot + 1..];
                }
                // Annotations such as "!", "??", "*" and "$3".
                word = word.trim_end_matches(['!', '?', '*']);
                if !word.is_empty() && !word.starts_with('$') {
                    game.moves.push(word);
                }
            }
        }
    }

    if variation_depth > 0 {
        return Err(PdnError::Malformed);
    }
    Ok(game)
}

// Reads `Name "value"]`, returning the name, the value and what follows.
fn parse_tag(text: &str) -> Result<(&str, &str, &str), PdnError> {
    let (name, rest) = text.split_once('"').ok_or(PdnError::Malformed)?;
    // A backslash escapes the character after it, including a quote.
    let mut escaped = false;
    let end = rest
        .find(|c| {
            let closes = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            closes
        })
        .ok_or(PdnError::Malformed)?;
    let (value, rest) = (&rest[..end], &rest[end + 1..]);
    let rest = rest
        .trim_start()
        .strip_prefix(']')
        .ok_or(PdnError::Malformed)?;
    Ok((name.trim(), value, rest))
}

impl Board {
    /// Writes the whole game as PDN. See the [pdn module](crate::pdn) for what is kept.
    pub fn to_pdn(&self) -> String {
        let result = match self.status() {
            BoardStatus::OnGoing => "*",
            BoardStatus::Complete {
                winner: Player::Red,
            } => "1-0",
            BoardStatus::Complete {
                winner: Player::Black,
            } => "0-1",
            BoardStatus::Draw { .. } => "1/2-1/2",
        };

        let mut pdn = String::new();
        for (name, value) in [
            ("Event", "?"),
            ("Site", "?"),
            ("Date", "????.??.??"),
            ("Round", "?"),
            ("Black", "?"),
            ("White", "?"),
            ("Result", result),
        ] {
            pdn.push_str(&format!("[{name} \"{value}\"]\n"));
        }

        let start = &self.state_stack()[0];
        if *start != BoardState::default() {
            pdn.push_str(&format!("[SetUp \"1\"]\n[FEN \"{}\"]\n", start.to_fen()));
        }
        pdn.push('\n');

        // Turns are numbered in pairs, starting with black's.
        let offset = usize::from(start.current_player() == Player::Red);
        let mut words = Vec::new();
        for (index, turn) in self.turn_history().iter().enumerate() {
            let ply = index + offset;
            if ply % 2 == 0 {
                words.push(format!("{}.", ply / 2 + 1));
            } else if index == 0 {
                words.push(format!("{}...", ply / 2 + 1));
            }
            words.push(movetext_turn(turn));
        }
        words.push(result.to_string());

        let mut width = 0;
        for word in words {
            if width > 0 && width + 1 + word.len() > LINE_WIDTH {
                pdn.push('\n');
                width = 0;
            } else if width > 0 {
                pdn.push(' ');
                width += 1;
            }
            width += word.len();
            pdn.push_str(&word);
        }
        pdn.push('\n');
        pdn
    }

    /// Loads the first game in the text.
    ///
    /// If the result says the game is over but the position does not, it is taken to be a
    /// resignation or an agreed draw.
    ///
    /// # Errors
    ///
    /// Returns a [PdnError] if the text cannot be read or a move is not legal. Games recorded
    /// elsewhere may continue past a point where these `draw_rules` end them, which also makes
    /// the next move illegal. Use [DrawRules::none] to load such games.
    pub fn from_pdn(text: &str, draw_rules: DrawRules) -> Result<Board, PdnError> {
        let game = parse(text)?;

        let start = match game.fen {
            Some(fen) => fen.parse()?,
            None => BoardState::default(),
        };
        let mut board = Board::from_state(start, draw_rules).map_err(FenError::from)?;

        for text in game.moves {
            let turn = find_turn(board.current_state(), text)?;
            board.push_turn(turn).map_err(|_| PdnError::IllegalMove {
                text: text.to_string(),
            })?;
        }

        let ending = match game.result {
            Some("1-0") => Some(Ending::Resignation(Player::Black)),
            Some("0-1") => Some(Ending::Resignation(Player::Red)),
            Some("1/2-1/2") => Some(Ending::Agreement),
            _ => None,
        };
        if let Some(ending) = ending {
            // Fails harmlessly if the position already decided the game.
            let _ = board.end(ending);
        }
        Ok(board)
    }
}
