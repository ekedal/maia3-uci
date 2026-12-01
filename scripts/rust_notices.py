#!/usr/bin/env python3
# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
"""Collect locked Rust dependency notices and fail closed on missing license texts."""
import hashlib
from pathlib import Path
import shutil
import tempfile
import tomllib


# Version-specific required supplemental license files, pinned to upstream
# Git blob identities. Never apply an old override to a new crate version.
REQUIRED_EXTRA = {
    ("shakmaty", "0.29.4"): {
        "COPYING": "94a9ed024d3859793618152ea559a168bbcbb5e2",
    },
}


def git_blob_sha(path):
    data = path.read_bytes()
    return hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()


def nonempty(path):
    return path.is_file() and path.stat().st_size > 0


def is_license(path):
    return path.name.lower().startswith(("license", "licence", "copying"))


def is_notice(path):
    return is_license(path) or path.name.lower().startswith(("notice", "copyright"))


def copy_rust_notices(vendor, destination, extra, lockfile):
    """Check coverage of every locked external crate, including other targets."""
    locked = tomllib.loads(lockfile.read_text(encoding="utf-8"))["package"]
    expected = {(p["name"], p["version"]) for p in locked if "source" in p}
    if not vendor.is_dir():
        raise RuntimeError("Run cargo vendor --locked vendor first")
    seen = set()
    for crate in sorted(vendor.iterdir()):
        if not crate.is_dir():
            continue
        package = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf-8"))["package"]
        key = (package["name"], package["version"])
        if key not in expected or key in seen:
            raise RuntimeError(f"Unexpected or duplicate vendored crate: {key}")
        seen.add(key)
        target = destination / crate.name
        for source in crate.rglob("*"):
            if nonempty(source) and is_notice(source):
                output = target / source.relative_to(crate)
                output.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, output)

        # A random nested license may belong to a bundled third-party
        # component rather than the crate itself. Require a root license,
        # a declared license-file, or a reviewed version-specific supplement.
        covered = any(nonempty(p) and is_license(p) for p in crate.iterdir())
        declared = package.get("license-file")
        if declared:
            source = crate / declared
            if not nonempty(source) or not source.resolve().is_relative_to(crate.resolve()):
                raise RuntimeError(f"Missing or invalid declared license-file: {key}: {declared}")
            output = target / source.relative_to(crate)
            output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, output)
            covered = True

        for name, expected_blob in REQUIRED_EXTRA.get(key, {}).items():
            source = extra / key[0] / key[1] / name
            if not nonempty(source) or git_blob_sha(source) != expected_blob:
                raise RuntimeError(f"Missing or changed required upstream license: {key}: {name}")
            output = target / name
            output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, output)
            covered = True

        if not covered:
            raise RuntimeError(f"No crate license text for {key}; review upstream and add a pinned supplement")
    if missing := expected - seen:
        raise RuntimeError(f"Missing locked vendored crates: {sorted(missing)}")
    print(f"PASS: collected license texts for {len(seen)} locked Rust crates", flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="rust-notices-") as tmp:
        copy_rust_notices(Path("vendor"), Path(tmp), Path("licenses-extra"), Path("Cargo.lock"))
