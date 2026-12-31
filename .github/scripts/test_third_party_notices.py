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

    def package(self, key, source="registry", files=None, needs=None, **fields):
        """Add a package to the metadata, with its files on the disk. `fields` replace those of the metadata."""
        for path, text in (files or {}).items():
            path = self.root / key / path
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        self.metadata["packages"].append(
            {
                "id": key,
                "name": key,
                "version": "1.0.0",
                "license": "MIT",
                "license_file": None,
                "source": source,
                "manifest_path": str(self.root / key / "Cargo.toml"),
                **fields,
            }
        )
        deps = [{"pkg": pkg, "dep_kinds": [{"kind": k} for k in kinds]} for pkg, kinds in (needs or {}).items()]
        self.metadata["resolve"]["nodes"].append({"id": key, "deps": deps})

    def change(self, name, **fields):
        """Replace fields of a package in the metadata."""
        next(package for package in self.metadata["packages"] if package["id"] == name).update(fields)

    def assert_refused(self, message):
        """The script prints no notices and names the reason, not a traceback."""
        result = self.run_script("program")
        self.assertEqual((result.returncode, result.stdout), (1, ""))
        self.assertEqual(result.stderr, f"error: deep 1.0.0 {message}\n")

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

    def test_prints_the_programs_and_the_name_version_and_licence_of_each_package(self):
        self.change("deep", license=None, license_file="COPYING")
        output = self.run_script("program", "other").stdout
        self.assertTrue(output.startswith("Outside packages for program, other.\n"))
        self.assertIn("=\nnormal 1.0.0\nLicence: MIT\n", output)
        self.assertIn("=\ndeep 1.0.0\nLicence: see below\n", output)

    def test_prints_the_versions_of_a_package_in_order(self):
        versions = [f"1.0.{number}" for number in range(8)]
        for version in versions:
            self.package(f"many {version}", files={"LICENSE": "text"}, name="many", version=version)
        self.package("versions", source=None, needs={f"many {version}": [None] for version in versions})
        self.metadata["workspace_members"].append("versions")
        output = self.run_script("versions").stdout
        self.assertEqual([line[5:] for line in output.splitlines() if line.startswith("many ")], versions)

    def test_prints_every_form_of_a_licence_file(self):
        names = ["NOTICE", "COPYRIGHT", "LICENCE", "license.md", "License_1.txt", "LICENSE-APACHE-2.0"]
        names += ["COPYING.LESSER", "LICENSE.MIT", "UNLICENSE", "MIT-LICENSE", "c/BSD-LICENCE.txt", "LICENSES/MIT.txt"]
        self.package("forms", source=None, needs={"many": [None]})
        self.package("many", files={name: f"text of {name}" for name in names})
        self.metadata["workspace_members"].append("forms")
        output = self.run_script("forms").stdout
        for name in names:
            with self.subTest(name):
                self.assertIn(f"-\n{name}\n\ntext of {name}\n", output)

    def test_prints_the_file_that_a_package_declares_once(self):
        self.package("terms", source=None, needs={"declares": [None]})
        self.package("declares", files={"LICENSE": "text a", "doc/TERMS": "text b"}, license_file="doc/TERMS")
        self.metadata["workspace_members"].append("terms")
        output = self.run_script("terms").stdout
        self.assertEqual((output.count("text a"), output.count("text b")), (1, 1))
        self.change("declares", license_file="LICENSE")
        self.assertEqual(self.run_script("terms").stdout.count("text a"), 1)

    def test_refuses_a_package_without_a_licence_file(self):
        (self.root / "deep" / "COPYING").unlink()
        self.assert_refused("holds no licence file")

    def test_refuses_a_file_that_may_be_no_licence_text(self):
        for name in ["license.rs", "LICENSE.rs", "src/copyright/mod.rs", "notice.png", "LICENSES/build.py"]:
            with self.subTest(name):
                path = self.root / "deep" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fn main() {}")
                self.assert_refused(f"holds {name}: licence text or not?")
                path.unlink()

    def test_refuses_an_empty_licence_file(self):
        (self.root / "deep" / "LICENSE").write_text(" \n")
        self.assert_refused("holds LICENSE without text")

    def test_refuses_a_link_and_a_declared_file_outside_the_package(self):
        (self.root / "outside").mkdir()
        (self.root / "outside" / "TERMS").write_text("private")
        for name, target in {"LICENSE": "outside/TERMS", "LICENSES": "outside", "LICENCE": "missing"}.items():
            with self.subTest(name):
                link = self.root / "deep" / name
                link.symlink_to(self.root / target)
                self.assert_refused(f"holds {name}, which is no file of the package")
                link.unlink()
        (self.root / "deep" / "doc").symlink_to(self.root / "outside")
        for name in ["../outside/TERMS", "doc/TERMS", str(self.root / "outside" / "TERMS"), "missing"]:
            with self.subTest(name):
                self.change("deep", license_file=name)
                self.assert_refused(f"holds {name}, which is no file of the package")

    def test_refuses_an_unknown_program_and_no_program(self):
        self.assertIn("no package of the workspace: normal", self.run_script("normal").stderr)
        self.assertEqual(self.run_script("normal").returncode, 1)
        self.assertEqual(self.run_script().returncode, 1)


if __name__ == "__main__":
    unittest.main()
