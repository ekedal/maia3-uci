// Copyright (C) 2026 Jan Roger Ekedal
// SPDX-License-Identifier: AGPL-3.0-only
mod model;
mod position;
mod timing;

use anyhow::{bail, Context, Result};
use model::Model;
use position::Game;
use rand::{rngs::StdRng, Rng, SeedableRng};
use shakmaty::{Color, Position};
use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use timing::Clock;

#[derive(Clone)]
struct Config {
    elo: i64,
    oppo: i64,
    temp: f64,
    human: bool,
    seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            elo: 1000,
            oppo: 1000,
            temp: 1.0,
            human: true,
            seed: 0,
        }
    }
}

struct Job {
    id: u64,
    game: Game,
    cfg: Config,
    clock: Clock,
}

enum Event {
    Input(String),
    Done(u64, Result<(String, Duration)>),
    Eof,
}

struct Active {
    id: u64,
    start: Instant,
    infinite: bool,
    stopped: bool,
    result: Option<String>,
    due: Option<Instant>,
}

fn emit(message: &str) {
    println!("{message}");
    let _ = io::stdout().flush();
}

fn seeded_rng(seed: u64) -> StdRng {
    if seed == 0 {
        StdRng::from_entropy()
    } else {
        StdRng::seed_from_u64(seed)
    }
}

// Inference runs separately from protocol handling so that isready, stop
// and quit remain responsive during a computation or an artificial pause.
fn worker(mut model: Model, rx: mpsc::Receiver<Job>, tx: Sender<Event>) {
    let mut rng = StdRng::from_entropy();
    let mut timing_rng = StdRng::from_entropy();
    let mut seed = 0;

    for job in rx {
        if job.cfg.seed != seed {
            seed = job.cfg.seed;
            rng = seeded_rng(seed);
            timing_rng = if seed == 0 {
                StdRng::from_entropy()
            } else {
                StdRng::seed_from_u64(seed ^ 0x9e3779b97f4a7c15)
            };
        }

        let result = (|| -> Result<_> {
            if job.game.board.is_game_over() {
                return Ok(("0000".to_owned(), Duration::ZERO));
            }
            let policy = model.policy(&job.game, job.cfg.elo, job.cfg.oppo, job.cfg.temp)?;
            let Some(last) = policy.last() else {
                return Ok(("0000".to_owned(), Duration::ZERO));
            };
            let choice = if job.cfg.temp == 0.0 {
                policy.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap_or(last)
            } else {
                let mut draw = rng.gen::<f64>();
                let mut selected = last;
                for item in &policy {
                    draw -= item.2;
                    if draw < 0.0 {
                        selected = item;
                        break;
                    }
                }
                selected
            };
            let delay = job.clock.delay(
                job.cfg.human,
                &policy,
                job.game.board.fullmoves().get(),
                &mut timing_rng,
            );
            Ok((choice.1.clone(), delay))
        })();

        if tx.send(Event::Done(job.id, result)).is_err() {
            break;
        }
    }
}

fn setoption(line: &str, cfg: &mut Config) -> Result<()> {
    let option = line.strip_prefix("setoption name ").context("invalid option")?;
    let (name, value) = option.split_once(" value ").context("missing option value")?;
    match name.to_ascii_lowercase().as_str() {
        "elo" => {
            let elo = value.parse::<i64>()?.clamp(600, 2600);
            cfg.elo = elo;
            cfg.oppo = elo;
        }
        "selfelo" => cfg.elo = value.parse::<i64>()?.clamp(600, 2600),
        "oppoelo" => cfg.oppo = value.parse::<i64>()?.clamp(600, 2600),
        "temperature" => {
            let temperature = value.parse::<f64>()?;
            if !temperature.is_finite() || !(0.0..=5.0).contains(&temperature) {
                bail!("invalid temperature");
            }
            cfg.temp = temperature;
        }
        "humantiming" => cfg.human = value.parse::<bool>()?,
        "seed" => {
            let seed = value.parse::<u64>()?;
            if seed > i32::MAX as u64 {
                bail!("seed must be between 0 and 2147483647");
            }
            cfg.seed = seed;
        }
        _ => bail!("unsupported option {name}"),
    }
    Ok(())
}

fn identify() {
    emit(concat!("id name Maia 3 23M UCI ", env!("CARGO_PKG_VERSION")));
    emit("id author Jan Roger Ekedal (Maia 3 model by CSSLab)");
    emit("option name Elo type spin default 1000 min 600 max 2600");
    emit("option name SelfElo type spin default 1000 min 600 max 2600");
    emit("option name OppoElo type spin default 1000 min 600 max 2600");
    emit("option name Temperature type string default 1.0");
    emit("option name HumanTiming type check default true");
    emit("option name Seed type spin default 0 min 0 max 2147483647");
    emit("uciok");
}

