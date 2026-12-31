"""Tests of sbom.py with a made-up workspace and a made-up schema. The release run compares the real list with the published schema."""

import hashlib
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

import sbom  # noqa: E402


def package(name, version="0.0.1", licence=None, source=None, kind="lib"):
    return {"id": f"{name}#{version}", "name": name, "version": version, "license": licence, "source": source, "targets": [{"kind": [kind]}, {"kind": ["test"]}]}


def node(name, *needed):
    return {"id": name, "deps": [{"pkg": other, "dep_kinds": [{"kind": kind} for kind in kinds]} for other, kinds in needed]}


OUTSIDE = "registry+https://github.com/rust-lang/crates.io-index"
C_VERSION = "7.0.0+sqlcipher-4.5.6-sqlite-3.2.1-libtomcrypt-1.0.0"
C = re.sub(r"[^A-Za-z0-9.-]", "-", "sqlcipher-src-" + C_VERSION)
COMPILER = "rustc 1.2.3 (made-up)\nhost: made-up\nrelease: 1.2.3\n"


def workspace():
    return {
        "packages": [
            package("kexat"), package("kexatd"), package("other"),
            package("in_both", "1.0.0", "MIT/Apache-2.0", OUTSIDE), package("in_both", "2.0.0", None, OUTSIDE),
            package("libsqlite3-sys", "5.0.0", "MIT", OUTSIDE), package("sqlcipher-src", C_VERSION, "MIT", OUTSIDE), package("macro", "6.0.0", "MIT", OUTSIDE, "proc-macro"),
            package("for-tests", "4.0.0", "MIT", OUTSIDE),
        ],
        "workspace_members": ["kexat#0.0.1", "kexatd#0.0.1", "other#0.0.1"],
        "resolve": {"nodes": [
            node("kexat#0.0.1", ("in_both#1.0.0", [None]), ("for-tests#4.0.0", ["dev"])),
            node("kexatd#0.0.1", ("in_both#1.0.0", [None, "dev"]), ("in_both#2.0.0", [None, "build"]), ("libsqlite3-sys#5.0.0", [None])),
            node("other#0.0.1", ("for-tests#4.0.0", [None])),
            node("in_both#1.0.0", ("macro#6.0.0", [None])), node("in_both#2.0.0"), node("macro#6.0.0"), node("for-tests#4.0.0"),
            node("libsqlite3-sys#5.0.0", ("sqlcipher-src#" + C_VERSION, ["build"])), node("sqlcipher-src#" + C_VERSION),
        ]},
    }


def lockfile():
    outside = [("in_both", "1.0.0"), ("in_both", "2.0.0"), ("libsqlite3-sys", "5.0.0"), ("sqlcipher-src", C_VERSION), ("macro", "6.0.0"), ("for-tests", "4.0.0")]
    return {"package": [{"name": "kexat", "version": "0.0.1"}] + [{"name": name, "version": version, "checksum": digest(name + version)} for name, version in outside]}


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


