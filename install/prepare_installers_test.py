"""Release installer help links must identify the checked-out source revision."""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest


spec = importlib.util.spec_from_file_location("prepare_installers", Path(__file__).with_name("prepare-installers.py"))
prepare_installers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prepare_installers)


class PrepareInstallersTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.source = self.root / "source"
        self.source.mkdir()
        self.original = {
            "install.sh": b"#!/bin/sh\ndocs_revision='main'\nprintf done\n",
            "install.ps1": b"$documentationRevision = 'main'\r\nWrite-Host done\r\n",
        }
        for name, contents in self.original.items():
            (self.source / name).write_bytes(contents)
        self.output = self.root / "staged"

    def test_immutable_links_and_line_endings_without_source_changes(self):
        for revision in ("a" * 40, "b" * 64, "main"):
            with self.subTest(revision=revision):
                prepare_installers.prepare(self.source, self.output, revision)
                for name, original in self.original.items():
                    self.assertEqual((self.source / name).read_bytes(), original)
                    self.assertEqual((self.output / name).read_bytes(), original.replace(b"main", revision.encode("ascii")))

    def test_revision_cannot_inject_a_path_or_script(self):
        for revision in ("", "HEAD", "v1.2.3", "A" * 40, "a" * 39, "a" * 41, "../main", "main'\nexit 0"):
            with self.subTest(revision=revision), self.assertRaises(ValueError):
                prepare_installers.prepare(self.source, self.output, revision)
        self.assertFalse(self.output.exists())

    def assert_sources_unchanged(self):
        self.assertEqual({path.name: path.read_bytes() for path in self.source.iterdir()}, self.original)

    def test_same_directory_is_refused(self):
        with self.assertRaises(ValueError):
            prepare_installers.prepare(self.source, self.source, "a" * 40)
        self.assert_sources_unchanged()
        self.assertCountEqual(self.root.iterdir(), [self.source])

    def test_hard_link_is_refused(self):
        self.output.mkdir()
        alias = self.output / "install.sh"
        os.link(self.source / "install.sh", alias)
        with self.assertRaises(ValueError):
            prepare_installers.prepare(self.source, self.output, "a" * 40)
        self.assert_sources_unchanged()
        self.assertCountEqual(self.output.iterdir(), [alias])
        self.assertTrue(alias.samefile(self.source / "install.sh"))

    def test_symlink_is_refused(self):
        self.output.mkdir()
        alias = self.output / "install.sh"
        try:
            alias.symlink_to(self.source / "install.sh")
        except OSError as error:
            if os.name == "nt" and getattr(error, "winerror", None) == 1314:
                self.skipTest("Windows file symlink creation requires a privilege unavailable in this session (WinError 1314)")
            raise
        with self.assertRaises(ValueError):
            prepare_installers.prepare(self.source, self.output, "a" * 40)
        self.assert_sources_unchanged()
        self.assertCountEqual(self.output.iterdir(), [alias])
        self.assertTrue(alias.is_symlink())
        self.assertEqual(Path(os.readlink(alias)), self.source / "install.sh")

    def test_missing_or_duplicate_marker_refuses_partial_staging(self):
        for contents in (b"no revision", self.original["install.ps1"] * 2):
            (self.source / "install.ps1").write_bytes(contents)
            with self.assertRaises(ValueError):
                prepare_installers.prepare(self.source, self.output, "a" * 40)
            self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
