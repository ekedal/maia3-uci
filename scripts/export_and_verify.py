#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Development-only exporter and reference parity gate for CSSLab Maia3."""
import argparse
import hashlib
import json
import shutil
import subprocess
import time
from collections import deque
from pathlib import Path

UPSTREAM = '1e13597c42d4858b7cfd7cfdae01e297263364b2'
REVISIONS = {
    '5m': 'b6559de2398d7140b985f28fd2c19fb5e47ddabe',
    '23m': '51a0145a8178046f7de23119160b136672deeb2b',
}
CHECKPOINT_HASHES = {
    '5m': 'ba14208b2992d85502f5fb501934abf6aaaeb355e9f3fdf90e326911f562524f',
    '23m': 'bce6cd1af5f0399ac7eed33fabb7a6a2ef6193662c2740f262bf93af7bfb3569',
}


def sha256(path):
    with open(path, 'rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--model', choices=REVISIONS, default='23m')
    p.add_argument('--out', type=Path, default=Path('artifacts'))
    p.add_argument('--threads', type=int, default=2)
    p.add_argument('--verify-existing', type=Path, help='Validate the exact published 23M ONNX instead of exporting again')
    args = p.parse_args()
    if args.verify_existing and args.model != '23m':
        p.error('--verify-existing supports only the pinned 23M artifact')
    if args.threads < 1:
        p.error('--threads must be positive')
    import chess
    import numpy as np
    import onnx
    import onnxruntime as ort
    import torch
    from huggingface_hub import hf_hub_download
    import maia3
    from maia3.uci import parse_args
    from maia3.models import MAIA3Model
    from maia3.dataset import tokenize_board, get_historical_tokens, get_legal_moves_mask
    from maia3.utils import get_all_possible_moves

    # Import from the pinned, clean upstream checkout (see README).
    upstream = Path(maia3.__file__).resolve().parent.parent
    commit = subprocess.check_output(
        ['git', '-C', str(upstream), 'rev-parse', 'HEAD'], text=True
    ).strip()
    if commit != UPSTREAM:
        raise RuntimeError(f'Expected upstream {UPSTREAM}, got {commit}')
    dirty = subprocess.check_output(
        ['git', '-C', str(upstream), 'status', '--porcelain', '--untracked-files=no'],
        text=True,
    ).strip()
    if dirty:
        raise RuntimeError('Upstream checkout contains tracked changes')

    torch.set_num_threads(args.threads)
    torch.backends.mha.set_fastpath_enabled(False)
    repo = f'UofTCSSLab/Maia3-{args.model.upper()}'
    revision = REVISIONS[args.model]
    checkpoint = Path(hf_hub_download(repo_id=repo, filename=f'maia3-{args.model}.pt', revision=revision))
    if sha256(checkpoint) != CHECKPOINT_HASHES[args.model]:
        raise RuntimeError('Checkpoint SHA-256 mismatch')
    cfg = parse_args(['--model', args.model, '--checkpoint-path', str(checkpoint), '--device', 'cpu', '--no-use-amp', '--use-uci-history'])
    model = MAIA3Model(cfg)
    raw = torch.load(checkpoint, map_location='cpu', weights_only=True)
    state = raw.get('model_state_dict', raw)
    # Match upstream's legacy naming migration, but reject missing/unexpected keys.
    model.load_state_dict({k.replace('smolgen', 'gab'): v for k, v in state.items()}, strict=True)
    model.eval()
    args.out.mkdir(parents=True, exist_ok=True)
    path = args.out / f'maia3-{args.model}.onnx'
    manifest = args.out / f'maia3-{args.model}.json'
    # Do not leave a stale pass manifest after a failed export.
    manifest.unlink(missing_ok=True)
    temp_path = args.out / f'maia3-{args.model}.pending.onnx'
    vocab = get_all_possible_moves()
    assert len(vocab) == len(set(vocab)) == 4352
    move_ids = {m: i for i, m in enumerate(vocab)}

    def inputs(fen, moves, self_elo, oppo_elo):
        board = chess.Board(fen)
        history = deque([tokenize_board(board)], maxlen=cfg.history)
        for move in moves:
            board.push_uci(move)
            history.append(tokenize_board(board))
        tok = get_historical_tokens(history, cfg, base=0., inc=0., clk_left_before=0., clk_ponder=0.)
        mask = get_legal_moves_mask(board, move_ids).numpy()
        assert mask.sum() == board.legal_moves.count()
        return (tok.unsqueeze(0), torch.tensor([self_elo], dtype=torch.long), torch.tensor([oppo_elo], dtype=torch.long)), mask

    cases = [
        ('start', chess.STARTING_FEN, []),
        ('black', chess.STARTING_FEN, ['e2e4']),
        ('history', chess.STARTING_FEN, 'e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1'.split()),
        ('castling', 'r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1', []),
        ('en-passant', chess.STARTING_FEN, 'e2e4 a7a6 e4e5 d7d5'.split()),
        ('promotion-white', '7k/P7/8/8/8/8/8/7K w - - 0 1', []),
        ('promotion-black', '7k/8/8/8/8/8/p7/7K b - - 0 1', []),
    ]
    example, _ = inputs(chess.STARTING_FEN, [], 1000, 1000)
    if tuple(example[0].shape) != (1, 64, 97):
        raise RuntimeError(f'Unexpected model input shape: {example[0].shape}')
    names = ['tokens', 'self_elo', 'oppo_elo']
    outputs = ['move_logits', 'value_logits', 'ponder']
    # ONNX opset 18 has no native RMSNorm operator in the legacy exporter.
    # Decompose only while exporting; parity checks use the original PyTorch model.
    original_rms_forward = torch.nn.RMSNorm.forward

    def exportable_rms_forward(self, x):
        dims = tuple(range(-len(self.normalized_shape), 0))
        eps = self.eps if self.eps is not None else torch.finfo(x.dtype).eps
        y = x * torch.rsqrt(x.square().mean(dim=dims, keepdim=True) + eps)
        return y if self.weight is None else y * self.weight

    if args.verify_existing:
        original = args.verify_existing.resolve(strict=True)
        if sha256(original) != 'b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725' or original.stat().st_size != 92044736:
            raise RuntimeError('Published model SHA-256 or size mismatch')
        if original == path.resolve() or original == temp_path.resolve():
            raise RuntimeError('Use a separate output directory for verification')
        shutil.copyfile(original, temp_path)
    else:
        torch.nn.RMSNorm.forward = exportable_rms_forward
        try:
            with torch.no_grad():
                torch.onnx.export(model, example, str(temp_path), input_names=names, output_names=outputs,
                                  opset_version=18, dynamo=False, do_constant_folding=True)
        finally:
            torch.nn.RMSNorm.forward = original_rms_forward
    onnx.checker.check_model(str(temp_path))
    opts = ort.SessionOptions()
    opts.intra_op_num_threads = args.threads
    opts.inter_op_num_threads = 1
    t = time.perf_counter()
    session = ort.InferenceSession(str(temp_path), sess_options=opts, providers=['CPUExecutionProvider'])
    load_ms = (time.perf_counter() - t) * 1000
    errors, timings, records = [], [], []
    for name, fen, moves in cases:
        for elo, oppo in [(600,600),(700,1000),(800,800),(1000,1000),(1500,2200),(2600,2600)]:
            x, mask = inputs(fen, moves, elo, oppo)
            with torch.no_grad():
                ref = [y.numpy() for y in model(*x)]
            feed = dict(zip(names, [t.numpy() for t in x]))
            start = time.perf_counter()
            actual = session.run(outputs, feed)
            timings.append((time.perf_counter()-start)*1000)
            for a, b in zip(actual, ref):
                if not np.isfinite(a).all() or not np.isfinite(b).all():
                    raise ValueError(f'Non-finite model output: {name}, {elo}')
                np.testing.assert_allclose(a, b, atol=2e-4, rtol=2e-4)
            def prob(logits):
                z = logits[0, mask].astype(np.float64)
                e = np.exp(z-z.max())
                return e/e.sum()
            pr, pa = prob(ref[0]), prob(actual[0])
            tvd = float(np.abs(pr-pa).sum()/2)
            if tvd > 1e-4:
                raise ValueError(f'Policy TVD exceeds tolerance: {name}, {elo}: {tvd}')
            errors.append(tvd)
            records.append({'case':name,'fen':fen,'moves':moves,'self_elo':elo,'oppo_elo':oppo,
                            'legal_indices':np.flatnonzero(mask).tolist(),'legal_probabilities':pr.tolist()})
    # One warm pass then a latency-only benchmark on identical fixed inputs.
    feed = dict(zip(names, [t.numpy() for t in example]))
    for _ in range(5): session.run(outputs, feed)
    latency = []
    for _ in range(100):
        start = time.perf_counter(); session.run(outputs, feed)
        latency.append((time.perf_counter()-start)*1000)
    temp_path.replace(path)
    result = {'upstream_commit_expected':UPSTREAM,'model_repo':repo,'model_revision':revision,
              'checkpoint_sha256':sha256(checkpoint),'onnx_sha256':sha256(path),'onnx_bytes':path.stat().st_size,
              'input_shape':list(example[0].shape),'policy_size':4352,'threads':args.threads,
              'versions':{'torch':torch.__version__,'onnx':onnx.__version__,'onnxruntime':ort.__version__},
              'parity_cases':len(records),'max_policy_tvd':max(errors),'load_ms':load_ms,
              'median_inference_ms':float(np.median(latency)),'p95_inference_ms':float(np.percentile(latency,95)),
              'max_inference_ms':max(latency),'fixtures':records}
    manifest.write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps({k:v for k,v in result.items() if k!='fixtures'},indent=2))

if __name__ == '__main__':
    main()
