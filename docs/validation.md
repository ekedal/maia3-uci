# Validation

## Cross-platform results

| Test | macOS ARM64 | Windows x64 | Linux x64 |
|---|---|---|---|
| Rust unit tests and release build | Pass | Pass | Pass |
| ONNX inference and 42 reference cases | Pass | Pass | Pass |
| UCI smoke tests | Pass | Pass | Pass |

Original full-model validation revision: `d085923e21d9b7935f17815993ed63914ea4593b`.

The historical [v0.1.0 source tag](https://github.com/ekedal/maia3-uci/tree/v0.1.0) targets `e0e6ca0fb2b0242f2f82f32aaf7f0d142adda870`. Between these revisions, the model code added error handling for a missing `move_logits` output and verification of reference probability mass; the move-selection algorithm was unchanged. The final distribution build was reported to pass native Rust builds, unit tests, 42-fixture inference verification and staged UCI smoke tests on all three platforms before publication. The original CI logs are no longer available; these are historical project test records, not independently accessible public CI evidence. See the [revision comparison](https://github.com/ekedal/maia3-uci/compare/d085923e21d9b7935f17815993ed63914ea4593b...v0.1.0).

The inference workflow used the exact validated FP32 model, Python 3.12 and CPU ONNX Runtime 1.32.0. It exercised 36 legal-move cases plus terminal positions, malformed-position recovery, infinite/stop, human timing, movetime, low-clock and quit tests. These are regression and interoperability smoke tests, not exhaustive UCI conformance.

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

## v0.1.1 release validation (2026-12-01)

The [published v0.1.1 release](https://github.com/ekedal/maia3-uci/releases/tag/v0.1.1)
targets `b6d2b3599a0daa0caaedef563d5c3206de536c72`. All six jobs in
[release validation run 46625261211](https://github.com/ekedal/maia3-uci/actions/runs/46625261211)
passed. Independent PyTorch/ONNX parity covered 42 reference cases (maximum
policy TVD 3.5213e-6). Native inference and staged UCI smoke tests passed on
all three platforms (maximum native TVD 4.473e-6). The 53 locked Rust
dependencies passed license auditing, and final archive verification checked
the source revision, hashes and original shakmaty GPLv3 license in each ZIP.
The published model bytes are unchanged from v0.1.0.

## CI

The public Rust build workflow tests locked dependencies on the three native targets. The public model smoke-test workflow builds both the published v0.1.1 revision and the current development revision, verifies the platform ZIP and model hashes against the published v0.1.1 assets, and exercises legal moves and UCI timing using the bundled CPU runtime. See [Actions](https://github.com/ekedal/maia3-uci/actions) for actual results. This smoke test does not replace the 42-case independent reference verification described in [model setup](model-setup.md); reference fixtures must be regenerated and validated separately. Historical results do not automatically certify a new release. Full GUI interoperability and platform signing are separate checks.
