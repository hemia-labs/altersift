"""Local archive checks with a synthetic executable, without Rust or Docker."""

import os
import platform
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


class PackageTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="package test ")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.work = self.root / "scratch"
        self.work.mkdir()
        self.script = self.root / "scripts/package-probe.sh"
        self.script.parent.mkdir()
        shutil.copy2(ROOT / "scripts/package-probe.sh", self.script)
        for name in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
            (self.root / name).write_text("Test " + name)
        (self.root / "unrelated.txt").write_text("Must stay out of the archive")
        self.probe = self.root / "probe"
        self.probe.write_text("""#!/bin/sh
set -eu
test "$PWD" != "$ORIGINAL"
test "$(ls -A | wc -l)" -eq 5
test "$(cat LICENSE)" = "Test LICENSE"
test "$(cat THIRD_PARTY_NOTICES.md)" = "Test THIRD_PARTY_NOTICES.md"
test -s README.md
grep -q 'major: 17' altersift.example.yml
echo 'extracted probe ran'
exit "$PROBE_EXIT"
""")
        self.probe.chmod(0o755)
        self.target = ("aarch64-apple-darwin" if platform.system() == "Darwin"
                       else "x86_64-unknown-linux-gnu")

    def package(self, expected=0, probe_exit=0):
        result = subprocess.run(
            [self.script, self.target, self.probe], cwd=self.root,
            env={**os.environ, "TMPDIR": str(self.work), "ORIGINAL": str(self.root),
                 "PROBE_EXIT": str(probe_exit)}, capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, expected, result.stderr + result.stdout)
        self.assertEqual(list(self.work.iterdir()), [])
        return result.stdout + result.stderr

    def test_round_trip_and_tampering(self):
        output = self.package()
        self.assertIn(".tar.gz: OK", output)
        self.assertIn("Altered copy rejected", output)
        self.assertIn("extracted probe ran", output)

    def test_missing_notices_stop_before_execution(self):
        (self.root / "THIRD_PARTY_NOTICES.md").unlink()
        output = self.package(expected=1)
        self.assertIn("THIRD_PARTY_NOTICES.md", output)
        self.assertNotIn("extracted probe ran", output)

    def test_propagates_failure_of_extracted_executable(self):
        self.assertIn("extracted probe ran", self.package(expected=7, probe_exit=7))

    def test_rejects_unknown_target(self):
        self.target = "unknown"
        self.assertIn("Unsupported probe target", self.package(expected=2))
