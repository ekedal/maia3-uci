#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Check the complete set of staged assets before a manual release."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tomllib
import zipfile


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    directory = Path(sys.argv[1])
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    license_path = Path("licenses-extra/shakmaty/0.29.4/COPYING")
    license_text = license_path.read_bytes()
    model_sha = "b04078c1bc28e473cf9fa5c676b0701764b1af6f0f3b243109800dcb6b22c725"
    platforms = ("linux-x86_64", "macos-aarch64", "windows-x86_64")
    archives = [directory / f"maia3-uci-{version}-{p}.zip" for p in platforms]
    source = directory / f"maia3-uci-{version}-source.tar.gz"
    archives.append(source)
    for path in archives:
        expected = path.with_name(path.name + ".sha256").read_text().split()
        if expected != [digest(path), path.name]:
            raise RuntimeError(f"Archive checksum mismatch: {path}")
    for platform, archive in zip(platforms, archives):
        with zipfile.ZipFile(archive) as z:
            manifest = json.loads(z.read("manifest.json"))
            assert manifest["version"] == version and manifest["engineCommit"] == revision
            assert manifest["platform"] == platform and manifest["runtimeVersion"] == "1.32.0"
            names = z.namelist()
            assert len(names) == len(set(names))
            assert set(names) == set(manifest["files"]) | {"manifest.json"}
            for name, expected in manifest["files"].items():
                with z.open(name) as stream:
                    assert hashlib.file_digest(stream, "sha256").hexdigest() == expected, name
            assert manifest["files"]["maia3-23m.onnx"] == model_sha
            assert z.read("licenses/rust/shakmaty/COPYING") == license_text
    with tarfile.open(source, "r:gz") as tar:
        assert tar.extractfile("./ENGINE_COMMIT").read().decode().strip() == revision
        assert tar.extractfile("./" + license_path.as_posix()).read() == license_text
        assert tar.extractfile("./Cargo.lock").read() == Path("Cargo.lock").read_bytes()
        assert tar.getmember("./upstream/maia3-23m.pt").size > 0
        assert tar.getmember("./upstream/maia3-reference.tar.gz").size > 0
        assert tar.getmember("./vendor/shakmaty/Cargo.toml").size > 0
    (directory / "SHA256SUMS.txt").write_text(
        "".join(f"{digest(p)}  {p.name}\n" for p in archives), encoding="utf-8")
    print(f"PASS: all four archives, manifest hashes, revision and GPLv3 notice for {version}")


if __name__ == "__main__":
    main()
