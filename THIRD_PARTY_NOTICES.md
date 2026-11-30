# Third-party information

Maia 3 UCI is an independent Rust implementation. The original Maia 3 research, model weights and reference implementation are developed by the University of Toronto CSSLab and collaborators.

| Component | License information | Source |
|---|---|---|
| Maia 3 reference implementation | AGPL-3.0 | [Pinned upstream source and license](https://github.com/CSSLab/maia3/tree/1e13597c42d4858b7cfd7cfdae01e297263364b2) |
| Maia3-23M model | Model card refers to upstream licensing | [Pinned model card and checkpoint](https://huggingface.co/UofTCSSLab/Maia3-23M/tree/51a0145a8178046f7de23119160b136672deeb2b) |
| shakmaty 0.29.4 | GPL-3.0-or-later | [Source](https://github.com/niklasf/shakmaty) |
| ort / ort-sys 2.0.0-rc.10 | MIT OR Apache-2.0 | [Source](https://github.com/pykeio/ort) |
| ONNX Runtime 1.32.0 | MIT (runtime project; additional third-party notices apply) | [Source](https://github.com/microsoft/onnxruntime) |

See [Cargo.lock](Cargo.lock) for the complete locked Rust dependency graph. The Python tools are development/test dependencies only.

This document records principal components and provenance; it is not a complete redistribution notice bundle. Any binary distribution must include the applicable dependency licenses and notices and provide the complete corresponding source as required by the applicable licenses. Model and runtime packaging must preserve their relevant terms. No affiliation with or endorsement by upstream authors is implied.
