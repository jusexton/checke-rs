// Types whose serialized form differs from their fields. Positions and turns are written in
// their text notations, and everything is checked against the rules when read back.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::board::{Board, BoardState, DrawRules, Ending, Player};
use crate::position::{Move, Square};
use crate::turn::Turn;

impl Serialize for Square {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.to_number())
    }
}

impl<'de> Deserialize<'de> for Square {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Square::try_from(u8::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl Serialize for Move {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Move {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Move::from_notation(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl Serialize for Turn {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Turn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Turn::from_notation(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl Serialize for BoardState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_fen())
    }
}

impl<'de> Deserialize<'de> for BoardState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

#[derive(Serialize, Deserialize)]
struct SavedBoard {
    start: BoardState,
    draw_rules: DrawRules,
    turns: Vec<Turn>,
    resigned: Option<Player>,
    agreed_draw: bool,
}

impl Serialize for Board {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SavedBoard {
            start: self.state_stack()[0].clone(),
            draw_rules: self.draw_rules(),
            turns: self.turn_history().to_vec(),
            resigned: self.resigned_player(),
            agreed_draw: matches!(self.ending(), Some(Ending::Agreement)),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Board {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = SavedBoard::deserialize(deserializer)?;
        let mut board =
            Board::from_state(saved.start, saved.draw_rules).map_err(D::Error::custom)?;
        for turn in saved.turns {
            board.push_turn(turn).map_err(D::Error::custom)?;
        }
        if let Some(player) = saved.resigned {
            board.resign(player).map_err(D::Error::custom)?;
        }
        if saved.agreed_draw {
            board.agree_draw().map_err(D::Error::custom)?;
        }
        Ok(board)
    }
}
