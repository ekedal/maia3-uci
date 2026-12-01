// Copyright (C) 2026 Jan Roger Ekedal
// SPDX-License-Identifier: AGPL-3.0-only
//! Standard chess move validation and Maia 3 history/policy encoding.

use anyhow::{bail, Result};
use shakmaty::{fen::Fen, uci::UciMove, CastlingMode, Chess, Color, Position, Role, Square};
use std::collections::VecDeque;

const HISTORY_LENGTH: usize = 8;
const PIECE_CHANNELS: usize = 12;
const TOKEN_CHANNELS: usize = HISTORY_LENGTH * PIECE_CHANNELS + 1;

#[derive(Clone)]
pub struct Game {
    pub board: Chess,
    history: VecDeque<Vec<f32>>,
}

fn encode(board: &Chess) -> Vec<f32> {
    let mut tokens = vec![0.0; 64 * PIECE_CHANNELS];
    for square in Square::ALL {
        if let Some(piece) = board.board().piece_at(square) {
            // Mirror ranks for Black, preserving file order.
            let index = square.to_u32() as usize ^ if board.turn() == Color::Black { 56 } else { 0 };
            let role = match piece.role {
                Role::Pawn => 0,
                Role::Knight => 1,
                Role::Bishop => 2,
                Role::Rook => 3,
                Role::Queen => 4,
                Role::King => 5,
            };
            let offset = if piece.color == board.turn() { 0 } else { 6 };
            tokens[index * PIECE_CHANNELS + role + offset] = 1.0;
        }
    }
    tokens
}

impl Game {
    pub fn new(fen: Option<&str>, moves: &[&str]) -> Result<Self> {
        let mut board: Chess = match fen {
            Some(fen) => fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?,
            None => Chess::default(),
        };
        let mut history = VecDeque::from([encode(&board)]);
        for text in moves {
            let mv = text.parse::<UciMove>()?.to_move(&board)?;
            board = board.play(mv)?;
            if history.len() == HISTORY_LENGTH {
                history.pop_front();
            }
            history.push_back(encode(&board));
        }
        Ok(Self { board, history })
    }

    pub fn from_command(line: &str) -> Result<Self> {
        let words: Vec<_> = line.split_whitespace().collect();
        let (fen, next) = match words.get(1).copied() {
            Some("startpos") => (None, 2),
            Some("fen") if words.len() >= 8 => (Some(words[2..8].join(" ")), 8),
            _ => bail!("invalid position"),
        };
        let moves = if words.len() == next {
            &[][..]
        } else if words.get(next) == Some(&"moves") {
            &words[next + 1..]
        } else {
            bail!("expected moves");
        };
        Self::new(fen.as_deref(), moves)
    }

    pub fn tokens(&self) -> Vec<f32> {
        let mut result = vec![0.0; 64 * TOKEN_CHANNELS];
        let pad = HISTORY_LENGTH - self.history.len();
        // Each historical position retains its own side-to-move orientation.
        // Pad with the earliest position; the final time-label channel is zero.
        for square in 0..64 {
            for h in 0usize..HISTORY_LENGTH {
                let source = square * PIECE_CHANNELS;
                let dest = square * TOKEN_CHANNELS + h * PIECE_CHANNELS;
                let row = &self.history[h.saturating_sub(pad)][source..source + PIECE_CHANNELS];
                result[dest..dest + PIECE_CHANNELS].copy_from_slice(row);
            }
        }
        result
    }

    pub fn legal(&self) -> Result<Vec<(usize, String)>> {
        let mut moves = Vec::new();
        for mv in self.board.legal_moves() {
            let text = UciMove::from_move(mv, CastlingMode::Standard).to_string();
            moves.push((move_id(&text, self.board.turn())?, text));
        }
        moves.sort_by_key(|entry| entry.0);
        if moves.windows(2).any(|window| window[0].0 == window[1].0) {
            bail!("duplicate legal policy index");
        }
        Ok(moves)
    }
}

fn move_id(text: &str, turn: Color) -> Result<usize> {
    let bytes = text.as_bytes();
    if bytes.len() != 4 && bytes.len() != 5 {
        bail!("invalid move {text}");
    }
    let square = |file: u8, rank: u8| -> Result<usize> {
        if !(b'a'..=b'h').contains(&file) || !(b'1'..=b'8').contains(&rank) {
            bail!("invalid square");
        }
        Ok(((rank - b'1') as usize * 8 + (file - b'a') as usize)
            ^ if turn == Color::Black { 56 } else { 0 })
    };
    let from = square(bytes[0], bytes[1])?;
    let to = square(bytes[2], bytes[3])?;
    if bytes.len() == 4 {
        return Ok(from * 64 + to);
    }
    // Promotions use a separate 8 x 8 x 4 policy region.
    if from / 8 != 6 || to / 8 != 7 {
        bail!("bad promotion ranks");
    }
    let promotion = match bytes[4] {
        b'q' => 0,
        b'r' => 1,
        b'b' => 2,
        b'n' => 3,
        _ => bail!("bad promotion"),
    };
    Ok(4096 + 4 * (8 * (from % 8) + to % 8) + promotion)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_and_history() {
        let game = Game::new(None, &[]).unwrap();
        assert_eq!(game.legal().unwrap().len(), 20);
        let tokens = game.tokens();
        assert_eq!(tokens.len(), 6208);
        for h in 0..8 {
            assert_eq!(tokens[12 * 97 + h * 12], 1.0);
            assert_eq!(tokens[52 * 97 + h * 12 + 6], 1.0);
        }

        let game = Game::new(None, &["e2e4"]).unwrap();
        let tokens = game.tokens();
        assert_eq!(tokens[12 * 97 + 84], 1.0);
        assert_eq!(tokens[36 * 97 + 84 + 6], 1.0);
        assert!(Game::new(None, &["e2e5"]).is_err());
    }

    #[test]
    fn special_moves() {
        assert_eq!(move_id("a2a1n", Color::Black).unwrap(), 4099);
        assert_eq!(move_id("e7e5", Color::Black).unwrap(), 12 * 64 + 28);
        let game = Game::new(Some("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"), &[]).unwrap();
        assert!(game.legal().unwrap().iter().any(|mv| mv.1 == "e1g1"));
        let game = Game::new(None, &["e2e4", "a7a6", "e4e5", "d7d5"]).unwrap();
        assert!(game.legal().unwrap().iter().any(|mv| mv.1 == "e5d6"));
    }
}
