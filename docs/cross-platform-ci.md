# Cross-platform inference CI

The normal build workflow compiles and runs Rust unit tests without a model.
The separate **Cross-platform model validation** workflow is manually triggered on private main only. It uses the exact 23M ONNX model exported and validated on macOS, not a platform-specific re-export. The production hash check remains unchanged.

## Supply test assets (private repository only)

Use the existing release with tag `ci-model-23m` in the private repository. Do not make the repository public. Attach the original `maia3-23m.onnx` and `maia3-23m.json` from the evaluation artifacts directory. Do not commit these files or include credentials. The staging job uses read-only contents permission, verifies the model hash and manifest revision and creates a private workflow artifact with one-day retention. The matrix jobs have read-only permissions. Delete the internal release and remaining artifacts before making the repository public unless redistribution has been explicitly approved.

Run the workflow on main from Actions. It tests macOS ARM64, Windows x64 and Ubuntu 22.04 x64, using Python 3.12 to provision the CPU ONNX Runtime 1.32.0 library and run the existing UCI harness. The engine uses the shared library directly, not Python. Each job runs locked Rust unit tests and a release build, 42 reference-policy comparisons (TVD <= 1e-4), 36 legal-move cases and the existing terminal, infinite/stop, timing stop, low-clock and quit checks.

This does not yet verify signed/packaged runtime libraries, older Linux targets, app-store compatibility or DeepVariations integration. The runtime wheel layout and workflow are not verified until CI succeeds.
