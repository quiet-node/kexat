"""Tests of package_copies.py with a made-up lock file and a made-up Cargo home."""

import contextlib
import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import package_copies as pc  # noqa: E402
from test_check_fetched import REGISTRY, stored  # noqa: E402

PACKAGES = (("ab", "1.0.0"), ("Abcd-e", "1.0.0"), ("Abcd-e", "2.0.0"))


def line(name, version, data, **changes):
    """Return the line of the index for a package that is this file."""
    return json.dumps({"name": name, "vers": version, "deps": [], "cksum": hashlib.sha256(data).hexdigest(), "features": {}, "yanked": False} | changes)


class Copies(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name)
        self.root, self.home = self.top / "root", self.top / "home/registry"
        (self.root / ".github").mkdir(parents=True)
        (self.home / "src" / REGISTRY).mkdir(parents=True)
        (self.home / "cache" / REGISTRY).mkdir(parents=True)
        self.lock()
        lines = {}
        for name, version in PACKAGES:
            data = f"{name} {version}".encode()
            (self.home / "cache" / REGISTRY / f"{name}-{version}.crate").write_bytes(data)
            lines.setdefault(name, []).extend([version, line(name, version, data)])
        # The index also holds versions that the lock file does not name.
        lines["ab"] += ["9.0.0", line("ab", "9.0.0", b"")]
        self.lines = lines
        for name, texts in lines.items():
            stored(self.home / "index" / REGISTRY / ".cache", name, texts)

    def lock(self, packages=PACKAGES, name="Cargo.lock", source=pc.CRATES_IO):
        """Write a lock file with one package of the workspace and these from outside."""
        text = 'version = 4\n[[package]]\nname = "kexat"\nversion = "0.0.1"\n'
        for package, version in packages:
            text += f'[[package]]\nname = "{package}"\nversion = "{version}"\nsource = "{source}"\nchecksum = "{hashlib.sha256(f"{package} {version}".encode()).hexdigest()}"\n'
        (self.root / name).parent.mkdir(exist_ok=True)
        (self.root / name).write_text(text)

    def run_check(self, listed=""):
        """Run the script with this list, or without one, and return the exit code, the output and the folder of the copies."""
        if listed is not None:
            (self.root / pc.LIST).write_text(listed)
        copies = Path(tempfile.mkdtemp(dir=self.top)) / "copies"
        output, before = io.StringIO(), Path.cwd()
        os.chdir(self.root)
        try:
            with contextlib.redirect_stdout(output):
                code = pc.main([str(self.home / "src" / REGISTRY), str(copies)])
        finally:
            os.chdir(before)
        return code, output.getvalue(), copies

    def made(self):
        """Return the list that the script prints for the copies."""
        return self.run_check()[1].partition("The new list:\n")[2]

    def test_the_copies_are_a_local_registry_and_equal_their_list(self):
        listed = self.made()
        code, output, copies = self.run_check(listed)
        self.assertEqual(code, 0, output)
        found = {path.relative_to(copies).as_posix(): path.read_bytes() for path in copies.rglob("*") if path.is_file()}
        self.assertEqual(set(found), {"ab-1.0.0.crate", "Abcd-e-1.0.0.crate", "Abcd-e-2.0.0.crate", "index/2/ab", "index/ab/cd/abcd-e"})
        self.assertEqual(found["index/2/ab"].decode(), self.lines["ab"][1] + "\n")
        self.assertEqual(found["index/ab/cd/abcd-e"].decode(), "".join(f"{text}\n" for text in self.lines["Abcd-e"][1::2]))
        self.assertEqual({entry[66:]: entry[:64] for entry in listed.splitlines()}, {name: hashlib.sha256(data).hexdigest() for name, data in found.items()})

    def test_another_list_has_an_exit_code_of_its_own(self):
        listed = self.made()
        for other in ("", listed + f"{'0' * 64}  x\n", listed.replace("Abcd-e-1", "Abcd-e-3"), "\n" + listed, listed[:-1]):
            with self.subTest(other[-80:]):
                code, output, _ = self.run_check(other)
                self.assertEqual(code, 3)
                self.assertTrue(output.endswith("The new list:\n" + listed))

    def test_a_changed_line_of_the_index_is_a_difference(self):
        listed = self.made()
        stored(self.home / "index" / REGISTRY / ".cache", "ab", ["1.0.0", line("ab", "1.0.0", b"ab 1.0.0", yanked=True)])
        self.assertEqual(self.run_check(listed)[0], 3)

    def test_the_lock_file_of_the_fuzz_targets_counts_too(self):
        self.lock(PACKAGES[:1])
        self.assertNotIn("Abcd", self.made())
        self.lock(PACKAGES[1:], "fuzz/Cargo.lock")
        self.assertIn("Abcd-e-2.0.0.crate", self.made())

    def test_what_cannot_be_copied_or_compared_stops_the_run(self):
        listed = self.made()
        cases = {
            "no list": lambda crate, cache: (self.root / pc.LIST).unlink(),
            "another package file": lambda crate, cache: crate.write_bytes(b"x"),
            "no package file": lambda crate, cache: crate.unlink(),
            "another checksum in the index": lambda crate, cache: stored(cache, "ab", ["1.0.0", line("ab", "1.0.0", b"x")]),
            "no line for the version": lambda crate, cache: stored(cache, "ab", ["2.0.0", line("ab", "2.0.0", b"ab 1.0.0")]),
            "another source": lambda crate, cache: self.lock(source="git+https://example.com/x"),
            "no lock file": lambda crate, cache: (self.root / "Cargo.lock").unlink(),
        }
        for name, change in cases.items():
            with self.subTest(name):
                self.setUp()
                (self.root / pc.LIST).write_text(listed)
                change(self.home / "cache" / REGISTRY / "ab-1.0.0.crate", self.home / "index" / REGISTRY / ".cache")
                self.assertEqual(self.run_check(None)[0], 2)


if __name__ == "__main__":
    unittest.main()
