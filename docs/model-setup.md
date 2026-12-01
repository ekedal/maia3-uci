# Model and runtime setup

## Validated model

The supported runtime artifact is the FP32 23M export (ONNX opset 18). The project treats the weights and export as AGPL-3.0 under the pinned upstream license referenced by the model card; see [third-party notices](../THIRD_PARTY_NOTICES.md). The exact validated ONNX model is included in the [published v0.1.1 packages](https://github.com/ekedal/maia3-uci/releases/tag/v0.1.1).

| Item | Value |
|---|---|
| Upstream source revision | [1e13597c42d4858b7cfd7cfdae01e297263364b2](https://github.com/CSSLab/maia3/tree/1e13597c42d4858b7cfd7cfdae01e297263364b2) |
| Checkpoint revision | [51a0145a8178046f7de23119160b136672deeb2b](https://huggingface.co/UofTCSSLab/Maia3-23M/tree/51a0145a8178046f7de23119160b136672deeb2b) |
| Checkpoint SHA-256 | `bce6cd1af5f0399ac7eed33fabb7a6a2ef6193662c2740f262bf93af7bfb3569` |
| Validated ONNX SHA-256 | `b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725` |
| ONNX size | 92,044,736 bytes |
| Input | FP32 [1, 64, 97], two int64 rating inputs |
| Move policy | 4352 logits |

The Rust encoder retains eight positions, each oriented to its own side to move. It mirrors ranks for Black, pads short histories with the earliest position, and reserves the final unused time-label channel. Promotions occupy a separate 256-index policy region.

## Export and reference fixtures

Python is needed only for export and validation. Use Python 3.12 and a clean checkout of the exact upstream revision. The versions of PyTorch, ONNX, ONNX Runtime and chess below match the original evaluation; the complete original Python environment lock is not yet included.

```sh
git clone https://github.com/CSSLab/maia3.git upstream-maia3
git -C upstream-maia3 checkout --detach 1e13597c42d4858b7cfd7cfdae01e297263364b2
python3.12 -m venv .venv
source .venv/bin/activate
python -m pip install torch==2.15.0 onnx==1.23.2 onnxruntime==1.32.0 chess==1.11.2 numpy huggingface-hub
python -m pip install --no-deps -e ./upstream-maia3
python scripts/export_and_verify.py --model 23m --out artifacts
```

On Windows use `.venv\Scripts\Activate.ps1` instead of the activation command above. The exporter verifies the upstream revision and checkpoint hash, loads the tensor-only checkpoint strictly, decomposes RMSNorm for the legacy ONNX exporter, and compares all model outputs and legal move probabilities against PyTorch across 42 cases. The optional 5M export is for comparison only; the runtime accepts the validated 23M artifact.

A successful parity check does not guarantee byte-identical output across PyTorch versions or platforms. Compare the generated ONNX SHA-256 to the validated hash above. The engine intentionally rejects a different artifact; a new export requires its own validation and an explicit update of the expected hash. Do not bypass this check.

## Runtime library

Supply a trusted CPU ONNX Runtime shared library via the absolute path in `ORT_DYLIB_PATH`. The original full validation and standalone packaging used version 1.32.0 from the Python wheel, with the library in its `capi` directory. The public smoke-test workflow uses the exact model and runtime from the published packages. Typical filenames:

- macOS: `libonnxruntime.1.32.0.dylib`
- Linux: `libonnxruntime.so.1.32.0`
- Windows: `onnxruntime.dll`

The Python wheel is a convenient way to provision a library for development and tests; a packaged engine does not require Python. Standalone redistribution, platform dependencies and signing require separate validation.

## Verification

With `ORT_DYLIB_PATH` set:

```sh
cargo test --locked
cargo build --release --locked
./target/release/maia3-uci --model artifacts/maia3-23m.onnx --verify artifacts/maia3-23m.json
python scripts/test_uci.py ./target/release/maia3-uci artifacts/maia3-23m.onnx
python scripts/test_maia3_matches.py ./target/release/maia3-uci artifacts/maia3-23m.onnx --out matches-23m
```

On Windows, substitute the executable path with its `.exe` suffix.
