#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
import argparse, subprocess, threading, queue, time
import chess
p=argparse.ArgumentParser();p.add_argument('engine');p.add_argument('model');a=p.parse_args()
proc=subprocess.Popen([a.engine,'--model',a.model],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
q=queue.Queue()
def reader():
    for line in proc.stdout:q.put(line.strip())
    q.put(None)
threading.Thread(target=reader,daemon=True).start()
def send(s):proc.stdin.write(s+'\n');proc.stdin.flush()
def wait(prefix,timeout=10):
    end=time.monotonic()+timeout
    while True:
        line=q.get(timeout=max(0.001,end-time.monotonic()))
        if line is None:raise RuntimeError('Engine exited')
        if line.startswith(prefix):return line

def best(board):
    move=wait('bestmove ').split()[1]
    assert chess.Move.from_uci(move) in board.legal_moves, move
    return move
try:
    send('uci');wait('uciok');send('isready');wait('readyok')
    send('setoption name HumanTiming value false')
    for elo in (600,700,800,1000,1500,2600):
        send(f'setoption name SelfElo value {elo}')
        for fen,moves in [(chess.STARTING_FEN,[]),(chess.STARTING_FEN,['e2e4']),(chess.STARTING_FEN,'e2e4 a7a6 e4e5 d7d5'.split()),('r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1',[]),('7k/P7/8/8/8/8/8/7K w - - 0 1',[]),('7k/8/8/8/8/8/p7/7K b - - 0 1',[])]:
            board=chess.Board(fen)
            for m in moves:board.push_uci(m)
            send('position fen '+fen+(' moves '+' '.join(moves) if moves else ''));send('go');best(board)
    send('position fen 7k/6Q1/6K1/8/8/8/8/8 b - - 0 1');send('go');assert wait('bestmove ')=='bestmove 0000'
    # Malformed position must not allow a move from the previous board.
    send('position startpos moves e2e5');send('go');assert wait('bestmove ')=='bestmove 0000'
    send('position startpos');send('go');best(chess.Board())
    send('ucinewgame');send('position startpos');send('go infinite');send('isready');wait('readyok');send('stop');best(chess.Board())
    send('setoption name HumanTiming value true');send('position startpos moves e2e4 e7e5 g1f3 b8c6');send('go wtime 60000 btime 60000');send('stop');board=chess.Board();[board.push_uci(m) for m in 'e2e4 e7e5 g1f3 b8c6'.split()];best(board)
    # Human timing should visibly delay a normal move, but respect movetime.
    send('position startpos');start=time.monotonic();send('go movetime 2000');best(chess.Board())
    elapsed=time.monotonic()-start
    assert 0.15 <= elapsed < 4.0, elapsed
    # A very short move budget must skip the artificial pause.
    send('position startpos');start=time.monotonic();send('go movetime 80');best(chess.Board())
    assert time.monotonic()-start < 1.5
    send('position startpos');send('go wtime 1000 btime 1000');best(chess.Board())
    send('quit');assert proc.wait(timeout=3)==0
    print('PASS: 36 legal-move cases; terminal, infinite/stop, timing stop, human delay, movetime cap, low clock, quit')
finally:
    if proc.poll() is None:proc.kill();proc.wait()
