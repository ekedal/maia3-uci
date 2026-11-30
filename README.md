# Maia 3 UCI 0.1.0 — evaluation prototype

Standalone AGPL-3.0-only UCI engine targeting CSSLab Maia3-23M. No connection to DeepVariations is required. Not a release build. Rust compilation, reference inference and UCI tests have passed on macOS ARM64; Windows and Linux remain unverified. See [validation results](docs/validation-0.1.0.md). The model is not included in this source archive. No network functionality in the engine.

## Provenance

- CSSLab upstream: https://github.com/CSSLab/maia3/tree/1e13597c42d4858b7cfd7cfdae01e297263364b2
- Model: https://huggingface.co/UofTCSSLab/Maia3-23M/tree/51a0145a8178046f7de23119160b136672deeb2b
- Checkpoint SHA-256: `bce6cd1af5f0399ac7eed33fabb7a6a2ef6193662c2740f262bf93af7bfb3569`
- Tested ONNX SHA-256: `b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725`
- Model card points to upstream licensing for code and weights. Verify redistribution and store terms before release.
- Engine source AGPL-3.0-only: https://www.gnu.org/licenses/agpl-3.0.html. Dependencies: shakmaty GPL-3.0-or-later, ort MIT/Apache-2.0, ONNX Runtime MIT; other dependencies and complete corresponding source/third-party notices must be reviewed before release. Do not distribute binaries yet.

## Local testing on macOS

Extract the folder as a sibling of `maia3-evaluation`. Activate the existing evaluation virtualenv. Run from `maia3-uci`:

```sh
source ../maia3-evaluation/.venv/bin/activate
export ORT_DYLIB_PATH="$(python -c 'import pathlib,onnxruntime; p=pathlib.Path(onnxruntime.__file__).parent / "capi"; print(next(p.glob("libonnxruntime.*dylib"), ""))')"
ls -l "$ORT_DYLIB_PATH"
cargo generate-lockfile
cargo test --locked
cargo build --release --locked
./target/release/maia3-uci --model ../maia3-evaluation/artifacts/maia3-23m.onnx --verify ../maia3-evaluation/artifacts/maia3-23m.json
python scripts/test_uci.py ./target/release/maia3-uci ../maia3-evaluation/artifacts/maia3-23m.onnx
```

If the Python wheel lacks a standalone dylib, use an official CPU ONNX Runtime macOS ARM64 archive instead (ort rc10 uses API 22 / ORT 1.22). The Python wheel currently used for evaluation is 1.32; API compatibility must be tested. `load-dynamic` avoids downloading/linking a prebuilt runtime during Cargo builds; it does not solve runtime glibc or signing requirements. For release use a pinned independently packaged runtime and generate complete dependency notices. The engine itself does not need Python.

## Design and scope

- 8 independently side-to-move-oriented positions, 64x97 FP32 input; separate int64 SelfElo and OppoElo; 4352 policy indices; legal-only sampling at temperature 1.0.
- Default engine settings 1000/1000, range 600–2600. No Stockfish or Syzygy. One inference per move; no artificial WDL-to-cp conversion.
- Human-like timing is a local heuristic, not a learned ponder prediction. It varies by policy uncertainty, move number, remaining clock and increment, with independent timing randomness. Forced moves, instant mode and low-clock positions skip the delay. Clock-based delay is capped at 12 seconds, no-clock delay at 5.5 seconds, with additional clock and movetime limits. Practical pacing is still being tuned. The main loop stays responsive during model inference or waiting. Stop returns the chosen move as soon as inference finishes (does not interrupt the ONNX kernel itself). Host watchdog, time controls, protocol error cases and real games need more tests. No pondering/searchmoves support yet; no repetition-history terminal detection beyond board-level game-over checks (host must adjudicate games).
- `--verify` compares Rust encoding, legal indices and probabilities with the 42 existing PyTorch fixtures. The test script covers legal moves, terminal positions, stop and quit. The automated rating ladder completed 120/120 games. Full UCI conformance and human-play validation remain pending.
