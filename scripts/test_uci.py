#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Exercise the actual UCI process with the validated model."""
import argparse
import queue
import subprocess
import threading
import time

import chess


class Engine:
    def __init__(self, executable, model):
        self.process = subprocess.Popen(
            [executable, "--model", model],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.process.stdout:
            self.lines.put(line.strip())
        self.lines.put(None)

    def send(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def wait(self, prefix, timeout=10):
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(f"Timed out waiting for {prefix!r}")
            try:
                line = self.lines.get(timeout=remaining)
            except queue.Empty as error:
                raise TimeoutError(f"Timed out waiting for {prefix!r}") from error
            if line is None:
                raise RuntimeError("Engine exited unexpectedly")
            if line.startswith(prefix):
                return line

    def bestmove(self, board):
        move = self.wait("bestmove ").split()[1]
        assert chess.Move.from_uci(move) in board.legal_moves, move
        return move

    def position(self, fen=chess.STARTING_FEN, moves=()):
        board = chess.Board(fen)
        for move in moves:
            board.push_uci(move)
        suffix = " moves " + " ".join(moves) if moves else ""
        self.send("position fen " + fen + suffix)
        return board

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait()
        self.process.stdin.close()
        self.process.stdout.close()


def exercise(engine):
    engine.send("uci")
    assert engine.wait("id author ") == "id author Jan Roger Ekedal (Maia 3 model by CSSLab)"
    engine.wait("uciok")
    engine.send("isready")
    engine.wait("readyok")
    engine.send("setoption name HumanTiming value false")

    positions = [
        (chess.STARTING_FEN, []),
        (chess.STARTING_FEN, ["e2e4"]),
        (chess.STARTING_FEN, "e2e4 a7a6 e4e5 d7d5".split()),
        ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", []),
        ("7k/P7/8/8/8/8/8/7K w - - 0 1", []),
        ("7k/8/8/8/8/8/p7/7K b - - 0 1", []),
    ]
    for elo in (600, 700, 800, 1000, 1500, 2600):
        engine.send(f"setoption name SelfElo value {elo}")
        for fen, moves in positions:
            board = engine.position(fen, moves)
            engine.send("go")
            engine.bestmove(board)

    # Terminal and malformed positions must not return a stale legal move.
    engine.send("position fen 7k/6Q1/6K1/8/8/8/8/8 b - - 0 1")
    engine.send("go")
    assert engine.wait("bestmove ") == "bestmove 0000"
    engine.send("position startpos moves e2e5")
    engine.send("go")
    assert engine.wait("bestmove ") == "bestmove 0000"
    board = engine.position()
    engine.send("go")
    engine.bestmove(board)

    engine.send("ucinewgame")
    board = engine.position()
    engine.send("go infinite")
    engine.send("isready")
    engine.wait("readyok")
    engine.send("stop")
    engine.bestmove(board)

    engine.send("setoption name HumanTiming value true")
    board = engine.position(moves="e2e4 e7e5 g1f3 b8c6".split())
    engine.send("go wtime 60000 btime 60000")
    engine.send("stop")
    engine.bestmove(board)

    board = engine.position()
    start = time.monotonic()
    engine.send("go movetime 2000")
    engine.bestmove(board)
    elapsed = time.monotonic() - start
    assert 0.15 <= elapsed < 4.0, elapsed

    board = engine.position()
    start = time.monotonic()
    engine.send("go movetime 80")
    engine.bestmove(board)
    assert time.monotonic() - start < 1.5

    board = engine.position()
    engine.send("go wtime 1000 btime 1000")
    engine.bestmove(board)
    engine.send("quit")
    assert engine.process.wait(timeout=3) == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine")
    parser.add_argument("model")
    args = parser.parse_args()
    engine = Engine(args.engine, args.model)
    try:
        exercise(engine)
        print("PASS: 36 legal-move cases; terminal, malformed position, "
              "infinite/stop, timing stop, human delay, movetime cap, low clock, quit")
    finally:
        engine.close()


if __name__ == "__main__":
    main()
