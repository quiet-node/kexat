"""Tests of package_files.py: the files that a Cargo home holds are copied, compared with the list and turned into a local registry."""

import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_fetched as cf  # noqa: E402
import package_files as pf  # noqa: E402

PACKAGES = [("ab", "1.0.0"), ("cfg", "0.1.0"), ("sha1", "0.11.0"), ("two-of", "1.0.0"), ("two-of", "2.0.0+x")]
INDEX_PATHS = {"ab": "2/ab", "cfg": "3/c/cfg", "sha1": "sh/a1/sha1", "two-of": "tw/o-/two-of"}


class PackageFiles(unittest.TestCase):
    def setUp(self):
        place = tempfile.TemporaryDirectory()
        self.addCleanup(place.cleanup)
        self.root = Path(place.name, "checkout")
        self.source = Path(place.name, "home/registry/src/index-1")
        self.folder, self.registry = Path(place.name, "files"), Path(place.name, "again")
        cache = Path(place.name, "home/registry/cache/index-1")
        for made in (self.root / "third_party", self.source, cache):
            made.mkdir(parents=True)
        lock, self.lines = "version = 4\n", {}
        stored = {}
        for name, version in PACKAGES:
            crate = f"{name} {version}".encode()
            checksum = hashlib.sha256(crate).hexdigest()
            (cache / f"{name}-{version}.crate").write_bytes(crate)
            lock += f'[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{checksum}"\n'
            line = json.dumps({"name": name, "vers": version, "deps": [], "cksum": checksum, "features": {}, "yanked": False})
            self.lines[name, version] = line
            other = json.dumps({"name": name, "vers": "9.9.9", "deps": [], "cksum": "0", "features": {}, "yanked": False})
            stored.setdefault(name, ["etag: x", "9.9.9", other]).extend([version, line])
        for name, texts in stored.items():
            file = Path(place.name, "home/registry/index/index-1/.cache", INDEX_PATHS[name])
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(cf.INDEX_FORM + b"".join(text.encode() + b"\0" for text in texts))
        (self.root / "Cargo.lock").write_text(lock)
        self.cache = cache

    def run_script(self, *arguments):
        done = subprocess.run([sys.executable, "-I", "-B", pf.__file__, *map(str, arguments)], cwd=self.root, capture_output=True, text=True)
        self.assertEqual(done.stderr, "")
        return done.returncode, done.stdout

    def collected(self):
        """Collect the files with the list that fits them."""
        code, text = self.run_script("collect", self.source, self.folder)
        self.assertEqual(code, 1)
        (self.root / pf.LIST).write_text(text.split("package-files.txt:\n")[1].removesuffix("End of the list.\n"))

    def test_the_files_of_every_package_are_copied_listed_and_made_a_registry(self):
        self.collected()
        self.assertEqual(sorted(os.listdir(self.folder)), sorted(f"{name}-{version}.{kind}" for name, version in PACKAGES for kind in ("crate", "json")))
        again = self.folder.with_name("again-collected")
        self.assertEqual(self.run_script("collect", self.source, again), (0, "All 10 files of the outside packages are as listed.\n"))
        self.assertEqual(self.run_script("registry", self.folder, self.registry)[0], 0)
        for name, version in PACKAGES:
            self.assertEqual((self.registry / f"{name}-{version}.crate").read_bytes(), f"{name} {version}".encode())
            own = [self.lines[key] for key in PACKAGES if key[0] == name]
            self.assertEqual((self.registry / "index" / INDEX_PATHS[name]).read_text(), "".join(f"{line}\n" for line in own))

    def test_the_list_is_one_that_shasum_reads(self):
        self.collected()
        for line in (self.root / pf.LIST).read_text().splitlines():
            self.assertRegex(line, r"^[0-9a-f]{64}  [a-z0-9.+-]+\.(crate|json)$")

    def test_a_file_that_is_missing_changed_or_too_many_stops_the_rebuild(self):
        self.collected()
        for name in ("sha1-0.11.0.crate", "sha1-0.11.0.json"):
            kept = (self.folder / name).read_bytes()
            (self.folder / name).unlink()
            with self.subTest("missing", name=name):
                code, text = self.run_script("registry", self.folder, self.registry)
                self.assertEqual(code, 1)
                self.assertIn(f"{name}: it is missing", text)
            (self.folder / name).write_bytes(kept + b" ")
            with self.subTest("changed", name=name):
                code, text = self.run_script("registry", self.folder, self.registry)
                self.assertEqual(code, 1)
                self.assertIn(f"{name}: the list has another SHA-256", text)
            (self.folder / name).write_bytes(kept)
        (self.folder / "other-1.0.0.crate").write_bytes(b"x")
        code, text = self.run_script("registry", self.folder, self.registry)
        self.assertEqual(code, 1)
        self.assertIn("other-1.0.0.crate: no lockfile names this package", text)
        self.assertFalse(self.registry.exists())

    def test_a_list_that_leaves_a_file_out_or_names_one_twice_does_not_pass(self):
        self.collected()
        first, *rest = (self.root / pf.LIST).read_text().splitlines(keepends=True)
        for lines, code in ((rest, 1), ([first, first, *rest], 2), ([], 1)):
            with self.subTest(lines=len(lines)):
                (self.root / pf.LIST).write_text("".join(lines))
                self.assertEqual(self.run_script("registry", self.folder, self.registry)[0], code)
                self.assertFalse(self.registry.exists())

    def test_a_published_file_that_is_not_the_one_of_the_lockfile_or_is_not_there(self):
        crate = self.cache / "cfg-0.1.0.crate"
        crate.write_bytes(b"another")
        self.assertEqual(self.run_script("collect", self.source, self.folder)[0], 2)
        crate.unlink()
        self.assertEqual(self.run_script("collect", self.source, self.folder.with_name("second"))[0], 2)

    def test_wrong_use(self):
        for arguments in ((), ("collect", "a"), ("other", "a", "b")):
            with self.subTest(arguments):
                self.assertEqual(self.run_script(*arguments)[0], 2)


if __name__ == "__main__":
    unittest.main()
