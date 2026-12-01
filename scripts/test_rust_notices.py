# Copyright (C) 2026 Jan Roger Ekedal
# SPDX-License-Identifier: AGPL-3.0-only
from pathlib import Path
import tempfile
import unittest

from rust_notices import copy_rust_notices


class LicenseAuditTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.vendor = self.root / "vendor"
        self.vendor.mkdir()
        self.destination = self.root / "notices"
        self.extra = self.root / "extra"
        self.lock = self.root / "Cargo.lock"

    def crate(self, name, version, license_file=None):
        self.lock.write_text(
            f'[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "registry+https://example.invalid"\n',
            encoding="utf-8")
        crate = self.vendor / name
        crate.mkdir()
        metadata = f'[package]\nname = "{name}"\nversion = "{version}"\n'
        if license_file:
            metadata += f'license-file = "{license_file}"\n'
        (crate / "Cargo.toml").write_text(metadata, encoding="utf-8")
        return crate

    def audit(self):
        copy_rust_notices(self.vendor, self.destination, self.extra, self.lock)

    def test_root_license(self):
        crate = self.crate("example", "1.0.0")
        (crate / "LICENSE-MIT").write_text("MIT text", encoding="utf-8")
        self.audit()
        self.assertEqual((self.destination / "example/LICENSE-MIT").read_text(), "MIT text")

    def test_missing_license(self):
        crate = self.crate("example", "1.0.0")
        (crate / "NOTICE").write_text("notice only", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "No crate license text"):
            self.audit()

    def test_declared_license(self):
        crate = self.crate("example", "1.0.0", "terms.txt")
        (crate / "terms.txt").write_text("license terms", encoding="utf-8")
        self.audit()
        self.assertTrue((self.destination / "example/terms.txt").is_file())

    def test_missing_locked_crate(self):
        self.crate("example", "1.0.0").rename(self.root / "removed")
        with self.assertRaisesRegex(RuntimeError, "Missing locked vendored crates"):
            self.audit()

    def test_shakmaty_supplement(self):
        self.crate("shakmaty", "0.29.4")
        with self.assertRaisesRegex(RuntimeError, "Missing or changed required upstream license"):
            self.audit()
        source = Path(__file__).resolve().parents[1] / "licenses-extra/shakmaty/0.29.4/COPYING"
        destination = self.extra / "shakmaty/0.29.4/COPYING"
        destination.parent.mkdir(parents=True)
        destination.write_bytes(source.read_bytes())
        self.audit()
        self.assertEqual((self.destination / "shakmaty/COPYING").read_bytes(), source.read_bytes())
        destination.write_text("wrong license", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "Missing or changed required upstream license"):
            self.audit()


if __name__ == "__main__":
    unittest.main()
