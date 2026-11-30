// SPDX-License-Identifier: AGPL-3.0-only
use anyhow::{bail, Context, Result};
use ort::{session::Session, value::Tensor};
use sha2::{Digest,Sha256};
use serde::Deserialize;
use std::{path::Path,fs::File,io::Read};
use crate::position::Game;
pub const MODEL_HASH:&str="b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725";
pub fn hash(path:&Path)->Result<String>{let mut f=File::open(path)?;let mut h=Sha256::new();let mut b=[0u8;65536];loop{let n=f.read(&mut b)?;if n==0{break;}h.update(&b[..n]);}Ok(format!("{:x}",h.finalize()))}
pub struct Model{session:Session}
impl Model{
    pub fn new(path:&Path)->Result<Self>{
        if hash(path)?!=MODEL_HASH{bail!("model SHA-256 differs from validated 23M export");}
        let session=Session::builder()?.with_intra_threads(2)?.with_inter_threads(1)?.commit_from_file(path)?;
        Ok(Self{session})
    }
    pub fn policy(&mut self,g:&Game,elo:i64,oppo:i64,temp:f64)->Result<Vec<(usize,String,f64)>>{
        let legal=g.legal()?;
        if legal.is_empty(){return Ok(vec![]);}
        let outputs=self.session.run(ort::inputs![
            "tokens"=>Tensor::from_array(([1usize,64,97],g.tokens()))?,
            "self_elo"=>Tensor::from_array(([1usize],vec![elo]))?,
            "oppo_elo"=>Tensor::from_array(([1usize],vec![oppo]))?
        ])?;
        let (_,logits)=outputs["move_logits"].try_extract_tensor::<f32>()?;
        if logits.len()!=4352||logits.iter().any(|x|!x.is_finite()){bail!("invalid policy tensor");}
        let max=legal.iter().map(|(i,_)|logits[*i] as f64).fold(f64::NEG_INFINITY,f64::max);
        let mut p:Vec<_>=legal.into_iter().map(|(i,m)| (i,m,if temp==0. {if logits[i] as f64==max{1.}else{0.}}else{((logits[i] as f64-max)/temp).exp()})).collect();
        let sum:f64=p.iter().map(|v|v.2).sum(); if !sum.is_finite()||sum<=0.{bail!("invalid probability mass");}
        for x in &mut p{x.2/=sum;}Ok(p)
    }
}
#[derive(Deserialize)] struct Manifest{onnx_sha256:String,fixtures:Vec<Fixture>}
#[derive(Deserialize)] struct Fixture{case:String,fen:String,moves:Vec<String>,self_elo:i64,oppo_elo:i64,legal_indices:Vec<usize>,legal_probabilities:Vec<f64>}
pub fn verify(model:&mut Model,path:&Path)->Result<()> {
    let m:Manifest=serde_json::from_reader(File::open(path)?)?;
    if m.onnx_sha256!=MODEL_HASH || m.fixtures.len()!=42{bail!("unexpected reference manifest");}
    let mut max:f64=0.;
    for f in m.fixtures{let moves:Vec<_>=f.moves.iter().map(String::as_str).collect();let g=Game::new(Some(&f.fen),&moves).context(f.case.clone())?;
        let p=model.policy(&g,f.self_elo,f.oppo_elo,1.)?;
        if p.iter().map(|x|x.0).collect::<Vec<_>>()!=f.legal_indices||p.len()!=f.legal_probabilities.len(){bail!("legal indices mismatch: {}",f.case);}
        if f.legal_probabilities.iter().any(|x|!x.is_finite()||*x<0.){bail!("invalid fixture");}
        let tvd=p.iter().zip(f.legal_probabilities).map(|(x,y)|(x.2-y).abs()).sum::<f64>()/2.;
        if tvd>1e-4{bail!("policy mismatch {} {}: {tvd}",f.case,f.self_elo);}max=max.max(tvd);
    }
    println!("PASS: 42 Rust encoding / legal move / policy fixtures; maximum TVD={max:.9}");Ok(())
}
