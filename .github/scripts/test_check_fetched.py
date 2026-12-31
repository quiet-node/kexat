"""Tests of check_fetched.py. Each case changes one thing in a repository and a folder of fetched packages that pass."""

import hashlib
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_allowlist as ca  # noqa: E402
import check_fetched as cf  # noqa: E402
import test_check_allowlist as lists  # noqa: E402

SCRIPT = Path(cf.__file__)
FETCHED = {f"{name}-{version}/Cargo.toml": f'[package]\nname = "{name}"\nversion = "{version}"\nlicense = "MIT"\n' for name, version in (("wasm-x", "0.1.0"), ("zeroize", "1.8.1"), ("libfuzzer-sys", "0.4.10"))}


MARKER = '{"v":1}'


def pack(files):
    """Return a published package that holds these files, given as pairs of a name and a text."""
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz") as archive:
        for name, text in files:
            entry = tarfile.TarInfo(name)
            entry.size = len(text.encode())
            archive.addfile(entry, io.BytesIO(text.encode()))
    return data.getvalue()


class Fetched(unittest.TestCase):
    def run_check(self, changes=None, fetched=None, call=None, crates=None):
        """Write the repository, the unpacked packages and their published files, with these changes, and return what `call` returns for the folders of the repository and of the unpacked packages.

        Each published file holds what its unpacked package holds, unless `crates` names it.
        """
        unpacked = {name: text for name, text in (FETCHED | (fetched or {})).items() if text is not None}
        published = {f"{package}.crate": pack([(name, text) for name, text in unpacked.items() if name.startswith(f"{package}/")]) for package in {name.split("/")[0] for name in FETCHED | unpacked}}
        marked = unpacked | {f"{name.removesuffix('.crate')}/.cargo-ok": MARKER for name in published}
        with tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as home:
            folder = Path(home, "registry/src/index-1")
            for top, files in ((Path(root), lists.GOOD | (changes or {})), (folder, marked), (Path(home, "registry/cache/index-1"), published | (crates or {}))):
                for name, content in files.items():
                    if content is not None:
                        (top / name).parent.mkdir(parents=True, exist_ok=True)
                        (top / name).write_bytes(content.encode() if isinstance(content, str) else content)
            return (call or cf.check)(Path(root), folder)

    def test_green(self):
        self.assertEqual(self.run_check(), [])

    def test_a_package_with_another_licence_name_or_version(self):
        """This holds for every outside package of both lockfiles: one that is built, one that never is, and one that only a test uses."""
        for manifest, text in FETCHED.items():
            for other in (text.replace("MIT", "GPL-3.0-only"), text.replace('license = "MIT"\n', ""), text.replace('version = "', 'version = "9'), text.replace('name = "', 'name = "x'), text.replace('"MIT"', '["MIT"]')):
                with self.subTest(other):
                    self.assertEqual(len(self.run_check(fetched={manifest: other})), 1)

    def test_a_package_without_a_row(self):
        manifest = '[package]\nname = "rare"\nversion = "0.2.0"\n'
        found = self.run_check({"Cargo.lock": lists.GOOD["Cargo.lock"] + lists.package("rare", "0.2.0")}, {"rare-0.2.0/Cargo.toml": manifest})
        self.assertEqual(found, ["rare 0.2.0: the fetched package does not declare the licence of third_party/ALLOWLIST.md"])

    def test_a_package_whose_unpacked_files_are_not_the_published_ones(self):
        """Among the cases: Cargo leaves out a published `.cargo-ok`, and macOS makes one file or folder of two names that differ in letter case only."""
        manifest = ("zeroize-1.8.1/Cargo.toml", FETCHED["zeroize-1.8.1/Cargo.toml"])
        source = ("zeroize-1.8.1/src/lib.rs", "a")
        cases = {
            "the same files": ([manifest, source], 0),
            "names with a leading dot": ([(f"./{name}", text) for name, text in (manifest, source)], 0),
            "a file less": ([manifest], 1),
            "a file more": ([manifest, source, ("zeroize-1.8.1/build.rs", "")], 1),
            "other content of the same length": ([manifest, (source[0], "b")], 1),
            "other content of another length": ([manifest, (source[0], "ab")], 1),
            "a marker in the root folder": ([manifest, source, ("zeroize-1.8.1/.cargo-ok", "x")], 1),
            "a marker below the root folder": ([manifest, source, ("zeroize-1.8.1/src/.cargo-ok", "")], 1),
            "a file in another letter case": ([manifest, ("zeroize-1.8.1/src/LIB.rs", "b"), source], 1),
            "a folder in another letter case": ([manifest, ("zeroize-1.8.1/SRC/lib.rs", "a")], 1),
            "one name twice": ([manifest, (source[0], "b"), source], 1),
            "a file outside the package": ([manifest, source, ("zeroize-1.8.1/../x", "")], 1),
        }
        for name, (files, faults) in cases.items():
            with self.subTest(name):
                found = self.run_check(fetched=dict([source]), crates={"zeroize-1.8.1.crate": pack(files)})
                self.assertEqual(found, ["zeroize 1.8.1: the unpacked files are not those of the published package"] * faults)

    def test_an_entry_that_is_not_a_file(self):
        """An entry for a folder passes, and a link does not."""
        name = "zeroize-1.8.1/Cargo.toml"
        for path, kind, faults in (("zeroize-1.8.1/src", tarfile.DIRTYPE, 0), ("zeroize-1.8.1/a", tarfile.SYMTYPE, 1), (name, tarfile.LNKTYPE, 1)):
            data = io.BytesIO()
            with tarfile.open(fileobj=data, mode="w:gz") as archive:
                file, other = tarfile.TarInfo(name), tarfile.TarInfo(path)
                file.size, other.type, other.linkname = len(FETCHED[name]), kind, name
                archive.addfile(file, io.BytesIO(FETCHED[name].encode()))
                archive.addfile(other)
            with self.subTest(path, kind=kind):
                self.assertEqual(len(self.run_check(crates={"zeroize-1.8.1.crate": data.getvalue()})), faults)

    def test_an_unpacked_folder_that_cannot_be_listed_stops_the_check(self):
        """Cargo takes the mode of a folder from the published file, so a package can hide a file from a listing."""
        def hidden(root, folder):
            (folder / "zeroize-1.8.1/src").chmod(0o311)
            return cf.check(root, folder)

        published = pack([("zeroize-1.8.1/Cargo.toml", FETCHED["zeroize-1.8.1/Cargo.toml"])])
        with self.assertRaises(PermissionError):
            self.run_check(fetched={"zeroize-1.8.1/src/lib.rs": "a"}, crates={"zeroize-1.8.1.crate": published}, call=hidden)

    def test_a_published_file_that_cannot_be_read_stops_the_check(self):
        good = pack([("zeroize-1.8.1/Cargo.toml", FETCHED["zeroize-1.8.1/Cargo.toml"])])
        for crate in (None, b"", b"garbage", good[:40], good[:20] + b"xxxx" + good[24:]):
            with self.subTest(crate), self.assertRaises((ca.CheckError, OSError)):
                self.run_check(crates={"zeroize-1.8.1.crate": crate})

    def test_what_cannot_be_read_stops_the_check(self):
        cases = (
            ({}, {"zeroize-1.8.1/Cargo.toml": None}),
            ({}, {"zeroize-1.8.1/Cargo.toml": "[package"}),
            ({}, {"zeroize-1.8.1/Cargo.toml": "package = 1"}),
            ({"Cargo.lock": None}, {}),
            ({"fuzz/Cargo.lock": None}, {}),
        )
        for changes, fetched in cases:
            with self.subTest(changes=changes, fetched=fetched), self.assertRaises(ca.CheckError):
                self.run_check(changes, fetched)
        self.assertEqual(len(self.run_check({"third_party/ALLOWLIST.md": "x"})), 1)

    def test_without_an_outside_package_the_folder_need_not_exist(self):
        own = "version = 4\n" + lists.OWN
        self.assertEqual(self.run_check({"Cargo.lock": own, "fuzz/Cargo.toml": None, "fuzz/Cargo.lock": None}, call=lambda root, folder: cf.check(root, folder / "registry/src/*")), [])

    def test_exit_codes(self):
        """The script passes, finds a package, and stops without a folder or with two."""
        def codes(root, folder):
            return [subprocess.run([sys.executable, "-I", str(SCRIPT), *more], cwd=root, capture_output=True, timeout=60).returncode for more in ([folder], [], [folder, folder])]

        self.assertEqual(self.run_check(call=codes), [0, 2, 2])
        self.assertEqual(self.run_check(fetched={"zeroize-1.8.1/Cargo.toml": FETCHED["zeroize-1.8.1/Cargo.toml"].replace("MIT", "X")}, call=codes), [1, 2, 2])


