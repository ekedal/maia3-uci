# Distribution

## Published packages

The [v0.1.0 release](https://github.com/ekedal/maia3-uci/releases/tag/v0.1.0)
contains standalone CPU packages for macOS ARM64 (macOS 14+), Windows x64 and
Linux x64. Each includes the 23M ONNX model, ONNX Runtime 1.32.0 and notices.
The matching source archive includes the engine revision, vendored locked Rust
dependencies, upstream reference implementation, original checkpoint and
build/export scripts. Verify the published SHA-256 checksums before use.

## Building future releases

The [release packaging workflow](https://github.com/ekedal/maia3-uci/actions/workflows/release-packages.yml) regenerates independent reference fixtures against the exact published ONNX, validates native packages on all three platforms, audits dependency licenses and stages the matching source archive. Its final artifact contains the four verified archives and SHA256SUMS.txt. Review the successful run before manually creating a new release; the workflow never publishes or modifies a release.

Follow [model setup](model-setup.md) to generate the reference fixtures and
verify the exact model hash. Copy the verified ONNX file and its reference JSON
to `ci-model/`. Use Python 3.12 on the build machine, download the matching
CPU ONNX Runtime wheel into `runtime-wheel/`, install that wheel and
`chess==1.11.2`, and run the locked Rust tests and release build.

Run `cargo vendor --locked vendor` and `python scripts/rust_notices.py` to audit
license coverage for every locked external Rust dependency. Missing texts
must be resolved using version-specific, reviewed upstream files in
`licenses-extra/`. The packaging script runs the same check automatically.
The original v0.1.0 packages omitted the separate shakmaty GPLv3 text; see
[the supplemental license](../licenses-extra/shakmaty/0.29.4/COPYING).
Then set `ENGINE` to the native release
executable and `PACKAGE_PLATFORM` to `macos-aarch64`, `windows-x86_64` or
`linux-x86_64`. Run `python scripts/ci_validate_model.py` for the full
reference and UCI checks, then `python scripts/package_release.py` to stage
and test a standalone package. On a Linux build host, run
`bash scripts/stage_source.sh` from the exact clean release commit to generate
the matching source archive. The scripts use the version in Cargo.toml.

Review the resulting packages, dependency notices, corresponding source and
platform compatibility before creating a new tagged release with checksums.
Do not replace previously published binaries or move existing release tags.
The public CI smoke tests are not a substitute for full reference parity
validation or installed-application testing. Store distribution and signing
have their own requirements.

Python is needed on the build machine only, not when running the engine.
