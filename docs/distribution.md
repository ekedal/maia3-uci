# Distribution candidate workflow

The private **Maia 3 distribution candidates** workflow stages standalone CPU
packages for macOS ARM64, Windows x64 and Linux x64, using the exact validated
23M model from the internal CI release. The original private model release is
not a public download channel.

Each job tests the staged executable against the model fixtures and UCI harness,
collects the matching ONNX Runtime library and wheel notices, and writes a ZIP
and SHA-256 file. The source job stages the exact engine source, vendored Rust
dependencies, pinned upstream reference implementation and original checkpoint.

These are **private candidates**, not published releases. Review the dependency
notices, matching ONNX Runtime source and build information, model redistribution
terms, minimum OS versions and installed-app behavior before authorizing public
distribution. Store-specific licensing and sandbox compatibility are separate
gates. Do not make the repository public with internal CI artifacts or releases
still attached. After review, publish approved immutable assets and source
with their hashes; the consumer must pin those hashes before downloading them.

Builds use Python only on the build machine. The packaged program requires no
Python installation or network access.
