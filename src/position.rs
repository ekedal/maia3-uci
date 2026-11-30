// SPDX-License-Identifier: AGPL-3.0-only
use anyhow::{bail, Result};
use shakmaty::{fen::Fen, uci::UciMove, CastlingMode, Chess, Color, Position, Role, Square};
use std::collections::VecDeque;

#[derive(Clone)]
pub struct Game { pub board: Chess, history: VecDeque<Vec<f32>> }
fn encode(board: &Chess) -> Vec<f32> {
    let mut v = vec![0.; 64*12];
    for sq in Square::ALL {
        if let Some(p) = board.board().piece_at(sq) {
            let s = sq.to_u32() as usize ^ if board.turn() == Color::Black {56} else {0};
            let role = match p.role {Role::Pawn=>0, Role::Knight=>1, Role::Bishop=>2, Role::Rook=>3, Role::Queen=>4, Role::King=>5};
            v[s*12 + role + if p.color == board.turn() {0} else {6}] = 1.;
        }
    }
    v
}
impl Game {
    pub fn new(fen: Option<&str>, moves: &[&str]) -> Result<Self> {
        let mut board: Chess = match fen {Some(f)=> f.parse::<Fen>()?.into_position(CastlingMode::Standard)?, None=>Chess::default()};
        let mut history = VecDeque::from([encode(&board)]);
        for text in moves {
            let m = text.parse::<UciMove>()?.to_move(&board)?;
            board = board.play(m)?;
            if history.len()==8 {history.pop_front();}
            history.push_back(encode(&board));
        }
        Ok(Self {board, history})
    }
    pub fn from_command(line: &str) -> Result<Self> {
        let v: Vec<_> = line.split_whitespace().collect();
        let (fen, next) = match v.get(1).copied() {
            Some("startpos")=>(None,2), Some("fen") if v.len()>=8 => (Some(v[2..8].join(" ")),8), _=>bail!("invalid position")};
        let moves = if v.len()==next { &[][..] } else if v.get(next)==Some(&"moves") {&v[next+1..]} else {bail!("expected moves")};
        Self::new(fen.as_deref(), moves)
    }
    pub fn tokens(&self) -> Vec<f32> {
        let mut result=vec![0.;64*97];
        let pad=8-self.history.len();
        for s in 0..64 {for h in 0usize..8 {
            let row=&self.history[h.saturating_sub(pad)][s*12..s*12+12];
            result[s*97+h*12..s*97+h*12+12].copy_from_slice(row);
        }}
        result
    }
    pub fn legal(&self) -> Result<Vec<(usize,String)>> {
        let mut out=Vec::new();
        for m in self.board.legal_moves() {
            let text=UciMove::from_move(m,CastlingMode::Standard).to_string();
            out.push((move_id(&text,self.board.turn())?,text));
        }
        out.sort_by_key(|x|x.0);
        if out.windows(2).any(|w|w[0].0==w[1].0) {bail!("duplicate legal policy index");}
        Ok(out)
    }
}
fn move_id(text:&str, turn:Color)->Result<usize>{
    let b=text.as_bytes();
    if b.len()!=4 && b.len()!=5 {bail!("invalid move {text}");}
    let square=|f:u8,r:u8|->Result<usize>{
        if !(b'a'..=b'h').contains(&f)||!(b'1'..=b'8').contains(&r){bail!("invalid square");}
        Ok(((r-b'1') as usize*8+(f-b'a') as usize)^if turn==Color::Black{56}else{0})};
    let a=square(b[0],b[1])?; let z=square(b[2],b[3])?;
    if b.len()==4{return Ok(a*64+z);}
    if a/8!=6 || z/8!=7 {bail!("bad promotion ranks");}
    let p=match b[4]{b'q'=>0,b'r'=>1,b'b'=>2,b'n'=>3,_=>bail!("bad promotion")};
    Ok(4096+4*(8*(a%8)+z%8)+p)
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn start_and_history(){let g=Game::new(None,&[]).unwrap();assert_eq!(g.legal().unwrap().len(),20);let t=g.tokens();assert_eq!(t.len(),6208);for h in 0..8{assert_eq!(t[12*97+h*12],1.);assert_eq!(t[52*97+h*12+6],1.);}let g=Game::new(None,&["e2e4"]).unwrap();let t=g.tokens();assert_eq!(t[12*97+84],1.);assert_eq!(t[36*97+84+6],1.);assert!(Game::new(None,&["e2e5"]).is_err());}
    #[test] fn special_moves(){assert_eq!(move_id("a2a1n",Color::Black).unwrap(),4099);assert_eq!(move_id("e7e5",Color::Black).unwrap(),12*64+28);let g=Game::new(Some("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"),&[]).unwrap();assert!(g.legal().unwrap().iter().any(|m|m.1=="e1g1"));let g=Game::new(None,&["e2e4","a7a6","e4e5","d7d5"]).unwrap();assert!(g.legal().unwrap().iter().any(|m|m.1=="e5d6"));}
}
