// SPDX-License-Identifier: AGPL-3.0-only
mod position;
mod model;
use anyhow::{bail, Result};
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::{io::{self,BufRead,Write},path::PathBuf,sync::mpsc::{self,Sender,RecvTimeoutError},thread,time::{Duration,Instant}};
use position::Game;
use model::Model;
use shakmaty::{Color, Position};

#[derive(Clone)] struct Config{elo:i64,oppo:i64,temp:f64,human:bool,seed:u64}
impl Default for Config{fn default()->Self{Self{elo:1000,oppo:1000,temp:1.,human:true,seed:0}}}
#[derive(Clone)] struct Job{id:u64,game:Game,cfg:Config,clock:Clock}
#[derive(Clone,Default)] struct Clock{remaining:Option<u64>,inc:u64,movetime:Option<u64>,infinite:bool}
impl Clock{
    fn parse(line:&str,white:bool)->Self{
        let v:Vec<_>=line.split_whitespace().collect();
        let get=|k:&str|v.iter().position(|x|*x==k).and_then(|i|v.get(i+1)).and_then(|x|x.parse::<u64>().ok());
        Self{remaining:get(if white{"wtime"}else{"btime"}),inc:get(if white{"winc"}else{"binc"}).unwrap_or(0),movetime:get("movetime"),infinite:v.contains(&"infinite")}
    }
    fn delay(&self,human:bool,p:&[(usize,String,f64)],ply:u32,rng:&mut StdRng)->Duration{
        if !human||p.len()<=1||self.remaining.is_some_and(|r|r<=1500)||self.movetime.is_some_and(|r|r<=100){return Duration::ZERO;}
        let maxp=p.iter().map(|x|x.2).fold(0.,f64::max);
        let base=if ply<=5 {180.} else {350.+(1.-maxp)*1200.};
        let mut ms=(base*rng.gen_range(0.65..1.5)) as u64;
        if let Some(r)=self.remaining{ms=ms.min((r/35+self.inc/2).min(r.saturating_sub(500)));}
        if let Some(m)=self.movetime{ms=ms.min(m.saturating_sub(100));}
        Duration::from_millis(ms)
    }
}
enum Event{Input(String),Done(u64,Result<(String,Duration)>),Eof}
struct Active{id:u64,start:Instant,infinite:bool,stopped:bool,result:Option<String>,due:Option<Instant>}
fn emit(s:&str){println!("{s}");let _=io::stdout().flush();}
fn worker(mut model:Model,rx:mpsc::Receiver<Job>,tx:Sender<Event>){
    let mut rng=StdRng::from_entropy();let mut seed=0;
    for j in rx{
        if j.cfg.seed!=seed{seed=j.cfg.seed;rng=if seed==0{StdRng::from_entropy()}else{StdRng::seed_from_u64(seed)};}
        let result=(||->Result<_>{
            if j.game.board.is_game_over(){return Ok(("0000".to_owned(),Duration::ZERO));}
            let p=model.policy(&j.game,j.cfg.elo,j.cfg.oppo,j.cfg.temp)?;
            if p.is_empty(){return Ok(("0000".to_owned(),Duration::ZERO));}
            let choice=if j.cfg.temp==0.{p.iter().max_by(|a,b|a.2.total_cmp(&b.2)).unwrap()}else{
                let mut draw=rng.gen::<f64>();let mut selected=p.last().unwrap();for item in &p{draw-=item.2;if draw<0.{selected=item;break;}}selected};
            let delay=j.clock.delay(j.cfg.human,&p,j.game.board.fullmoves().get(),&mut rng);
            Ok((choice.1.clone(),delay))})();
        if tx.send(Event::Done(j.id,result)).is_err(){break;}
    }
}
fn setoption(line:&str,cfg:&mut Config)->Result<()> {
    let s=line.strip_prefix("setoption name ").ok_or_else(||anyhow::anyhow!("invalid option"))?;
    let (name,val)=s.split_once(" value ").ok_or_else(||anyhow::anyhow!("missing option value"))?;
    match name.to_ascii_lowercase().as_str(){
        "elo"=>{let e=val.parse::<i64>()?.clamp(600,2600);cfg.elo=e;cfg.oppo=e;},
        "selfelo"=>cfg.elo=val.parse::<i64>()?.clamp(600,2600),
        "oppoelo"=>cfg.oppo=val.parse::<i64>()?.clamp(600,2600),
        "temperature"=>{let t=val.parse::<f64>()?;if !t.is_finite()||!(0.0..=5.0).contains(&t){bail!("invalid temperature");}cfg.temp=t;},
        "humantiming"=>cfg.human=val.parse::<bool>()?,
        "seed"=>cfg.seed=val.parse::<u64>()?,
        _=>bail!("unsupported option {name}")
    }Ok(())
}
fn finish(active:&mut Option<Active>){if let Some(a)=active.take(){if let Some(m)=a.result{emit(&format!("bestmove {m}"));}}}
fn run_uci(model:Model)->Result<()> {
    let (tx,rx)=mpsc::channel();let (jobs,job_rx)=mpsc::channel();
    let t=tx.clone();thread::spawn(move||worker(model,job_rx,t));
    thread::spawn(move||{for l in io::stdin().lock().lines(){match l{Ok(s)=>if tx.send(Event::Input(s)).is_err(){return;},Err(_)=>break}}let _=tx.send(Event::Eof);});
    let mut game=Game::new(None,&[])?;let mut cfg=Config::default();let mut active:Option<Active>=None;let mut id=0u64;
    loop{
        if active.as_ref().is_some_and(|a|a.result.is_some()&&(a.stopped||(!a.infinite&&a.due.is_some_and(|d|Instant::now()>=d)))){finish(&mut active);}
        let event=if let Some(due)=active.as_ref().filter(|a|!a.infinite).and_then(|a|a.due){match rx.recv_timeout(due.saturating_duration_since(Instant::now())){Ok(e)=>e,Err(RecvTimeoutError::Timeout)=>continue,Err(_)=>break}}else{match rx.recv(){Ok(e)=>e,Err(_)=>break}};
        match event{
            Event::Eof=>break,
            Event::Done(n,result)=>{if let Some(a)=active.as_mut().filter(|a|a.id==n){match result{Ok((m,d))=>{a.result=Some(m);a.due=Some(a.start+d);},Err(e)=>{eprintln!("inference failed: {e:#}");return Err(e);}}}},
            Event::Input(s)=>{let line=s.trim();let cmd=line.split_whitespace().next().unwrap_or("");match cmd{
                "uci"=>{emit("id name Maia 3 23M UCI 0.1.0");emit("id author CSSLab / Maia 3 UCI contributors");emit("option name Elo type spin default 1000 min 600 max 2600");emit("option name SelfElo type spin default 1000 min 600 max 2600");emit("option name OppoElo type spin default 1000 min 600 max 2600");emit("option name Temperature type string default 1.0");emit("option name HumanTiming type check default true");emit("option name Seed type spin default 0 min 0 max 2147483647");emit("uciok");},
                "isready"=>emit("readyok"),
                "setoption"=>if let Err(e)=setoption(line,&mut cfg){eprintln!("{e:#}");},
                "ucinewgame"=>{active=None;game=Game::new(None,&[])?;},
                "position"=>match Game::from_command(line){Ok(g)=>{active=None;game=g;},Err(e)=>eprintln!("position rejected: {e:#}")},
                "go"=>{if active.is_some(){eprintln!("go ignored: search active; stop first");continue;}
                    // This single-ply engine supports clock/movetime/infinite only; reject searchmoves instead of playing outside it.
                    if line.split_whitespace().any(|w|w=="searchmoves"||w=="ponder"){eprintln!("unsupported go mode");emit("bestmove 0000");continue;}
                    id+=1;let clock=Clock::parse(line,game.board.turn()==Color::White);active=Some(Active{id,start:Instant::now(),infinite:clock.infinite,stopped:false,result:None,due:None});jobs.send(Job{id,game:game.clone(),cfg:cfg.clone(),clock})?;},
                "stop"=>if let Some(a)=active.as_mut(){a.stopped=true;},
                "quit"=>break,
                _=>{}
            }}
        }
    }
    // No join on quit: terminate promptly even if inference is in progress.
    Ok(())
}
fn main()->Result<()> {
    let args:Vec<_>=std::env::args().skip(1).collect();let mut model_path=None;let mut manifest=None;let mut i=0;
    while i<args.len(){match args[i].as_str(){"--model"=>{i+=1;model_path=Some(PathBuf::from(args.get(i).ok_or_else(||anyhow::anyhow!("missing model path"))?));},"--verify"=>{i+=1;manifest=Some(PathBuf::from(args.get(i).ok_or_else(||anyhow::anyhow!("missing manifest path"))?));},"--help"=>{println!("maia3-uci --model PATH [--verify MANIFEST]\nSet ORT_DYLIB_PATH to a compatible CPU ONNX Runtime library.");return Ok(());},_=>bail!("unknown argument {}",args[i])}i+=1;}
    let path=model_path.ok_or_else(||anyhow::anyhow!("--model PATH required"))?;
    if std::env::var_os("ORT_DYLIB_PATH").is_none(){bail!("set ORT_DYLIB_PATH to the CPU runtime shared library");}
    let mut model=Model::new(&path)?;
    if let Some(p)=manifest{model::verify(&mut model,&p)}else{run_uci(model)}
}
#[cfg(test)]mod tests{use super::*;#[test]fn options(){let mut c=Config::default();setoption("setoption name SelfElo value 600",&mut c).unwrap();assert_eq!(c.elo,600);assert_eq!(c.oppo,1000);assert!(setoption("setoption name Temperature value NaN",&mut c).is_err());}#[test]fn clock_safety(){let c=Clock::parse("go wtime 1000 btime 60000 winc 2000",true);let mut r=StdRng::seed_from_u64(1);assert_eq!(c.delay(true,&[(0,"a".into(),0.5),(1,"b".into(),0.5)],10,&mut r),Duration::ZERO);}}