def index(name, **changes):
    """Return one dependency as a line of the crates.io index names it."""
    return {"name": name, "req": "=1.0.0", "features": [], "optional": False, "default_features": True, "target": None, "kind": "normal"} | changes


class Graph(unittest.TestCase):
    """Cargo itself makes the output here, from made-up packages in a local registry. Each case changes only the index line of `top`, not the package."""

    MANIFEST = """
[dependencies]
one = "=1.0.0"
two = "=1.0.0"
other = { package = "three-x", version = "=1.0.0" }
four = { version = "=1.0.0", optional = true }
[target."cfg(windows)".dependencies]
five = "=1.0.0"
[build-dependencies]
one = "=1.0.0"
[dev-dependencies]
nowhere = "1"
[features]
default = ["four"]
"""
    LINE = {"one": index("one"), "one, build": index("one", kind="build"), "two": index("two"), "three": index("other", package="three-x"), "four": index("four", optional=True), "five": index("five", target="cfg(windows)"), "dev": index("nowhere", kind="dev")}

    def metadata(self, changes):
        """Return the output of `cargo metadata` for a package that depends on `top`, whose index line has these changes."""
        names = ("five", "four", "one", "three-x", "top", "two")
        with tempfile.TemporaryDirectory() as folder:
            kept, own, home = (Path(folder, name) for name in ("kept", "own", "home"))
            lock = "version = 4\n"
            for name in names:
                text = f'[package]\nname = "{name}"\nversion = "1.0.0"\nedition = "2021"\n' + (self.MANIFEST if name == "top" else '[lib]\nname = "odd"\n' if name == "four" else "")
                crate = pack([(f"{name}-1.0.0/Cargo.toml", text), (f"{name}-1.0.0/src/lib.rs", "")])
                line = {"name": name, "vers": "1.0.0", "deps": [], "cksum": hashlib.sha256(crate).hexdigest(), "features": {}, "yanked": False}
                lock += f'\n[[package]]\nname = "{name}"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{line["cksum"]}"\n'
                if name == "top":
                    line |= {"deps": [dep for dep in (self.LINE | changes).values() if dep], "features": {"default": ["four"]}}
                    lock += "dependencies = [" + "".join(f' "{other}",' for other in names if other != name) + "]\n"
                place = kept / "index" / (f"3/{name[0]}" if len(name) == 3 else f"{name[:2]}/{name[2:4]}")
                place.mkdir(parents=True, exist_ok=True)
                (place / name).write_text(json.dumps(line) + "\n")
                (kept / f"{name}-1.0.0.crate").write_bytes(crate)
            (own / "src").mkdir(parents=True)
            (own / "src/lib.rs").touch()
            (own / "Cargo.toml").write_text('[package]\nname = "own"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\ntop = "=1.0.0"\n')
            (own / "Cargo.lock").write_text(lock.replace('\n[[package]]\nname = "three-x"', '\n[[package]]\nname = "own"\nversion = "0.1.0"\ndependencies = [ "top",]\n\n[[package]]\nname = "three-x"'))
            home.mkdir()
            (home / "config.toml").write_text(f'[source.crates-io]\nreplace-with = "kept"\n[source.kept]\nlocal-registry = "{kept}"\n')
            environment = os.environ | {"CARGO_HOME": str(home)}
            return subprocess.run(["cargo", "metadata", "--locked", "--offline", "--all-features", "--format-version", "1"], cwd=own, env=environment, check=True, capture_output=True, text=True, timeout=120).stdout

    def test_the_index_agrees_with_the_manifest(self):
        self.assertEqual(cf.check_graph(self.metadata({})), [])

    def test_the_index_names_other_dependencies(self):
        cases = {
            "another system": {"two": index("two", target="cfg(windows)")},
            "no system": {"five": index("five")},
            "another kind": {"two": index("two", kind="build")},
            "one of two kinds": {"one, build": None},
            "swapped names": {"one": index("two", package="one"), "one, build": index("two", package="one", kind="build"), "two": index("one", package="two")},
            "no other name": {"three": index("three-x")},
            "another system for an optional one": {"four": index("four", optional=True, target="cfg(windows)")},
        }
        for title, changes in cases.items():
            with self.subTest(title):
                self.assertEqual([line.split(":")[0] for line in cf.check_graph(self.metadata(changes))], ["top 1.0.0"])

    def test_two_versions_of_one_package(self):
        """The check compares names, not versions, so it refuses the package."""
        def package(name, version, dependencies=()):
            return {"id": f"{name}@{version}", "name": name, "version": version, "source": "registry", "targets": [{"name": name, "kind": ["lib"]}], "dependencies": list(dependencies)}
        named = [{"name": "one", "rename": name, "kind": None, "target": None, "optional": False} for name in ("a", "b")]
        deps = [{"name": name, "pkg": key, "dep_kinds": [{"kind": None, "target": None}]} for name, key in (("a", "one@1"), ("b", "one@2"))]
        output = {"packages": [package("top", "1", named), package("one", "1"), package("one", "2")], "resolve": {"nodes": [{"id": "top@1", "deps": deps}]}}
        self.assertEqual(len(cf.check_graph(json.dumps(output))), 1)

    def test_output_of_another_form_stops_the_check(self):
        for text in ("", "[]", "{}", '{"packages": [], "resolve": null}', '{"packages": [], "resolve": {"nodes": [{"id": "x"}]}}', '{"packages": [1], "resolve": {"nodes": []}}'):
            with self.subTest(text):
                result = subprocess.run([sys.executable, "-I", str(SCRIPT), "graph"], input=text, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, 2)


if __name__ == "__main__":
    unittest.main()
