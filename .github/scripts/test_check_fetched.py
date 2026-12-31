"""Tests of check_fetched.py. Each case changes one thing in a repository and a folder of fetched packages that pass."""

import contextlib
import gzip
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
import unittest.mock
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_allowlist as ca  # noqa: E402
import check_fetched as cf  # noqa: E402
import test_check_allowlist as lists  # noqa: E402

SCRIPT = Path(cf.__file__)
# The tests run in folders of their own, where the settings of this repository do not name the pinned Cargo.
TOOLCHAIN = re.search(r'^channel = "(.+)"$', (SCRIPT.parents[2] / "rust-toolchain.toml").read_text(encoding="utf-8"), re.M)[1]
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


def header(entry, at, field):
    """Return the header of an entry with this field at this place, and with the sum that fits."""
    changed = entry[:at] + field + entry[at + len(field) : 512]
    return changed[:148] + b"%06o\0 " % sum(changed[:148] + b" " * 8 + changed[156:]) + changed[156:]


def entry(name, content, kind=tarfile.REGTYPE):
    """Return one entry of a tar file: its header, its content and zeros up to the next one."""
    info = tarfile.TarInfo(name)
    info.size = len(content)
    return header(header(info.tobuf(tarfile.GNU_FORMAT), 156, kind), 124, b"%011o\0" % len(content)) + content + bytes(-len(content) % 512)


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

    def test_the_lockfiles_decide_which_packages_are_checked(self):
        """A package counts wherever a manifest of Kexat names it, also for tests or for one system only. One that no lockfile names need not be there."""
        rare, manifest = lists.package("rare", "0.2.0"), "rare-0.2.0/Cargo.toml"
        text = '[package]\nname = "rare"\nversion = "0.2.0"\nlicense = "MIT"\n'
        row = lists.GOOD["third_party/ALLOWLIST.md"].replace("| `zeroize` | 1.8.1 |", f"| `rare` | 0.2.0 | `{lists.SUM}` | no | x | MIT | none |\n| `zeroize` | 1.8.1 |")
        kexat = lists.GOOD["crates/kexat-types/Cargo.toml"]
        for section in ("dev-dependencies", "target.'cfg(unix)'.dependencies", "target.'cfg(fuzzing)'.dependencies"):
            for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
                changes = {"crates/kexat-types/Cargo.toml": f'{kexat}[{section}]\nrare = "=0.2.0"\n', lock: lists.GOOD[lock] + rare, "third_party/ALLOWLIST.md": row}
                with self.subTest(section, lock=lock):
                    self.assertEqual(self.run_check(changes, {manifest: text}), [])
                    self.assertEqual(len(self.run_check(changes, {manifest: text.replace("MIT", "GPL-3.0-only")})), 1)
                    with self.assertRaises(ca.CheckError):
                        self.run_check(changes)
        self.assertEqual(self.run_check({"third_party/ALLOWLIST.md": row}), [])

    def test_a_package_whose_unpacked_files_are_not_the_published_ones(self):
        """Among the cases: Cargo leaves out a published `.cargo-ok`, and macOS makes one file or folder of two names that differ in letter case only."""
        manifest = ("zeroize-1.8.1/Cargo.toml", FETCHED["zeroize-1.8.1/Cargo.toml"])
        source = ("zeroize-1.8.1/src/lib.rs", "a")
        cases = {
            "the same files": ([manifest, source], 0),
            "a file less": ([manifest], 1),
            "a file more": ([manifest, source, ("zeroize-1.8.1/build.rs", "")], 1),
            "other content of the same length": ([manifest, (source[0], "b")], 1),
            "other content of another length": ([manifest, (source[0], "ab")], 1),
            "a marker in the root folder": ([manifest, source, ("zeroize-1.8.1/.cargo-ok", "x")], 1),
            "a marker below the root folder": ([manifest, source, ("zeroize-1.8.1/src/.cargo-ok", "")], 1),
            "a file in another letter case": ([manifest, ("zeroize-1.8.1/src/LIB.rs", "b"), source], 1),
            "a folder in another letter case": ([manifest, ("zeroize-1.8.1/SRC/lib.rs", "a")], 1),
        }
        for name, (files, faults) in cases.items():
            with self.subTest(name):
                found = self.run_check(fetched=dict([source]), crates={"zeroize-1.8.1.crate": pack(files)})
                self.assertEqual(found, ["zeroize 1.8.1: the unpacked files are not those of the published package"] * faults)

    def test_a_link_in_the_unpacked_folder(self):
        """A link to a folder is not followed by the check, but a compiler follows it."""
        name = "zeroize-1.8.1/Cargo.toml"
        crate = pack([(name, FETCHED[name])])
        with tempfile.TemporaryDirectory() as top:
            Path(top, "package.crate").write_bytes(crate)
            folder = Path(top, "zeroize-1.8.1")
            folder.mkdir()
            (folder / ".cargo-ok").touch()
            Path(top, "same").write_text(FETCHED[name], encoding="utf-8")
            file, link = folder / "Cargo.toml", folder / "src"
            file.write_text(FETCHED[name], encoding="utf-8")
            self.assertFalse(cf.differs(Path(top, "package.crate"), folder))
            for target in ("..", "../same", "../nothing"):
                with self.subTest(target):
                    link.symlink_to(target)
                    self.assertTrue(cf.differs(Path(top, "package.crate"), folder))
                    link.unlink()
            for path in (file, folder / ".cargo-ok", folder):
                with self.subTest(path.name):
                    path.rename(Path(top, "moved"))
                    path.symlink_to(Path(top, "moved"))
                    self.assertTrue(cf.differs(Path(top, "package.crate"), folder))
                    path.unlink()
                    Path(top, "moved").rename(path)
            self.assertFalse(cf.differs(Path(top, "package.crate"), folder))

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
        archive = gzip.decompress(good)
        damaged = (
            *(None, b"", b"garbage", good[:40], good[:20] + b"xxxx" + good[24:]),
            # The rest are damaged or go on after the last entry, where a reader of the entries alone sees nothing wrong.
            *(good[:-1], good[:-8], good[:-8] + bytes(8), good + b"garbage", good + gzip.compress(b"more"), good + gzip.compress(b""), good + bytes(8)),
            *(gzip.compress(archive + b"more"), gzip.compress(archive[:-1] + b"x"), gzip.compress(archive[:1024] + b"x" * 512)),
        )
        for crate in damaged:
            with self.subTest(crate), self.assertRaises(OSError if crate is None else ca.CheckError):
                self.run_check(crates={"zeroize-1.8.1.crate": crate})

    def test_only_entries_as_cargo_writes_them_are_read(self):
        """Each other kind of entry or header stops the check, also when the unpacked folder looks right."""
        name, text = "zeroize-1.8.1/a", b"made up"
        file, end, long = entry(name, text), bytes(1024), f"zeroize-1.8.1/{'long/' * 25}a"
        long_name = entry("././@LongLink", long.encode() + b"\0", tarfile.GNUTYPE_LONGNAME)
        for archive, path in ((file + end, name), (long_name + entry(long[:100], text) + end, long)):
            self.assertFalse(self.differs(archive, path, text))
        other = entry("zeroize-1.8.1/b", b"")
        names = ("zeroize-1.8.1/a/", "zeroize-1.8.1/a/.", "zeroize-1.8.1//a", "./zeroize-1.8.1/a", "zeroize-1.8.1/b/../a", "/zeroize-1.8.1/a", "//zeroize-1.8.1/a")
        refused = {
            **{f"the name {odd}, {magic}": header(entry(odd, text), 257, magic) + text.ljust(512, b"\0") for odd in names for magic in (tarfile.GNU_MAGIC, tarfile.POSIX_MAGIC)},
            "a long name that ends in a slash": entry("././@LongLink", name.encode() + b"/\0", tarfile.GNUTYPE_LONGNAME) + file,
            "a very long name": entry("././@LongLink", b"zeroize-1.8.1" + b"/" * 1024 + b"a\0", tarfile.GNUTYPE_LONGNAME) + file,
            "a header of an unknown form": header(file, 257, b"unknown\0") + file[512:],
            **{f"type {kind}": file + entry("zeroize-1.8.1/b", b"", kind) for kind in (b"\0", b"1", b"2", b"3", b"4", b"5", b"6", b"7", b"D", b"K", b"M", b"S", b"V", b"X", b"Z", b"g", b"x")},
            "a folder with a size": file + entry("zeroize-1.8.1/b", b"x" * 1024, tarfile.DIRTYPE),
            "a size of its own for the next file": file + entry("x", b"12 size=1024\n", tarfile.XHDTYPE) + entry(name, b"") + b"x" * 1024,
            "a long name without a file": file + long_name,
            "two long names": long_name + long_name + file,
            "a long name without its end": entry("././@LongLink", name.encode(), tarfile.GNUTYPE_LONGNAME) + file,
            "text after the end of a long name": entry("././@LongLink", name.encode() + b"\0more", tarfile.GNUTYPE_LONGNAME) + file,
            "an empty long name": entry("././@LongLink", b"\0", tarfile.GNUTYPE_LONGNAME) + file,
            "a long name that is no text": entry("././@LongLink", b"\xff\0", tarfile.GNUTYPE_LONGNAME) + file,
            "one name twice": file + file,
            "data between two files": file[:-1] + b"x" + other,
            "a checksum with a sign": file[:148] + b"+" + file[149:154] + b"\0 " + file[156:],
            **{f"the number at byte {at} in binary": header(file, at, b"\x80" + bytes(size - 1)) + file[512:] for at, size in ((100, 8), (108, 8), (116, 8), (136, 12))},
            "a size with a sign": header(file, 124, b"+0000000007\0") + file[512:],
            "a size in binary": header(file, 124, b"\x80" + bytes(10) + b"\x07") + file[512:],
            "a negative size": file + header(other, 124, b"\xff" * 11 + b"\0"),
            "a second part of the name": header(file, 345, b"more") + file[512:],
            "a damaged header": file + b"x" + other[1:],
            "an end mark before the last file": file + bytes(512) + other,
        }
        for reason, archive in refused.items():
            with self.subTest(reason), self.assertRaises(ca.CheckError):
                self.differs(archive + end, name, text)
        for reason, archive in {"no end mark": file, "a cut header": file + other[:100], "a cut file": file[:515], "nothing": b""}.items():
            with self.subTest(reason), self.assertRaises(ca.CheckError):
                self.differs(archive, name, text)
        with unittest.mock.patch.object(cf, "LARGEST_PACKAGE", len(file + end) - 1), self.assertRaises(ca.CheckError):
            self.differs(file + end, name, text)

    def differs(self, archive, name, content):
        """Return what the check says of a package with this archive and of an unpacked folder that holds this one file."""
        with tempfile.TemporaryDirectory() as top:
            file = Path(top, name)
            file.parent.mkdir(parents=True)
            file.write_bytes(content)
            Path(top, "zeroize-1.8.1/.cargo-ok").touch()
            Path(top, "package.crate").write_bytes(gzip.compress(archive))
            return cf.differs(Path(top, "package.crate"), Path(top, "zeroize-1.8.1"))

    def test_what_cannot_be_read_stops_the_check(self):
        cases = (
            *(({}, {manifest: None}) for manifest in FETCHED),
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

    def test_a_wrong_folder_is_no_fault_of_a_package(self):
        """`graph` alone is a call without its folder, also where the other check would pass. A folder that is not in a Cargo home stops the check when a lockfile names an outside package."""
        def result(root, folder):
            shutil.copytree(folder, root / "a")
            done = [subprocess.run([sys.executable, "-I", str(SCRIPT), word], cwd=root, capture_output=True, text=True, timeout=60) for word in ("graph", "a")]
            return [(run.returncode, run.stderr) for run in done]

        own = {"Cargo.lock": "version = 4\n" + lists.OWN, "fuzz/Cargo.toml": None, "fuzz/Cargo.lock": None}
        self.assertEqual(self.run_check(own, call=result), [(2, ""), (0, "")])
        self.assertEqual(self.run_check(call=result), [(2, ""), (2, "")])


def index(name, **changes):
    """Return one dependency as a line of the crates.io index names it."""
    return {"name": name, "req": "=1.0.0", "features": [], "optional": False, "default_features": True, "target": None, "kind": "normal"} | changes


# The folder of a Cargo home that holds what comes from crates.io. Its name depends on nothing but the address.
REGISTRY = "index.crates.io-1949cf8c6b5b557f"
MANIFEST = """
[dependencies]
one = "=1.0.0"
two = { version = "=1.0.0", features = ["wipe"] }
other = { package = "three-x", version = "=1.0.0" }
four = { version = "=1.0.0", optional = true }
seven = { version = "=1.0.0", optional = true }
eight = { version = "=1.0.0", optional = true }
[target."cfg(windows)".dependencies]
five = "=1.0.0"
[build-dependencies]
one = "=1.0.0"
four = "=1.0.0"
seven = "=1.0.0"
[dev-dependencies]
nowhere = "1"
one = { version = "=1.0.0", features = ["wipe"] }
[features]
plain = ["four"]
default = ["four", "eight?/std"]
more = ["dep:eight"]
"""
FEATURES = {"plain": ["four"], "default": ["four", "eight?/std"], "more": ["dep:eight"]}
DEPENDENCIES = {"one": index("one"), "one, build": index("one", kind="build"), "one, dev": index("one", kind="dev", features=["wipe"]), "two": index("two", features=["wipe"]), "three": index("other", package="three-x"), "four": index("four", optional=True), "four, build": index("four", kind="build"), "seven": index("seven", optional=True), "seven, build": index("seven", kind="build"), "eight": index("eight", optional=True), "five": index("five", target="cfg(windows)"), "nowhere": index("nowhere", kind="dev", req="^1")}


def stored(place, name, texts):
    """Write the file in which a Cargo home keeps the lines of one package: a version and its line by turns."""
    low = name.lower()
    file = place / (str(len(low)) if len(low) < 3 else f"3/{low[0]}" if len(low) == 3 else f"{low[:2]}/{low[2:4]}") / low
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(cf.INDEX_FORM + b"".join(text.encode() + b"\0" for text in ("etag: x", *texts)))


def cargo_home(root, home, top="top", dependencies={}, features=FEATURES, line={}, manifest=None):
    """Write a repository whose one package depends on `top`, a made-up package from crates.io, and a Cargo home that holds what a fetch leaves there. Return the folder for the unpacked packages, which Cargo fills when it starts.

    The line of the index for `top` has these changes, its manifest does not. `manifest` stands for the tables of its manifest.
    """
    registry = home / "registry"
    kept = registry / "cache" / REGISTRY
    kept.mkdir(parents=True)
    for name in ("eight", "five", "four", "one", "seven", "three-x", top, "two"):
        text = f'[package]\nname = "{name}"\nversion = "1.0.0"\nedition = "2021"\nlicense = "MIT"\n' + ((manifest or MANIFEST) if name == top else '[features]\nstd = []\nwipe = []\nbase = []\ndefault = ["base"]\n') + ('[lib]\nname = "odd"\n' if name == "four" else "")
        crate = pack([(f"{name}-1.0.0/Cargo.toml", text), (f"{name}-1.0.0/src/lib.rs", "")])
        (kept / f"{name}-1.0.0.crate").write_bytes(crate)
        said = {"name": name, "vers": "1.0.0", "deps": [], "cksum": hashlib.sha256(crate).hexdigest(), "features": {"std": [], "wipe": [], "base": [], "default": ["base"]}, "yanked": False}
        if name == top:
            said |= {"deps": [dependency for dependency in (DEPENDENCIES | dependencies).values() if dependency], "features": {"plain": features["plain"]}, "features2": {name: values for name, values in features.items() if name != "plain"}, "v": 2} | line
        stored(registry / "index" / REGISTRY / ".cache", name, [said["vers"], json.dumps(said)])
    (registry / "index" / REGISTRY / "config.json").write_text('{"dl": "https://static.crates.io/crates", "api": "https://crates.io"}')
    (root / "crates/kexat-own/src").mkdir(parents=True)
    (root / "crates/kexat-own/src/lib.rs").touch()
    (root / "crates/kexat-own/Cargo.toml").write_text(f'[package]\nname = "kexat-own"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\n{top} = "=1.0.0"\n')
    (root / "Cargo.toml").write_text('[workspace]\nresolver = "3"\nmembers = ["crates/kexat-own"]\n')
    return registry / "src" / REGISTRY


class Graph(unittest.TestCase):
    """The dependencies and features that Cargo gives a package, against those of its manifest."""

    def graph(self, then=None, output=json.dumps, **changes):
        """Return what the check says after Cargo itself read a home with these changes. `then` changes files between the two, and `output` the output of Cargo. Cargo writes the lockfile here, so that it agrees with a changed line."""
        with tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as home:
            root, home = Path(root), Path(home)
            fetched = cargo_home(root, home, **changes)
            text = subprocess.run(["cargo", "metadata", "--offline", "--all-features", "--format-version", "1"], cwd=root, env=os.environ | {"CARGO_HOME": str(home), "RUSTUP_TOOLCHAIN": TOOLCHAIN}, check=True, capture_output=True, text=True, timeout=120).stdout
            if then:
                then(root, home / "registry/index" / REGISTRY / ".cache")
            return cf.check_graph(output(json.loads(text)), fetched)

    def refused(self, cases):
        """Check that each changed line gives a fault of the package `top`."""
        for title, changes in cases.items():
            with self.subTest(title):
                self.assertIn("top 1.0.0: the line of the crates.io index differs from the manifest of the package", self.graph(**changes))

    def test_the_line_agrees_with_the_manifest(self):
        self.assertEqual(self.graph(), [])
        self.assertEqual(self.graph(line={"pubtime": "2026-01-01T00:00:00Z", "links": "x", "rust_version": "1.50"}), [])

    def test_a_dependency_without_its_default_features_passes(self):
        manifest = MANIFEST.replace("two = { ", "two = { default-features = false, ")
        self.assertEqual(self.graph(manifest=manifest, dependencies={"two": index("two", features=["wipe"], default_features=False)}), [])

    def test_the_index_holds_a_name_in_small_letters_and_by_its_length(self):
        for name in ("a", "cc", "TopX"):
            with self.subTest(name):
                self.assertEqual(self.graph(top=name), [])

    def test_the_order_of_features_means_nothing(self):
        for one, other in (("std", "wipe"), ("wipe", "std")):
            with self.subTest(one):
                manifest = MANIFEST.replace('two = { version = "=1.0.0", features = ["wipe"] }', f'two = {{ version = "=1.0.0", features = ["{one}", "{other}"] }}')
                line = {"dependencies": {"two": index("two", features=[other, one])}, "features": FEATURES | {"default": FEATURES["default"][::-1]}}
                self.assertEqual(self.graph(manifest=manifest, **line), [])

    def test_a_package_yanked_after_the_lockfile_was_written_passes(self):
        def step(root, kept):
            file = kept / "3/t/top"
            file.write_bytes(file.read_bytes().replace(b'"yanked": false', b'"yanked": true'))

        self.assertEqual(self.graph(then=step), [])

    def test_the_line_names_other_dependencies(self):
        self.refused({title: {"dependencies": changes} for title, changes in {
            "another system": {"two": index("two", features=["wipe"], target="cfg(windows)")},
            "no system": {"five": index("five")},
            "another kind": {"two": index("two", features=["wipe"], kind="build")},
            "one of two kinds": {"one, build": None},
            "swapped names": {"one": index("two", package="one"), "one, build": index("two", package="one", kind="build"), "one, dev": None, "two": index("one", package="two", features=["wipe"])},
            "no other name": {"three": index("three-x")},
            "another system for an optional one": {"four": index("four", optional=True, target="cfg(windows)")},
            "another name for the library": {"four": index("four", package="four", optional=True), "four, build": index("four", package="four", kind="build")},
            "optional, where that changes no feature": {"four, build": index("four", kind="build", optional=True)},
            "one that the manifest does not have": {"new": index("new", package="two", optional=True)},
            "another version": {"one": index("one", req="^1")},
            "optional": {"two": index("two", features=["wipe"], optional=True)},
            "no longer optional": {"seven": index("seven")},
            "one for tests as one for the build": {"nowhere": index("one", package="one", kind="build", req="^1")},
            "none for tests": {"nowhere": None},
        }.items()})

    def test_each_compared_field_of_a_dependency(self):
        """Here the manifest side of `other`, which is `three-x`, has another value in one field. Cargo refuses some of these changes in a line of the index, so they stand on this side."""
        for change in ({"name": "two"}, {"rename": "x"}, {"rename": None}, {"kind": "build"}, {"target": "cfg(unix)"}, {"req": "^1"}, {"optional": True}, {"uses_default_features": False}, {"features": ["std"]}):
            def output(metadata, change=change):
                top = next(package for package in metadata["packages"] if package["name"] == "top")
                next(dependency for dependency in top["dependencies"] if dependency["name"] == "three-x").update(change)
                return json.dumps(metadata)

            with self.subTest(change):
                self.refused({"": {"output": output}})

    def test_the_line_changes_the_features_of_a_dependency(self):
        self.refused({title: {"dependencies": changes} for title, changes in {
            "one less": {"two": index("two")},
            "one more": {"five": index("five", target="cfg(windows)", features=["wipe"])},
            "one more, which only the tests of the package need": {"one": index("one", features=["wipe"])},
            "without the default features": {"two": index("two", features=["wipe"], default_features=False)},
        }.items()})

    def test_the_line_changes_the_features_of_the_package(self):
        """Each case switches something on or off without a change of a dependency, in all the spellings that Cargo knows."""
        default = FEATURES["default"]
        self.refused({title: {"features": FEATURES | changes} for title, changes in {
            "one that is on brings a dependency": {"default": [*default, "seven"]},
            "the same, by the name of the dependency alone": {"default": [*default, "dep:seven"]},
            "the same, by a feature of the dependency": {"default": [*default, "seven/std"]},
            "through a new feature": {"default": [*default, "new"], "new": ["dep:seven"]},
            "a feature of a dependency": {"default": [*default, "two/std"]},
            "a feature of a dependency that is there for another reason": {"default": [*default, "four?/wipe"]},
            "one that brings less": {"default": ["eight?/std"]},
            "one that brings less, in the weak form": {"default": ["four"]},
            "one of the older table": {"plain": []},
        }.items()})

    def test_the_manifest_takes_a_dependency_from_elsewhere(self):
        """The line of the index says nothing about it. Cargo builds what the line says, and a reader of the manifest sees something else."""
        fault = ["top 1.0.0: the manifest takes a dependency from elsewhere than crates.io, or in a form that this check does not know"]
        for place in ('registry-index = "https://example.com/index"', 'path = "../elsewhere"', 'git = "https://example.com/x"', "public = true", "default_features = true"):
            with self.subTest(place):
                self.assertEqual(self.graph(manifest=MANIFEST.replace("two = { ", f"two = {{ {place}, ")), fault)
        for title in ('[target."cfg(windows)".dependencies]', "[build-dependencies]", "[dev-dependencies]"):
            with self.subTest(title):
                table = MANIFEST.replace(f"{title}\n", f'{title}\nnew = {{ path = "../elsewhere", version = "=1.0.0" }}\n')
                self.assertIn(fault[0], self.graph(manifest=table))
        for title in ("[build_dependencies]", "[dev_dependencies]", '[target."cfg(windows)".build_dependencies]'):
            with self.subTest(title):
                self.assertIn(fault[0], self.graph(manifest=f'{MANIFEST}{title}\none = "9"\n'))

    def test_cargo_gives_a_package_other_dependencies(self):
        """The line and the manifest agree, and the output of Cargo has these changes in the node of the package."""
        def use(name, kind=None, target=None):
            return {"pkg": f"registry+https://github.com/rust-lang/crates.io-index#{name}@1.0.0", "dep_kinds": [{"kind": kind, "target": target}]}

        for title, function in {
            "one less": lambda deps: [dep for dep in deps if "#two@" not in dep["pkg"]],
            "one more": lambda deps: [*deps, use("top")],
            "one of another kind": lambda deps: [dep if "#two@" not in dep["pkg"] else use("two", kind="build") for dep in deps],
            "one for another system": lambda deps: [dep if "#two@" not in dep["pkg"] else use("two", target="cfg(windows)") for dep in deps],
            "one twice": lambda deps: [*deps, deps[0]],
            "one for tests": lambda deps: [dep if "#one@" not in dep["pkg"] else dep | {"dep_kinds": [*dep["dep_kinds"], {"kind": "dev", "target": None}]} for dep in deps],
        }.items():
            def output(metadata, function=function):
                node = next(node for node in metadata["resolve"]["nodes"] if node["id"].endswith("#top@1.0.0"))
                node["deps"] = function(node["deps"])
                return json.dumps(metadata)

            with self.subTest(title):
                self.assertEqual(self.graph(output=output), ["top 1.0.0: Cargo gives this package other dependencies than its manifest names, or two versions of one package"])

    def test_each_outside_package_of_the_lockfile_is_compared(self):
        def without(name):
            """Return a step that takes the nodes of these packages out of the output of Cargo."""
            def output(metadata):
                nodes = metadata["resolve"]["nodes"]
                metadata["resolve"]["nodes"] = [node for node in nodes if name not in node["id"]]
                self.assertNotEqual(metadata["resolve"]["nodes"], nodes)
                return json.dumps(metadata)
            return output

        def elsewhere(metadata):
            next(package for package in metadata["packages"] if package["name"] == "top")["source"] = "git+https://example.com/top"
            return json.dumps(metadata)

        for title, output in {"one less": without("two@"), "none": without(""), "one from elsewhere": elsewhere}.items():
            with self.subTest(title), self.assertRaises(ca.CheckError):
                self.graph(output=output)

    def test_a_stored_index_of_another_form_stops_the_check(self):
        def change(function):
            """Return a step that gives the stored texts of `top` to the function and writes what it returns."""
            def step(root, kept):
                file = kept / "3/t/top"
                _, version, line, _ = file.read_bytes()[len(cf.INDEX_FORM):].split(b"\0")
                content = function(version.decode(), json.loads(line))
                stored(kept, "top", content) if isinstance(content, list) else file.write_bytes(content)
            return step

        def whole(version, line):
            return cf.INDEX_FORM + b"etag: x\0" + version.encode() + b"\0" + json.dumps(line).encode()

        def dependency(version, line, **more):
            return [version, json.dumps(line | {"deps": [line["deps"][0] | more, *line["deps"][1:]]})]

        cases = {
            "another number at the start": lambda version, line: b"\4" + whole(version, line)[1:] + b"\0",
            "no zero byte at the end": whole,
            "more after the end": lambda version, line: whole(version, line) + b"\0x",
            "a version without a line": lambda version, line: [version, json.dumps(line), "2.0.0"],
            "empty": lambda version, line: b"",
            "no line": lambda version, line: [],
            "a line of another version only": lambda version, line: ["2.0.0", json.dumps(line | {"vers": "2.0.0"})],
            "another version before the line": lambda version, line: ["2.0.0", json.dumps(line)],
            "one version twice": lambda version, line: [version, json.dumps(line)] * 2,
            "another name": lambda version, line: [version, json.dumps(line | {"name": "Top"})],
            "an unknown key": lambda version, line: [version, json.dumps(line | {"new": 1})],
            "an unknown key of a dependency": lambda version, line: dependency(version, line, artifact=["bin"]),
            "a dependency from elsewhere": lambda version, line: dependency(version, line, registry="https://example.com"),
            "a key twice": lambda version, line: [version, json.dumps(line)[:-1] + ', "yanked": true}'],
            "one feature in both tables": lambda version, line: [version, json.dumps(line | {"features2": line["features2"] | {"plain": ["dep:seven"]}})],
            "another checksum": lambda version, line: [version, json.dumps(line | {"cksum": "0" * 64})],
            "no checksum": lambda version, line: [version, json.dumps({key: value for key, value in line.items() if key != "cksum"})],
            "a public dependency": lambda version, line: dependency(version, line, public=True),
            "another table for the target of a program": lambda version, line: dependency(version, line, bindep_target="target"),
            "a dependency that is also a program": lambda version, line: dependency(version, line, lib=True),
            "deep nesting": lambda version, line: [version, json.dumps(line), "0.9.0", "[" * 200_000],
            "features of another kind": lambda version, line: [version, json.dumps(line | {"features": []})],
            "no JSON": lambda version, line: [version, "{"],
            "JSON of another kind": lambda version, line: [version, "[]"],
        }
        for title, function in cases.items():
            with self.subTest(title), self.assertRaises((ca.CheckError, ValueError)):
                self.graph(then=change(function))
        with self.assertRaises(OSError):
            self.graph(then=lambda root, kept: (kept / "3/t/top").unlink())

    def test_a_package_that_no_lockfile_names_with_this_checksum_stops_the_check(self):
        def step(root, kept):
            lock = root / "Cargo.lock"
            lock.write_text(lock.read_text().replace('checksum = "', 'checksum = "0'))

        with self.assertRaises(ca.CheckError):
            self.graph(then=step)

    def test_two_versions_of_one_package(self):
        """The check compares names, not versions, so it refuses the package. The output of Cargo is made up here, and the line agrees with the manifest."""
        def package(name, version, dependencies=()):
            return {"id": f"{name}@{version}", "name": name, "version": version, "source": ca.CRATES_IO, "dependencies": list(dependencies), "features": {}}

        named = [{"name": "one", "rename": name, "kind": None, "target": None, "req": "*", "optional": False, "features": [], "uses_default_features": True} for name in ("a", "b")]
        deps = [{"name": name, "pkg": key, "dep_kinds": [{"kind": None, "target": None}]} for name, key in (("a", "one@1"), ("b", "one@2"))]
        output = {"packages": [package("top", "1", named), package("one", "1"), package("one", "2")], "resolve": {"nodes": [{"id": "top@1", "features": [], "deps": deps}]}}
        line = {"name": "top", "vers": "1", "cksum": lists.SUM, "features": {}, "deps": [index(name, package="one", req="*") for name in ("a", "b")]}
        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            (root / "Cargo.lock").write_text(lists.package("top", "1"))
            output["workspace_root"] = str(root)
            (root / "src" / REGISTRY / "top-1").mkdir(parents=True)
            (root / "src" / REGISTRY / "top-1/Cargo.toml").touch()
            stored(root / "index" / REGISTRY / ".cache", "top", ["1", json.dumps(line)])
            self.assertEqual(cf.check_graph(json.dumps(output), root / "src" / REGISTRY), ["top 1: Cargo gives this package other dependencies than its manifest names, or two versions of one package"])

    def test_output_of_another_form_stops_the_check(self):
        with tempfile.TemporaryDirectory() as root:
            Path(root, "Cargo.lock").write_text("version = 4\n")
            empty = {"packages": [], "resolve": {"nodes": []}, "workspace_root": root}

            def code(text, *more):
                return subprocess.run([sys.executable, "-I", str(SCRIPT), *more], cwd=root, input=text, capture_output=True, text=True, timeout=60).returncode

            self.assertEqual(code(json.dumps(empty), "graph", "home/registry/src/*"), 0)
            for text in ("", "[]", "{}", "[" * 200_000, *(json.dumps(empty | change) for change in ({"resolve": None}, {"resolve": {"nodes": [{"id": "x"}]}}, {"packages": [1]}, {"workspace_root": None}, {"workspace_root": f"{root}/none"}))):
                with self.subTest(text[:80]):
                    self.assertEqual(code(text, "graph", "home/registry/src/*"), 2)
            for more in (["graph"], ["graph", "a", "b"], ["a", "graph"], ["other", "a"]):
                with self.subTest(more):
                    self.assertEqual(code(json.dumps(empty), *more), 2)

    def test_a_folder_without_the_index_stops_the_check(self):
        with tempfile.TemporaryDirectory() as root:
            Path(root, "Cargo.lock").write_text("version = 4\n")
            top = {"id": "top", "name": "top", "version": "1.0.0", "source": ca.CRATES_IO}
            output = json.dumps({"packages": [top], "resolve": {"nodes": [{"id": "top"}]}, "workspace_root": root})
            for folder in ("a", ".", "", "/", "home/registry/src/*"):
                with self.subTest(folder):
                    self.assertEqual(subprocess.run([sys.executable, "-I", str(SCRIPT), "graph", folder], cwd=root, input=output, capture_output=True, text=True, timeout=60).returncode, 2)

    def test_no_text_of_a_package_is_a_command_for_the_runner(self):
        for answer in ({"return_value": ["##[x"]}, {"side_effect": ca.CheckError("##[x")}):
            with self.subTest(answer), mock.patch.object(cf, "check", **answer), mock.patch.object(sys, "argv", ["", "a"]), contextlib.redirect_stdout(io.StringIO()) as printed:
                self.assertNotEqual(cf.main(), 0)
                self.assertNotIn("##[", printed.getvalue())


if __name__ == "__main__":
    unittest.main()
