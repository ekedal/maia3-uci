# Contributing

Maia 3 UCI is an independent implementation of a human-like UCI chess opponent based on the upstream Maia 3 23M model. Keep changes focused on that purpose.

## Development

- Use stable Rust, locked dependencies and standard chess.
- Run `cargo fmt`, `cargo test --locked` and `cargo build --release --locked`.
- For changes to position encoding, inference, move selection or timing, also run the exact-model checks described in [model setup](docs/model-setup.md).
- Do not change the pinned checkpoint, policy encoding or validated model hash without new reference parity tests.
- Keep runtime dependencies local; Python is used for development and verification only.
- Preserve the separation of protocol handling, inference, position encoding and timing.

## Reporting a problem

Include the engine version, operating system and architecture, ONNX Runtime version, model SHA-256 and a minimal UCI command transcript. Avoid sharing private paths, credentials or unrelated game data.

For timing issues, include the clock parameters, whether HumanTiming was enabled and the observed behavior. For reproducible move-selection issues, include a nonzero Seed and both rating options.

## Pull requests

Explain the change and its test coverage. Avoid unrelated refactors and generated model/runtime binaries. Contributions to this repository are made under its [AGPL-3.0-only license](LICENSE). Respect the upstream model and dependency licenses.
