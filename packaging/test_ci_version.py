import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from ci_version import parse, release_version, stamp


class VersionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        self.git("init", "--quiet")
        self.git("commit", "--allow-empty", "-qm", "Initial")

    def git(self, *args):
        subprocess.run(["git", "-c", "user.name=CI", "-c", "user.email=ci@example.org",
                        "-c", "commit.gpgsign=false", *args], check=True)

    def test_numeric_order_retries_and_explicit_version(self):
        base = (1, 0, 1)
        self.assertEqual(release_version(base), base)
        self.git("tag", "v1.0.9")
        self.git("tag", "-a", "v1.0.10", "-m", "Release")
        self.git("tag", "v2.0.0-rc1")
        self.assertEqual(release_version(base), (1, 0, 10))
        self.git("commit", "--allow-empty", "-qm", "Update")
        self.assertEqual(release_version(base), (1, 0, 11))
        self.assertEqual(release_version((1, 1, 0)), (1, 1, 0))
        self.git("tag", "v1.0.11")
        self.git("checkout", "--quiet", "HEAD~1")
        self.assertEqual(release_version(base), (1, 0, 10))

    def test_stale_untagged_commit_cannot_become_latest(self):
        self.git("commit", "--allow-empty", "-qm", "Update")
        self.git("tag", "v1.0.2")
        self.git("checkout", "--quiet", "HEAD~1")
        with self.assertRaises(ValueError):
            release_version((1, 0, 1))

    def test_stamp_only_changes_the_application(self):
        app = 'name = "bandwerk"\nversion = "1.0.1"\n'
        dep = 'name = "dependency"\nversion = "1.0.1"\n'
        Path("Cargo.toml").write_text(app)
        Path("Cargo.lock").write_text(app + dep)
        stamp("1.0.2")
        expected = app.replace("1.0.1", "1.0.2")
        self.assertEqual(Path("Cargo.toml").read_text(), expected)
        self.assertEqual(Path("Cargo.lock").read_text(), expected + dep)
        for invalid in ("1.0.2-beta", "1.0.65536", "1.256.0", "256.0.0"):
            with self.assertRaises(ValueError):
                parse(invalid)
