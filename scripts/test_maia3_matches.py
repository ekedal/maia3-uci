#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Offline rating-ladder matches through the actual Maia 3 Rust UCI executable."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import time

import chess
import chess.engine
import chess.pgn

MODEL_SHA256 = 'b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725'
MATCHES = [(600, 700), (700, 800), (600, 800), (600, 1000),
           (1000, 1800), (1800, 2600)]


def sha(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def percentile(values, p):
    return sorted(values)[max(0, math.ceil(len(values) * p) - 1)] if values else None


def play(engines, levels, seeds, max_plies, label, round_no, latencies):
    board = chess.Board()
    game = chess.pgn.Game()
    game.headers.update({'Event': label, 'Round': str(round_no),
                         'White': f'Maia 3 23M ({levels[0]})',
                         'Black': f'Maia 3 23M ({levels[1]})',
                         'WhiteElo': str(levels[0]), 'BlackElo': str(levels[1]),
                         'WhiteSeed': str(seeds[0]), 'BlackSeed': str(seeds[1])})
    for i, engine in enumerate(engines):
        engine.configure({'SelfElo': levels[i], 'OppoElo': levels[1-i],
                          'Temperature': '1.0', 'HumanTiming': False, 'Seed': seeds[i]})
        engine.ping()
    game_id = object()
    node = game
    for _ in range(max_plies):
        if board.is_game_over(claim_draw=True):
            break
        i = 0 if board.turn == chess.WHITE else 1
        t = time.perf_counter()
        result = engines[i].play(board, chess.engine.Limit(depth=1), game=game_id)
        elapsed = (time.perf_counter() - t) * 1000
        if result.move is None or result.move not in board.legal_moves:
            raise RuntimeError(f'Illegal or absent move: {result.move} in {board.fen()}')
        latencies.append(elapsed)
        node = node.add_variation(result.move)
        board.push(result.move)
    outcome = board.outcome(claim_draw=True)
    result = outcome.result() if outcome else '*'
    game.headers['Result'] = result
    game.headers['Termination'] = outcome.termination.name if outcome else 'ply cap; unfinished'
    return game, result, board.ply()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('engine', type=Path)
    p.add_argument('model', type=Path)
    p.add_argument('--pairs', type=int, default=10, help='games per color per rating pair')
    p.add_argument('--max-plies', type=int, default=400)
    p.add_argument('--seed', type=int, default=20261130)
    p.add_argument('--out', type=Path, default=Path('matches-23m'))
    a = p.parse_args()
    if a.pairs < 1 or a.max_plies < 1 or a.seed < 1 or a.seed + 4 * a.pairs * len(MATCHES) >= 2**31:
        p.error('Invalid pairs, max-plies, or seed')
    if not os.environ.get('ORT_DYLIB_PATH'):
        p.error('Set ORT_DYLIB_PATH before running')
    model, engine = a.model.resolve(strict=True), a.engine.resolve(strict=True)
    if sha(model) != MODEL_SHA256:
        p.error('Unexpected model SHA-256')
    a.out.mkdir(parents=True, exist_ok=True)
    report, pgn = a.out / 'summary.json', a.out / 'games.pgn'
    if report.exists() or pgn.exists():
        p.error('Output exists; choose a new --out directory')
    summary = {'model_sha256': MODEL_SHA256, 'engine_sha256': sha(engine),
               'seed': a.seed, 'pairs_per_match': a.pairs, 'max_plies': a.max_plies,
               'mode': 'UCI instant, temperature 1.0, separate self/opponent rating',
               'python_chess': chess.__version__, 'matches': []}
    engines = []
    t = time.perf_counter()
    try:
        for _ in range(2):
            engines.append(chess.engine.SimpleEngine.popen_uci([str(engine), '--model', str(model)], timeout=15))
        summary['engine_id'] = engines[0].id
        with pgn.open('x', encoding='utf-8') as f:
            for mi, (low, high) in enumerate(MATCHES):
                label = f'{low} vs {high}'
                row = {'match': label, 'lower_wins': 0, 'higher_wins': 0,
                       'draws': 0, 'unfinished': 0, 'plies': 0}
                latencies = []
                for pair in range(a.pairs):
                    for swap in (False, True):
                        n = 2 * pair + int(swap)
                        # Unique seeds for each engine per game; fixed and reproducible.
                        seed = a.seed + 2 * (mi * 2 * a.pairs + n)
                        levels = (high, low) if swap else (low, high)
                        g, r, plies = play(engines, levels, (seed, seed+1), a.max_plies, label, n+1, latencies)
                        print(g, file=f, end='\n\n'); f.flush()
                        row['plies'] += plies
                        if r == '*': row['unfinished'] += 1
                        elif r == '1/2-1/2': row['draws'] += 1
                        elif (r == '1-0') != swap: row['lower_wins'] += 1
                        else: row['higher_wins'] += 1
                        print(f'{label} game {n+1}/{a.pairs*2}: {r} ({plies} plies)', flush=True)
                completed = row['lower_wins'] + row['higher_wins'] + row['draws']
                row['completed'] = completed
                row['higher_score_pct_completed'] = 100*(row['higher_wins']+.5*row['draws'])/completed if completed else None
                row['mean_plies'] = row.pop('plies')/(2*a.pairs)
                row['median_uci_ms'] = statistics.median(latencies) if latencies else None
                row['p95_uci_ms'] = percentile(latencies, .95)
                row['max_uci_ms'] = max(latencies) if latencies else None
                summary['matches'].append(row)
                summary['elapsed_seconds'] = time.perf_counter() - t
                report.write_text(json.dumps(summary, indent=2)+'\n', encoding='utf-8')
                print(json.dumps(row), flush=True)
    finally:
        for e in engines:
            try: e.quit()
            except Exception: e.close()
    print(f'Wrote {pgn} and {report}', flush=True)


if __name__ == '__main__':
    main()