fn finish(active: &mut Option<Active>) {
    if let Some(search) = active.take() {
        if let Some(bestmove) = search.result {
            emit(&format!("bestmove {bestmove}"));
        }
    }
}

fn run_uci(model: Model) -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let (jobs, job_rx) = mpsc::channel();
    let worker_tx = tx.clone();
    thread::spawn(move || worker(model, job_rx, worker_tx));
    thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            match line {
                Ok(line) => {
                    if tx.send(Event::Input(line)).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(Event::Eof);
    });

    let mut game = Some(Game::new(None, &[])?);
    let mut cfg = Config::default();
    let mut active: Option<Active> = None;
    let mut id = 0;

    loop {
        if active.as_ref().is_some_and(|search| {
            search.result.is_some()
                && (search.stopped
                    || (!search.infinite && search.due.is_some_and(|due| Instant::now() >= due)))
        }) {
            finish(&mut active);
        }

        let event = if let Some(due) = active
            .as_ref()
            .filter(|search| !search.infinite)
            .and_then(|search| search.due)
        {
            match rx.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(event) => event,
                Err(_) => break,
            }
        };

        match event {
            Event::Eof => break,
            Event::Done(id, result) => {
                // Ignore a result belonging to an obsolete position.
                if let Some(search) = active.as_mut().filter(|search| search.id == id) {
                    let (bestmove, delay) = result.context("inference failed")?;
                    search.result = Some(bestmove);
                    search.due = Some(search.start + delay);
                }
            }
            Event::Input(input) => {
                let line = input.trim();
                let command = line.split_whitespace().next().unwrap_or("");
                match command {
                    "uci" => identify(),
                    "isready" => emit("readyok"),
                    "setoption" => {
                        if let Err(error) = setoption(line, &mut cfg) {
                            eprintln!("{error:#}");
                        }
                    }
                    "ucinewgame" => {
                        active = None;
                        game = Some(Game::new(None, &[])?);
                    }
                    "position" => {
                        active = None;
                        game = match Game::from_command(line) {
                            Ok(position) => Some(position),
                            Err(error) => {
                                // Never return a move for a stale board after
                                // a malformed position command.
                                eprintln!("position rejected: {error:#}");
                                None
                            }
                        };
                    }
                    "go" => {
                        if active.is_some() {
                            eprintln!("go ignored: search active; stop first");
                            continue;
                        }
                        let Some(position) = game.as_ref() else {
                            eprintln!("go rejected: supply a valid position first");
                            emit("bestmove 0000");
                            continue;
                        };
                        if line.split_whitespace().any(|word| word == "searchmoves" || word == "ponder") {
                            eprintln!("unsupported go mode");
                            emit("bestmove 0000");
                            continue;
                        }

                        id += 1;
                        let clock = Clock::parse(line, position.board.turn() == Color::White);
                        active = Some(Active {
                            id,
                            start: Instant::now(),
                            infinite: clock.infinite,
                            stopped: false,
                            result: None,
                            due: None,
                        });
                        jobs.send(Job {
                            id,
                            game: position.clone(),
                            cfg: cfg.clone(),
                            clock,
                        })?;
                    }
                    "stop" => {
                        if let Some(search) = active.as_mut() {
                            search.stopped = true;
                        }
                    }
                    "quit" => break,
                    _ => {}
                }
            }
        }
    }

    // Do not join the inference worker on quit: the process must exit promptly.
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut model_path = None;
    let mut manifest = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--model") => {
                model_path = Some(PathBuf::from(args.next().context("missing model path")?));
            }
            Some("--verify") => {
                manifest = Some(PathBuf::from(args.next().context("missing manifest path")?));
            }
            Some("--help" | "-h") => {
                println!("maia3-uci --model PATH [--verify MANIFEST]");
                println!("Set ORT_DYLIB_PATH to a compatible CPU ONNX Runtime library.");
                return Ok(());
            }
            Some("--version" | "-V") => {
                println!("maia3-uci {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ => bail!("unknown argument {}", arg.to_string_lossy()),
        }
    }

    let path = model_path.context("--model PATH required")?;
    if std::env::var_os("ORT_DYLIB_PATH").is_none() {
        bail!("set ORT_DYLIB_PATH to the CPU runtime shared library");
    }

    let mut model = Model::new(&path)?;
    if let Some(path) = manifest {
        model::verify(&mut model, &path)
    } else {
        run_uci(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options() {
        let mut cfg = Config::default();
        setoption("setoption name SelfElo value 600", &mut cfg).unwrap();
        assert_eq!(cfg.elo, 600);
        assert_eq!(cfg.oppo, 1000);
        assert!(setoption("setoption name Temperature value NaN", &mut cfg).is_err());
        assert!(setoption("setoption name Seed value 2147483648", &mut cfg).is_err());
        assert_eq!(cfg.seed, 0);
        setoption("setoption name Seed value 2147483647", &mut cfg).unwrap();
        assert_eq!(cfg.seed, 2147483647);
    }
}
