// Move generation by shifting whole sets of pieces at once.
//
// A diagonal neighbour is 7 or 9 bits away (see the layout in the bitboard module). A shift that
// would wrap around the edge of the board always lands on a light square or falls off the end,
// so masking with the dark squares is the only bounds check needed.

use crate::bitboard::{BitBoard, CellIter, DARK_SQUARES, MonoBitBoard};
use crate::board::{Board, BoardState, Player};
use crate::position::{Move, Square};

// Ordered by the bit a move lands on, lowest first.
const ALL_DIRECTIONS: [i32; 4] = [-9, -7, 7, 9];
const DOWN: [i32; 2] = [-9, -7];
const UP: [i32; 2] = [7, 9];

fn shift(cells: u64, direction: i32) -> u64 {
    let shifted = if direction < 0 {
        cells >> -direction
    } else {
        cells << direction
    };
    shifted & DARK_SQUARES.bits()
}

fn directions(player: Player, is_king: bool) -> &'static [i32] {
    match (is_king, player) {
        (true, _) => &ALL_DIRECTIONS,
        (false, Player::Black) => &DOWN,
        (false, Player::Red) => &UP,
    }
}

// The bitboards of a position from the point of view of the player to move.
#[derive(Copy, Clone)]
struct Sides {
    player: Player,
    own: u64,
    enemy: u64,
    kings: u64,
    empty: u64,
}

impl Sides {
    fn new(state: &BoardState) -> Self {
        let player = state.current_player();
        Sides {
            player,
            // The fields of a state are public, so a piece could have been put on a light square.
            own: state.pieces_by_player(player).bits() & DARK_SQUARES.bits(),
            enemy: state.pieces_by_player(player.opponent()).bits(),
            kings: state.all_kings().bits(),
            empty: DARK_SQUARES.bits() & !state.all_pieces().bits(),
        }
    }

    // Those of `pieces` that are allowed to travel in the given direction.
    fn movers(&self, pieces: u64, direction: i32) -> u64 {
        if directions(self.player, false).contains(&direction) {
            pieces
        } else {
            pieces & self.kings
        }
    }

    // Where the given pieces can get to with one step.
    fn steps(&self, pieces: u64) -> u64 {
        ALL_DIRECTIONS.iter().fold(0, |found, &d| {
            found | (shift(self.movers(pieces, d), d) & self.empty)
        })
    }

    // Where the given pieces can get to with one jump.
    fn jumps(&self, pieces: u64) -> u64 {
        ALL_DIRECTIONS.iter().fold(0, |found, &d| {
            let jumped = shift(self.movers(pieces, d), d) & self.enemy;
            found | (shift(jumped, d) & self.empty)
        })
    }
}

// Every cell the piece on `cell` could step or jump to on an otherwise suitable board.
pub(crate) fn reach(cell: MonoBitBoard, player: Player, is_king: bool) -> BitBoard {
    let reach = directions(player, is_king).iter().fold(0, |found, &d| {
        let step = shift(cell.bits(), d);
        found | step | shift(step, d)
    });
    BitBoard::new(reach)
}

pub(crate) fn has_capture(state: &BoardState) -> bool {
    let sides = Sides::new(state);
    sides.jumps(sides.own) != 0
}

// True if the current player's piece on `cell` is able to capture.
pub(crate) fn can_capture(state: &BoardState, cell: MonoBitBoard) -> bool {
    let sides = Sides::new(state);
    sides.jumps(sides.own & cell.bits()) != 0
}

pub(crate) fn has_legal_move(state: &BoardState) -> bool {
    let sides = Sides::new(state);
    sides.jumps(sides.own) != 0 || sides.steps(sides.own) != 0
}

fn moves_to(source: MonoBitBoard, destinations: u64) -> impl Iterator<Item = Move> {
    let square = |cell| Square::try_from(cell).expect("moves only visit dark squares");
    let source = square(source);
    CellIter::new(BitBoard::new(destinations)).map(move |to| Move::from_squares(source, square(to)))
}

// The legal first moves of a turn. If any capture is possible these are all captures.
pub(crate) fn moves(state: &BoardState) -> Vec<Move> {
    let sides = Sides::new(state);
    let must_capture = sides.jumps(sides.own) != 0;

    CellIter::new(BitBoard::new(sides.own))
        .flat_map(|piece| {
            let destinations = if must_capture {
                sides.jumps(piece.bits())
            } else {
                sides.steps(piece.bits())
            };
            moves_to(piece, destinations)
        })
        .collect()
}

// A complete turn and the position it leads to.
pub(crate) struct Successor {
    pub(crate) moves: Vec<Move>,
    pub(crate) state: BoardState,
}

// Every complete turn the current player may make.
pub(crate) fn successors(state: &BoardState) -> Vec<Successor> {
    let mut successors = Vec::new();
    for first in moves(state) {
        complete_turn(state.clone(), vec![first], &mut successors);
    }
    successors
}

// Applies the last of `moves` to `state`, then follows every way of finishing the turn.
fn complete_turn(mut state: BoardState, moves: Vec<Move>, successors: &mut Vec<Successor>) {
    let last = &moves[moves.len() - 1];
    let crowned = Board::apply_move(&mut state, last);

    if last.capture().is_some() && !crowned {
        let landed = MonoBitBoard::from(last.destination());
        let sides = Sides::new(&state);
        let jumps = sides.jumps(sides.own & landed.bits());

        if jumps != 0 {
            for jump in moves_to(landed, jumps) {
                let mut longer = moves.clone();
                longer.push(jump);
                complete_turn(state.clone(), longer, successors);
            }
            return;
        }
    }

    state.current_player = state.next_player();
    successors.push(Successor { moves, state });
}
