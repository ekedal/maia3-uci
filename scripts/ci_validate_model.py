#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Run the Rust executable against the exact validated model in CI."""
import os
from pathlib import Path
import platform
import subprocess
import sys

import onnxruntime

def main():
    assert onnxruntime.__version__ == "1.32.0"
    assert "CPUExecutionProvider" in onnxruntime.get_available_providers()
    capi = Path(onnxruntime.__file__).resolve().parent / "capi"
    names = {
        "Darwin": ("libonnxruntime.1.32.0.dylib", "libonnxruntime.dylib"),
        "Linux": ("libonnxruntime.so.1.32.0", "libonnxruntime.so"),
        "Windows": ("onnxruntime.dll",),
    }[platform.system()]
    library = next((capi / name for name in names if (capi / name).is_file()), None)
    if library is None:
        raise RuntimeError(f"CPU runtime library missing in {capi}: {list(capi.iterdir())}")
    env = dict(os.environ, ORT_DYLIB_PATH=str(library))
    engine = Path(os.environ["ENGINE"]).resolve(strict=True)
    model = Path("ci-model/maia3-23m.onnx").resolve(strict=True)
    manifest = Path("ci-model/maia3-23m.json").resolve(strict=True)
    print(f"{platform.platform()} | {platform.machine()} | ORT {onnxruntime.__version__}", flush=True)
    print(f"Runtime: {library}", flush=True)
    subprocess.run([str(engine), "--model", str(model), "--verify", str(manifest)],
                   env=env, check=True, timeout=120)
    subprocess.run([sys.executable, "scripts/test_uci.py", str(engine), str(model)],
                   env=env, check=True, timeout=120)

if __name__ == "__main__":
    main()
