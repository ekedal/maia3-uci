# Maia 3 UCI 0.1.0 validation

User-run results on macOS ARM64, 2026-11-30. Not independently rerun in CI.

Selected model: CSSLab Maia3-23M, FP32 ONNX, opset 18. Model revision `51a0145a8178046f7de23119160b136672deeb2b`. Checkpoint SHA-256 `bce6cd1af5f0399ac7eed33fabb7a6a2ef6193662c2740f262bf93af7bfb3569`. ONNX SHA-256 `b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725`. Engine SHA-256 `2075cdf9348c222a16666fb5a420c0c0fcababeb09441f511ccebd5e2e4e509f` (local tested binary only). Upstream code revision `1e13597c42d4858b7cfd7cfdae01e297263364b2` expected by export script.

| Test | Result |
|---|---|
| 23M ONNX reference cases | 42/42; max policy TVD 3.56546e-6 |
| 5M ONNX reference cases | 42/42; max policy TVD 3.11971e-6 (comparison only) |
| Rust release build | Pass, ort 2.0.0-rc.10 |
| Rust reference cases | 42/42; max policy TVD 0.000003565 |
| UCI script | 36 legal move cases; terminal, infinite/stop, timing stop, low clock, quit: pass |
| 23M ONNX size | 92,044,736 bytes |
| 23M median inference | 5.307646 ms; P95 5.354338 ms; 2 threads |
| 23M load | 56.5095 ms |

Export versions: PyTorch 2.15.0, ONNX 1.23.2, ONNX Runtime 1.32.0. Python chess 1.11.2 for match tests.

## Rating ladder

120 games, 10 games per color per match, seed 20261130, 400 ply cap, temperature 1.0, instant UCI, separate self/opponent conditioning. All completed in 58.8527 seconds.

| Lower vs higher | Lower wins | Higher wins | Draws | Higher score |
|---|---:|---:|---:|---:|
| 600 vs 700 | 6 | 10 | 4 | 60% |
| 700 vs 800 | 6 | 9 | 5 | 57.5% |
| 600 vs 800 | 0 | 16 | 4 | 90% |
| 600 vs 1000 | 0 | 18 | 2 | 95% |
| 1000 vs 1800 | 4 | 15 | 1 | 77.5% |
| 1800 vs 2600 | 5 | 14 | 1 | 72.5% |

Median UCI latency across matches 6.045–6.515 ms; worst response 17.404 ms. Self-play indicates relative differentiation at the sampled levels, not calibration against human ratings or proof of human-like play. Twenty games per pairing is a small sample.

## Remaining release gates

- Native Windows x64 and Linux x64 build, then full runtime/reference/UCI tests with the exact validated model and pinned CPU libraries. CI build workflow alone does not run model inference.
- Human play at low ratings; clock/timing and full integration regression tests.
- Confirm model/source licenses, complete corresponding source and dependency notices, packaging, signing, store compatibility. No binary or weight distribution yet.
- DeepVariations: default personal rating 1000, opponent levels 600–2600 step 100, Adaptive and Human-like defaults. Preserve Stockfish behavior and existing data; remove old engine-specific code only upon replacement.
