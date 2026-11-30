# Validation

## Cross-platform results

| Test | macOS ARM64 | Windows x64 | Linux x64 |
|---|---|---|---|
| Rust unit tests and release build, pacing revision | Pass | Pass | Pass |
| ONNX inference and 42 reference cases, baseline revision | Pass | Pass | Pass |
| UCI smoke tests, baseline revision | Pass | Pass | Pass |

[Build and unit tests, pacing revision ff01688](https://github.com/ekedal/maia3-uci/actions/runs/46425849655) · [Model validation, baseline revision 8b2b2c3](https://github.com/ekedal/maia3-uci/actions/runs/46418010865)

The baseline inference workflow used the exact model exported on macOS, Python 3.12, CPU ONNX Runtime 1.32.0, and 36 legal-move cases plus terminal, infinite/stop, timing stop, low-clock and quit tests. The pacing changes do not modify the model or encoder, but a new full inference run is needed to validate the current source including timing changes.

## Original local evaluation (2026-11-30)

Maia3-23M FP32, 2 CPU threads on macOS ARM64. See [model setup](model-setup.md) for revisions and hashes.

| Test | Result |
|---|---|
| PyTorch / ONNX parity | 42/42; max legal policy TVD 3.56546e-6 |
| Rust / reference parity | 42/42; max TVD 0.000003565 |
| Median inference latency | 5.308 ms |
| P95 inference latency | 5.354 ms |
| Model load | 56.51 ms |
| UCI harness | 36 legal cases and protocol smoke tests passed |

These timings describe one machine and original build, not guaranteed performance on other systems.

### Rating ladder

120 games, 10 games per color per pairing, seed 20261130, maximum 400 plies, temperature 1.0, instant UCI. All completed.

| Lower vs higher | Lower wins | Higher wins | Draws | Higher score |
|---|---:|---:|---:|---:|
| 600 vs 700 | 6 | 10 | 4 | 60% |
| 700 vs 800 | 6 | 9 | 5 | 57.5% |
| 600 vs 800 | 0 | 16 | 4 | 90% |
| 600 vs 1000 | 0 | 18 | 2 | 95% |
| 1000 vs 1800 | 4 | 15 | 1 | 77.5% |
| 1800 vs 2600 | 5 | 14 | 1 | 72.5% |

Median UCI latency 6.045–6.515 ms across pairings; maximum 17.404 ms. This small self-play sample suggests relative differentiation at sampled levels, not calibration against human Elo.

## CI

The build workflow uses locked dependencies on the three native targets. The model-validation workflow runs on changes to engine/test sources on private main, or by manual dispatch on private main, with pre-staged, hash-checked model assets. The private-only job guard prevents accessing those assets after a visibility change; local verification remains available. Local full verification is documented in [model setup](model-setup.md). Signed packaging, complete distribution notices and full GUI/UCI interoperability are separate release gates.
