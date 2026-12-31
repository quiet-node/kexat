"""Tests of third_party_notices.py."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("third_party_notices.py")


class Notices(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.metadata = {"packages": [], "resolve": {"nodes": []}, "workspace_members": ["program", "other"]}
        self.package("program", source=None, needs={"normal": [None], "builder": ["build"], "tester": ["dev"]})
        self.package("other", source=None, needs={"unrelated": [None], "normal": [None]})
        self.package("normal", files={"LICENSE-MIT": "text of normal"}, needs={"deep": ["dev", None]})
        self.package("deep", files={"COPYING": "text of deep"})
        self.package("builder", files={"LICENSE": "text of builder", "c/LICENSE-code": "text of C code"})
        self.package("tester", files={"LICENSE": "text of tester"})
        self.package("unrelated", files={"LICENSE": "text of unrelated"})

    def package(self, name, source="registry", files=None, needs=None):
        """Add a package to the metadata, with its files on the disk."""
        for path, text in (files or {}).items():
            path = self.root / name / path
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        self.metadata["packages"].append(
            {
                "id": name,
                "name": name,
                "version": "1.0.0",
                "license": "MIT",
                "source": source,
                "manifest_path": str(self.root / name / "Cargo.toml"),
            }
        )
        deps = [{"pkg": pkg, "dep_kinds": [{"kind": k} for k in kinds]} for pkg, kinds in (needs or {}).items()]
        self.metadata["resolve"]["nodes"].append({"id": name, "deps": deps})

    def run_script(self, *programs):
        return subprocess.run(
            [sys.executable, "-I", SCRIPT, *programs],
            input=json.dumps(self.metadata),
            capture_output=True,
            text=True,
            check=False,
        )

    def test_names_what_the_program_is_built_from_and_nothing_else(self):
        result = self.run_script("program")
        self.assertEqual(result.returncode, 0, result.stderr)
        found = [line.removeprefix("text of ") for line in result.stdout.splitlines() if line.startswith("text of ")]
        self.assertEqual(found, ["builder", "C code", "deep", "normal"])

    def test_names_a_package_that_two_programs_share_once(self):
        result = self.run_script("program", "other")
        self.assertEqual(result.stdout.count("text of unrelated"), 1)
        self.assertEqual(result.stdout.count("text of normal"), 1)

    def test_names_sqlite_beside_the_licences_of_its_package(self):
        self.assertNotIn("SQLite", self.run_script("program").stdout)
        self.package("sqlcipher-src", files={"LICENSE-sqlcipher": "text of SQLCipher"})
        self.package("database", source=None, needs={"sqlcipher-src": ["build"]})
        self.metadata["workspace_members"].append("database")
        self.assertRegex(self.run_script("database").stdout, "(?s)text of SQLCipher.*public domain: SQLite ")

    def test_refuses_a_package_without_a_licence_file(self):
        (self.root / "deep" / "COPYING").unlink()
        result = self.run_script("program")
        self.assertEqual((result.returncode, result.stdout), (1, ""))
        self.assertIn("deep 1.0.0 holds no licence file", result.stderr)

    def test_refuses_an_unknown_program_and_no_program(self):
        self.assertIn("no package of the workspace: normal", self.run_script("normal").stderr)
        self.assertEqual(self.run_script("normal").returncode, 1)
        self.assertEqual(self.run_script().returncode, 1)


if __name__ == "__main__":
    unittest.main()
