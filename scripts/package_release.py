#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Build and test a standalone release package from the validated runtime."""
import hashlib
import importlib.metadata
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile

import onnxruntime

MODEL_SHA = "b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725"
RUNTIME = "1.32.0"
PLATFORMS = {
    "macos-aarch64": ("maia3-uci", "libonnxruntime.1.32.0.dylib"),
    "windows-x86_64": ("maia3-uci.exe", "onnxruntime.dll"),
    "linux-x86_64": ("maia3-uci", "libonnxruntime.so.1.32.0"),
}


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def copy_notices(stage):
    licenses = stage / "licenses"
    licenses.mkdir()
    for name in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
        shutil.copy2(name, stage / name)
    distribution = importlib.metadata.distribution("onnxruntime")
    names = set()
    for item in distribution.files or []:
        name = item.name
        if any(word in name.lower() for word in ("license", "notice", "copyright", "copying")):
            source = Path(distribution.locate_file(item))
            if source.is_file():
                target = licenses / "onnxruntime" / Path(str(item))
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)
                names.add(name.lower())
    if not any("license" in name for name in names) or not any("notice" in name for name in names):
        raise RuntimeError("ONNX Runtime wheel must contain license and third-party notices")
    vendor = Path("vendor")
    if not vendor.is_dir():
        raise RuntimeError("Run cargo vendor --locked vendor first")
    for crate in sorted(vendor.iterdir()):
        if not crate.is_dir():
            continue
        for source in crate.rglob("*"):
            if source.is_file() and any(source.name.lower().startswith(word) for word in ("license", "copying", "notice", "copyright")):
                target = licenses / "rust" / crate.name / source.relative_to(crate)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)
    shutil.copy2("Cargo.lock", stage / "Cargo.lock")


def main():
    version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    platform = os.environ["PACKAGE_PLATFORM"]
    exe, runtime = PLATFORMS[platform]
    assert onnxruntime.__version__ == RUNTIME
    model = Path("ci-model/maia3-23m.onnx")
    assert sha256(model) == MODEL_SHA and model.stat().st_size == 92044736
    wheel, = Path("runtime-wheel").glob("*.whl")
    capi = Path(onnxruntime.__file__).resolve().parent / "capi"
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    dist = Path("dist")
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="maia3-package-") as work:
        stage = Path(work) / "maia3"
        stage.mkdir()
        shutil.copy2(Path(os.environ["ENGINE"]), stage / exe)
        shutil.copy2(model, stage / model.name)
        # Include the actual runtime and provider shared libraries, not the
        # Python extension or Python environment.
        for source in capi.iterdir():
            name = source.name
            if source.is_file() and (name == runtime or
                    name.startswith(("libonnxruntime_providers_", "onnxruntime_providers_"))):
                shutil.copy2(source, stage / name)
        if not (stage / runtime).is_file():
            raise RuntimeError("Expected CPU runtime library not found: " + runtime)
        if os.name != "nt":
            (stage / exe).chmod(0o755)
        copy_notices(stage)
        # Run from the staged executable and absolute packaged runtime path.
        env = dict(os.environ, ORT_DYLIB_PATH=str(stage / runtime))
        for key in ("PYTHONPATH", "PYTHONHOME", "LD_LIBRARY_PATH", "DYLD_LIBRARY_PATH"):
            env.pop(key, None)
        subprocess.run([str(stage / exe), "--model", str(stage / model.name),
                        "--verify", str(Path("ci-model/maia3-23m.json").resolve())],
                       env=env, cwd=stage, check=True, timeout=120)
        subprocess.run([sys.executable, str(Path("scripts/test_uci.py").resolve()),
                        str(stage / exe), str(stage / model.name)],
                       env=env, cwd=stage, check=True, timeout=120)
        if platform == "linux-x86_64":
            for binary in (stage / exe, stage / runtime):
                output = subprocess.check_output(["ldd", str(binary)], text=True)
                print(output)
                if "not found" in output:
                    raise RuntimeError("Missing Linux dependency")
        if platform == "macos-aarch64":
            for binary in (stage / exe, stage / runtime):
                subprocess.run(["otool", "-L", str(binary)], check=True)
                subprocess.run(["otool", "-l", str(binary)], check=True)
        manifest = {
            "schema": 1, "version": version, "engineCommit": revision,
            "platform": platform, "runtimeVersion": RUNTIME,
            "wheel": wheel.name, "wheelSha256": sha256(wheel),
            "executable": exe, "runtime": runtime, "model": model.name,
            "files": {p.relative_to(stage).as_posix(): sha256(p)
                      for p in sorted(stage.rglob("*")) if p.is_file()},
        }
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        archive = dist / (f"maia3-uci-{version}-{platform}.zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as out:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    out.write(path, path.relative_to(stage).as_posix())
        (dist / (archive.name + ".sha256")).write_text(sha256(archive) + "  " + archive.name + "\n")
        print(archive.name, sha256(archive), flush=True)


if __name__ == "__main__":
    main()