class Write(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.archive = Path(folder.name) / "kexat-v0.0.1.tar.gz"
        self.archive.write_bytes(b"made-up archive")
        self.source = Path(folder.name) / "sqlcipher" / "sqlcipher.c"
        self.source.parent.mkdir()
        self.source.write_text('#define CIPHER_VERSION_NUMBER 4.5.6\n#define SQLITE_VERSION        "3.2.1"\n#define SQLITE_VERSION_NUMBER 3002001\n')

    def write(self, metadata=None, lock=None, compiler=COMPILER):
        metadata = metadata or workspace()
        for one in metadata["packages"]:
            one["manifest_path"] = str(self.archive.parent / "Cargo.toml")
        return sbom.write(metadata, lock or lockfile(), compiler, self.archive, "v0.0.1", "c" * 40, 0)

    def test_it_names_what_the_programs_are_built_from(self):
        found = {entry["SPDXID"]: entry for entry in self.write()["packages"]}
        named = ("release", "kexat-0.0.1", "kexatd-0.0.1", "in-both-1.0.0", "in-both-2.0.0", "macro-6.0.0", "libsqlite3-sys-5.0.0", C, "Rust-standard-library-1.2.3", "SQLCipher-4.5.6", "SQLite-3.2.1")
        self.assertEqual(found.keys(), {"SPDXRef-" + name for name in named})
        self.assertEqual(found["SPDXRef-in-both-1.0.0"]["checksums"], [{"algorithm": "SHA256", "checksumValue": digest("in_both1.0.0")}])
        self.assertEqual(found["SPDXRef-in-both-1.0.0"]["licenseDeclared"], "MIT OR Apache-2.0")
        self.assertEqual(found["SPDXRef-in-both-2.0.0"]["licenseDeclared"], "NOASSERTION")
        self.assertEqual(found["SPDXRef-kexat-0.0.1"]["licenseDeclared"], "AGPL-3.0-only")
        self.assertIn("c" * 40, found["SPDXRef-kexat-0.0.1"]["downloadLocation"])
        self.assertEqual(found["SPDXRef-in-both-1.0.0"]["externalRefs"][0]["referenceLocator"], "pkg:cargo/in_both@1.0.0")
        self.assertEqual(found["SPDXRef-" + C]["externalRefs"][0]["referenceLocator"], "pkg:cargo/sqlcipher-src@" + C_VERSION.replace("+", "%2B"))

    def test_it_holds_the_hash_of_the_archive(self):
        release = self.write()["packages"][0]
        self.assertEqual(release["packageFileName"], self.archive.name)
        self.assertEqual(release["checksums"][0]["checksumValue"], hashlib.sha256(b"made-up archive").hexdigest())

    def test_it_says_what_needs_what(self):
        found = {(one["spdxElementId"][8:], one["relationshipType"], one["relatedSpdxElement"][8:]) for one in self.write()["relationships"]}
        self.assertEqual(found, {
            ("DOCUMENT", "DESCRIBES", "release"), ("release", "CONTAINS", "kexat-0.0.1"), ("release", "CONTAINS", "kexatd-0.0.1"),
            ("kexat-0.0.1", "DEPENDS_ON", "in-both-1.0.0"), ("kexatd-0.0.1", "DEPENDS_ON", "in-both-1.0.0"), ("kexatd-0.0.1", "DEPENDS_ON", "in-both-2.0.0"),
            ("in-both-2.0.0", "BUILD_DEPENDENCY_OF", "kexatd-0.0.1"), ("macro-6.0.0", "BUILD_DEPENDENCY_OF", "in-both-1.0.0"),
            ("kexatd-0.0.1", "DEPENDS_ON", "libsqlite3-sys-5.0.0"), (C, "BUILD_DEPENDENCY_OF", "libsqlite3-sys-5.0.0"),
            ("kexat-0.0.1", "CONTAINS", "Rust-standard-library-1.2.3"), ("kexatd-0.0.1", "CONTAINS", "Rust-standard-library-1.2.3"),
            ("libsqlite3-sys-5.0.0", "CONTAINS", "SQLCipher-4.5.6"), ("SQLCipher-4.5.6", "CONTAINS", "SQLite-3.2.1"),
        })

    def test_it_has_the_forms_that_the_schema_does_not_check(self):
        found = self.write()
        self.assertRegex(found["creationInfo"]["created"], r"\A\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ\Z")
        for entry in found["packages"]:
            self.assertRegex(entry["licenseDeclared"], r"\A[A-Za-z0-9.-]+( (OR|AND) [A-Za-z0-9.-]+)*\Z")
            for checksum in entry.get("checksums", []):
                self.assertRegex(checksum["checksumValue"], r"\A[0-9a-f]{64}\Z")
        names = {entry["SPDXID"] for entry in found["packages"]} | {"SPDXRef-DOCUMENT"}
        for one in found["relationships"]:
            self.assertLessEqual({one["spdxElementId"], one["relatedSpdxElement"]}, names)

    def test_it_refuses_versions_that_are_unclear(self):
        good = self.source.read_text()
        for source in (good.replace("4.5.6", "4.5.7"), good.replace('"3.2.1"', '"3.2.2"'), good.replace("CIPHER_VERSION_NUMBER", "OTHER"), good * 2):
            with self.subTest(source=source), self.assertRaises(sbom.SbomError):
                self.source.write_text(source)
                self.write()
        self.source.write_text(good)
        with self.assertRaisesRegex(sbom.SbomError, "compiler"):
            self.write(compiler="rustc 1.2.3\n")

    def test_it_refuses_an_outside_package_without_a_checksum(self):
        lock = lockfile()
        del lock["package"][1]
        with self.assertRaisesRegex(sbom.SbomError, "in_both 1.0.0"):
            self.write(lock=lock)

    def test_it_refuses_a_package_from_elsewhere(self):
        for source in ("registry+https://other.example/index", "git+https://github.com/rust-lang/crates.io-index", OUTSIDE + "/", "", None):
            with self.subTest(source=source), self.assertRaisesRegex(sbom.SbomError, "in_both 1.0.0"):
                metadata = workspace()
                metadata["packages"][3]["source"] = source
                self.write(metadata)

    def test_it_refuses_a_workspace_without_a_program(self):
        metadata = workspace()
        metadata["workspace_members"].remove("kexatd#0.0.1")
        with self.assertRaisesRegex(sbom.SbomError, "two programs"):
            self.write(metadata)


class Check(unittest.TestCase):
    SCHEMA = {
        "$id": "made-up", "type": "object", "required": ["name"], "additionalProperties": False,
        "properties": {"name": {"type": "string"}, "kinds": {"type": "array", "minItems": 1, "items": {"enum": ["A", "B"], "type": "string"}}, "count": {"type": "integer"}},
    }

    def test_it_finds_each_kind_of_difference(self):
        self.assertEqual(sbom.differences(self.SCHEMA, {"name": "x", "kinds": ["A"], "count": 1}), [])
        for value, reason in (
            ([], "no object"), ({}, "lacks name"), ({"name": 1}, "no string"), ({"name": "x", "more": 1}, "unknown field more"),
            ({"name": "x", "kinds": []}, "too few"), ({"name": "x", "kinds": ["A", "C"]}, "entry 1 has a value"), ({"name": "x", "count": True}, "no integer"),
        ):
            with self.subTest(value=value):
                found = sbom.differences(self.SCHEMA, value)
                self.assertEqual(len(found), 1)
                self.assertIn(reason, found[0])

    def test_it_stops_at_a_keyword_that_it_does_not_know(self):
        for schema in ({"pattern": "x"}, {"additionalProperties": {"type": "string"}}):
            with self.subTest(schema=schema), self.assertRaises(sbom.SbomError):
                sbom.differences(schema, "x")

    def test_what_it_cannot_read_is_no_difference(self):
        with tempfile.TemporaryDirectory() as folder:
            schema, listed = Path(folder) / "schema", Path(folder) / "list"
            for schema_text, list_text, code in (
                ('{"type": "string"}', "{}", 1), ("[]", "{}", 2), ("{}", "[]", 2), ("{", "{}", 2), ('{"type": "other"}', "{}", 2), ("[" * 100000, "{}", 2), ("{}", '{"packages": []}', 0),
            ):
                with self.subTest(schema=schema_text[:20], listed=list_text):
                    schema.write_text(schema_text)
                    listed.write_text(list_text)
                    done = subprocess.run([sys.executable, "-I", "-B", sbom.__file__, "check", schema, listed], capture_output=True, check=False)
                    self.assertEqual(done.returncode, code, done.stderr[-300:])


if __name__ == "__main__":
    unittest.main()
