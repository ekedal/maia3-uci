# Third-party information

Maia 3 UCI is an independent Rust implementation. The original Maia 3 research, model weights and reference implementation are developed by the University of Toronto CSSLab and collaborators.

| Component | License information | Source |
|---|---|---|
| Maia 3 reference implementation | AGPL-3.0 | [Pinned upstream source and license](https://github.com/CSSLab/maia3/tree/1e13597c42d4858b7cfd7cfdae01e297263364b2) |
| Maia3-23M model weights (checkpoint and ONNX export) | AGPL-3.0 (upstream repository license referenced by the model card for code and weights) | [Pinned model card and checkpoint](https://huggingface.co/UofTCSSLab/Maia3-23M/tree/51a0145a8178046f7de23119160b136672deeb2b) |
| shakmaty 0.29.4 | GPL-3.0-or-later | [Exact upstream source](https://github.com/niklasf/shakmaty/tree/a26c4866173715eec45c6412a83337e364518d47) · [GPLv3 text](licenses-extra/shakmaty/0.29.4/COPYING) |
| ort / ort-sys 2.0.0-rc.10 | MIT OR Apache-2.0 | [Source](https://github.com/pykeio/ort) |
| ONNX Runtime 1.32.0 | MIT (runtime project; additional third-party notices apply) | [Source](https://github.com/microsoft/onnxruntime) |

See [Cargo.lock](Cargo.lock) for the complete locked Rust dependency graph. The original v0.1.0 packages omitted shakmaty's standalone GPLv3 text because the crate archive did not include it. The [verbatim supplemental license](https://github.com/ekedal/maia3-uci/blob/main/licenses-extra/shakmaty/0.29.4/COPYING) is available separately; subsequent packages include it automatically. Existing published archives are not silently replaced. The Python tools are development/test dependencies only.

The project applies the pinned upstream AGPL-3.0 license to the Maia3-23M weights and ONNX export; the model card refers to the upstream repository for code and weights licensing. The paper's separate CC BY 4.0 notice is not a weights license. Upstream copyright and attribution remain with their respective authors.

This overview is accompanied by the dependency license and notice files in each standalone package. The [GitHub release](https://github.com/ekedal/maia3-uci/releases) matching this package's version (see `manifest.json`, including `engineCommit`) provides matching engine source, locked vendored Rust dependencies, the pinned upstream reference implementation, original checkpoint, build/export scripts and SHA-256 checksums. The ONNX Runtime distribution retains its wheel notices; its [matching upstream source](https://github.com/microsoft/onnxruntime/tree/v1.32.0) and [build instructions](https://onnxruntime.ai/docs/build/) are available separately. Redistributors must preserve applicable notices and meet the relevant source and license obligations. No affiliation with or endorsement by upstream authors is implied.
