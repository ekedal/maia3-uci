# Maia 3 UCI

An independent, lightweight Rust UCI chess engine using the [Maia 3](https://github.com/CSSLab/maia3) 23M model developed by the University of Toronto CSSLab. It is intended for playing against a human-like opponent in existing chess GUIs, rather than calculating the strongest possible move.

This is an independent implementation, not an official CSSLab release. The original model and research belong to their respective authors. No affiliation with or endorsement by CSSLab is implied.

Copyright (C) 2026 Jan Roger Ekedal — independent UCI implementation and project-owned code.

## Features

- Rating-conditioned move selection from nominal levels 600–2600, with separate player and opponent ratings.
- CPU inference through ONNX Runtime; no GPU, Python interpreter, network service or account required at runtime.
- Legal move sampling, including castling, en passant and underpromotion.
- Optional human-like move pacing based on policy uncertainty and remaining clock time.
- Standard UCI process interface and deterministic move sampling when a nonzero seed is supplied.

Human-like timing is a local heuristic, not Maia's learned ponder-time model. Nominal levels are not guarantees of competitive or FIDE Elo.

## Supported targets

Source builds, unit tests, actual model inference and UCI smoke tests have been validated on macOS ARM64, Windows x64 and Linux x64 (Ubuntu 22.04). See [validation](docs/validation.md) for exact tested revisions and limitations.

## Downloads

The latest published release is [v0.1.0](https://github.com/ekedal/maia3-uci/releases/tag/v0.1.0). It provides standalone Windows x64, Linux x64 and macOS ARM64 (macOS 14+) packages, including the model, ONNX Runtime and applicable notices. The [matching source archive](https://github.com/ekedal/maia3-uci/releases/download/v0.1.0/maia3-uci-0.1.0-source.tar.gz) and [SHA-256 checksums](https://github.com/ekedal/maia3-uci/releases/download/v0.1.0/SHA256SUMS.txt) are available alongside the binaries. Verify downloads before use. The development branch may contain changes not yet included in a published release.

## Build from source

Install a current stable Rust toolchain, then run:

```sh
git clone https://github.com/ekedal/maia3-uci.git
cd maia3-uci
cargo test --locked
cargo build --release --locked
```

The executable is `target/release/maia3-uci` (or `maia3-uci.exe` on Windows). Cargo builds do not download the model or an ONNX Runtime binary.

To run the engine, supply the validated FP32 ONNX model and a compatible CPU ONNX Runtime shared library. The engine verifies the model's SHA-256 before loading it. The tested runtime version is 1.32.0; see [model and runtime setup](docs/model-setup.md).

Example on Linux/macOS:

```sh
export ORT_DYLIB_PATH="/absolute/path/to/runtime-library"
./target/release/maia3-uci --model /absolute/path/to/maia3-23m.onnx
```

Windows PowerShell:

```powershell
$env:ORT_DYLIB_PATH = "C:\path\to\onnxruntime.dll"
.\target\release\maia3-uci.exe --model "C:\path\to\maia3-23m.onnx"
```

Configure a chess GUI to launch the executable with the same `--model` argument and runtime environment variable. GUIs that do not support arguments may use a local launcher script.

## UCI options

| Option | Default | Description |
|---|---:|---|
| Elo | 1000 | Convenience setting for both ratings (600–2600). |
| SelfElo | 1000 | Model's playing level (600–2600). |
| OppoElo | 1000 | Opponent's nominal rating (600–2600). |
| Temperature | 1.0 | Legal-move sampling temperature (0–5); 0 selects a highest-probability move. |
| HumanTiming | true | Enable human-like pacing. False returns the chosen move immediately after inference. |
| Seed | 0 | 0 uses system randomness; a nonzero seed (up to 2147483647) initializes reproducible sampling. |

Example UCI session:

```text
uci
setoption name SelfElo value 1000
setoption name OppoElo value 1000
setoption name HumanTiming value false
isready
ucinewgame
position startpos moves e2e4
go wtime 600000 btime 600000 winc 5000 binc 5000
```

Send `quit` to exit. Wait for `uciok`, `readyok` and `bestmove` at the corresponding protocol stages.

## Scope and limitations

This engine performs a single model inference per move, not a conventional tree search. UCI depth/nodes are not search-strength controls. It supports clock parameters, movetime, infinite/stop and isready; searchmoves and ponder are not supported. A stop during inference waits for the current inference to finish. The GUI must adjudicate history-dependent draws, time forfeits and game results. The engine is for standard chess, not Chess960.

The engine does not report centipawn evaluations, provide opening books or use endgame tablebases.

## Model, research and license

- [Maia 3 source and research](https://github.com/CSSLab/maia3)
- [Maia3-23M checkpoint](https://huggingface.co/UofTCSSLab/Maia3-23M)
- [Maia 3 paper](https://arxiv.org/abs/2605.19091)
- [Model provenance, export and verification](docs/model-setup.md)

Engine source: [AGPL-3.0-only](LICENSE). The Maia3-23M weights are treated as AGPL-3.0 under the [pinned upstream LICENSE](https://github.com/CSSLab/maia3/blob/1e13597c42d4858b7cfd7cfdae01e297263364b2/LICENSE), as referenced by the [upstream model card](https://huggingface.co/UofTCSSLab/Maia3-23M/tree/51a0145a8178046f7de23119160b136672deeb2b) for code and weights. The paper's separate CC BY 4.0 notice is not used as the weights license. See [third-party information](THIRD_PARTY_NOTICES.md). Building from source requires the separately prepared model and CPU runtime described above.

Contributions are welcome via issues and pull requests. See [contributing](CONTRIBUTING.md) for development and reporting guidelines.
