// Copyright (C) 2026 Jan Roger Ekedal
// SPDX-License-Identifier: AGPL-3.0-only
//! Model loading, legal policy normalization and reference verification.

use crate::position::Game;
use anyhow::{bail, Context, Result};
use ort::{session::Session, value::Tensor};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

pub const MODEL_HASH: &str = "b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725";

fn hash(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("open model {}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

pub struct Model {
    session: Session,
}

impl Model {
    pub fn new(path: &Path) -> Result<Self> {
        if hash(path)? != MODEL_HASH {
            bail!("model SHA-256 differs from validated 23M export");
        }
        let session = Session::builder()?
            .with_intra_threads(2)?
            .with_inter_threads(1)?
            .commit_from_file(path)?;
        Ok(Self { session })
    }

    pub fn policy(&mut self, game: &Game, elo: i64, oppo: i64, temp: f64) -> Result<Vec<(usize, String, f64)>> {
        let legal = game.legal()?;
        if legal.is_empty() {
            return Ok(vec![]);
        }

        let outputs = self.session.run(ort::inputs![
            "tokens" => Tensor::from_array(([1usize, 64, 97], game.tokens()))?,
            "self_elo" => Tensor::from_array(([1usize], vec![elo]))?,
            "oppo_elo" => Tensor::from_array(([1usize], vec![oppo]))?
        ])?;
        let (_, logits) = outputs
            .get("move_logits")
            .context("missing move_logits output")?
            .try_extract_tensor::<f32>()?;
        if logits.len() != 4352 || logits.iter().any(|value| !value.is_finite()) {
            bail!("invalid policy tensor");
        }

        // Legal-only softmax in f64, subtracting the maximum for stability.
        let max = legal.iter().map(|(index, _)| logits[*index] as f64)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut policy: Vec<_> = legal.into_iter().map(|(index, mv)| {
            let probability = if temp == 0.0 {
                if logits[index] as f64 == max { 1.0 } else { 0.0 }
            } else {
                ((logits[index] as f64 - max) / temp).exp()
            };
            (index, mv, probability)
        }).collect();
        let sum: f64 = policy.iter().map(|entry| entry.2).sum();
        if !sum.is_finite() || sum <= 0.0 {
            bail!("invalid probability mass");
        }
        for entry in &mut policy {
            entry.2 /= sum;
        }
        Ok(policy)
    }
}

#[derive(Deserialize)]
struct Manifest {
    onnx_sha256: String,
    fixtures: Vec<Fixture>,
}

#[derive(Deserialize)]
struct Fixture {
    case: String,
    fen: String,
    moves: Vec<String>,
    self_elo: i64,
    oppo_elo: i64,
    legal_indices: Vec<usize>,
    legal_probabilities: Vec<f64>,
}

pub fn verify(model: &mut Model, path: &Path) -> Result<()> {
    let manifest: Manifest = serde_json::from_reader(File::open(path)?)?;
    if manifest.onnx_sha256 != MODEL_HASH || manifest.fixtures.len() != 42 {
        bail!("unexpected reference manifest");
    }

    let mut max: f64 = 0.0;
    for fixture in manifest.fixtures {
        let moves: Vec<_> = fixture.moves.iter().map(String::as_str).collect();
        let game = Game::new(Some(&fixture.fen), &moves).context(fixture.case.clone())?;
        let policy = model.policy(&game, fixture.self_elo, fixture.oppo_elo, 1.0)?;

        if policy.iter().map(|entry| entry.0).collect::<Vec<_>>() != fixture.legal_indices
            || policy.len() != fixture.legal_probabilities.len()
        {
            bail!("legal indices mismatch: {}", fixture.case);
        }
        if fixture.legal_probabilities.iter().any(|value| !value.is_finite() || *value < 0.0) {
            bail!("invalid fixture");
        }
        let expected_sum: f64 = fixture.legal_probabilities.iter().sum();
        if (expected_sum - 1.0).abs() > 1e-6 {
            bail!("invalid fixture probability mass: {}", fixture.case);
        }
        let tvd = policy.iter().zip(fixture.legal_probabilities)
            .map(|(entry, expected)| (entry.2 - expected).abs())
            .sum::<f64>() / 2.0;
        if tvd > 1e-4 {
            bail!("policy mismatch {} {}: {tvd}", fixture.case, fixture.self_elo);
        }
        max = max.max(tvd);
    }

    println!("PASS: 42 Rust encoding / legal move / policy fixtures; maximum TVD={max:.9}");
    Ok(())
}
