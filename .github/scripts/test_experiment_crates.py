"""Tests for experiment_crates.py: tables of cases with made-up files, and one with the file of entries of this repository. A case that raises CheckError is compared with its exact reason."""

import contextlib
import io
import os
import re
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import experiment_crates as ec  # noqa: E402

FOLDER, TARGET = "experiments/F2-S-6", "x86_64-unknown-linux-gnu"
AWS = "82ec955e13eec806cd038e664fd67b891ed5df90d973b525ce6b61464f0e2563"  # aws-lc-sys 0.48.0 and ring 0.17.14, as ADR 0044 records them.
RING = "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7"
ENTRY = """[[admitted]]
lock = "experiments/F2-S-6/Cargo.lock"
lock_sha256 = "{lock}"
record = "experiments/F2-S-6/READING.md"
record_sha256 = "{record}"
"""
LOCK = f"""version = 4
[[package]]
name = "aws-lc-sys"
version = "0.48.0"
source = "{ec.CRATES_IO}"
checksum = "{AWS}"
[[package]]
name = "exchange"
version = "0.0.0"
[[package]]
name = "r-efi"
version = "6.0.0"
source = "{ec.CRATES_IO}"
checksum = "{"2" * 64}"
[[package]]
name = "ring"
version = "0.17.14"
source = "{ec.CRATES_IO}"
checksum = "{RING}"
"""
RECORD = f"""```toml
[packages]
"aws-lc-sys 0.48.0" = "{AWS}"
"r-efi 6.0.0" = "{"2" * 64}"
"ring 0.17.14" = "{RING}"

[object_files]
"ring-0.17.14/example-nasm.o" = "{"4" * 64}"

[placeholders]
home = "the folder that HOME names on the runner"
temp = "a new and empty folder for each build, in the folder that RUNNER_TEMP names on the runner"

[target.{TARGET}]
configuration = {{}}
libraries = ["libc.so.6"]

[target.{TARGET}.environment]
PATH = "{{home}}/.cargo/bin:/usr/bin:/bin"
HOME = "{{home}}"
CARGO_HOME = "{{temp}}/cargo-home"
CARGO_TARGET_DIR = "{{temp}}/target"
RUSTUP_TOOLCHAIN = "1.100.1"
AWS_LC_SYS_USE_SYSTEM_x86_64_unknown_linux_gnu = "0"
CC_ENABLE_DEBUG_OUTPUT = "1"

[[build]]
target = "{TARGET}"
fetch = "cargo fetch --manifest-path {FOLDER}/Cargo.toml --locked --target {TARGET}"
build = "cargo build --manifest-path {FOLDER}/Cargo.toml --workspace --locked --offline --target {TARGET} --message-format=json --features exchange/tls"
test = "cargo test --manifest-path {FOLDER}/Cargo.toml --workspace --locked --offline --target {TARGET} --message-format=json --features exchange/tls"
compiled = ["aws-lc-sys 0.48.0"]
fetched = ["ring 0.17.14"]
not_fetched = ["r-efi 6.0.0"]
```
"""
END = '["r-efi 6.0.0"]\n```\n'
RUSTLS = 'rustls = { version = "=0.23.49", default-features = false, features = ["std", "tls12", "aws_lc_rs"] }\n'
MANIFEST = '[workspace]\nmembers = ["crates/*"]\n[workspace.dependencies]\n' + RUSTLS
MEMBER = '[features]\ntls = ["dep:rustls", "rustls/std"]\n[dependencies]\nrustls = { workspace = true, optional = true }\nserde = { version = "1", features = ["derive"] }\n'


def swap(text, old, new):
    """Return the text with its one occurrence of old replaced; a case that would change nothing or two places is a broken test."""
    assert text.count(old) == 1, old
    return text.replace(old, new)


class Cases(unittest.TestCase):
    def refused(self, reason, function, *arguments):
        with self.assertRaises(ec.CheckError) as caught:
            function(*arguments)
        self.assertEqual(str(caught.exception), reason)


class Entries(Cases):
    GOOD = ENTRY.format(lock="a" * 64, record="b" * 64)

    def test_form(self):
        entry = (f"{FOLDER}/Cargo.lock", "a" * 64, f"{FOLDER}/READING.md", "b" * 64)
        self.assertEqual(ec.read_entries(b"# no entry\n"), set())
        self.assertEqual(ec.read_entries((self.GOOD + self.GOOD.replace("a" * 64, "c" * 64)).encode()), {entry, (entry[0], "c" * 64, *entry[2:])})
        for data in (None, b"\xff", b"[[admitted]", b"admitted = 1", b"admitted = [1]", b"other = 1", b"other = " + b"[" * 100000,
                     swap(self.GOOD, "lock =", "extra = 1\nlock =").encode(), swap(self.GOOD, '"experiments/F2-S-6/Cargo.lock"', "[]").encode(), swap(self.GOOD, "a" * 64, "A" * 64).encode(),
                     swap(self.GOOD, "b" * 64, "b" * 65).encode(), swap(self.GOOD, '"' + "a" * 64 + '"', "1").encode(), swap(self.GOOD, 'record_sha256 = "' + "b" * 64 + '"\n', "").encode(),
                     swap(self.GOOD, "F2-S-6/Cargo.lock", "SA-S-12/Cargo.lock").encode(), self.GOOD.replace("F2-S-6", "F1-SP-1").encode(),
                     self.GOOD.replace("experiments/F2-S-6", "third_party/crypto-crates/lock").encode()):
            self.assertIsNone(ec.read_entries(data), data)

    def test_file_of_this_repository(self):
        text = (Path(__file__).resolve().parents[2] / ec.ENTRIES).read_text(encoding="utf-8")
        self.assertIsNotNone(ec.read_entries(text.encode()))
        example = text.partition("#\n")[2].replace("# ", "").replace("<folder>", "F2-S-6").replace("<SHA-256 of that lock file>", "a" * 64).replace("<SHA-256 of that record>", "b" * 64)
        self.assertEqual(example, self.GOOD)

    def test_table(self):
        entry = ec.entry(FOLDER, b"lock", b"record")
        other = ec.entry(FOLDER, b"other", b"record")
        for name, lock, record, main, fork, head, touched, expected in (
            ("valid", b"lock", b"record", {entry, other}, {entry}, {entry}, True, (ec.BUILD, "an entry on main admits the lock file")),
            ("entry came to main after the fork", b"lock", b"record", {entry}, None, set(), True, (ec.BUILD, "an entry on main admits the lock file")),
            ("no entry, folder changed", b"lock", b"record", {other}, set(), {entry}, True, (ec.FAIL, "no entry on main admits this lock file with this record")),
            ("no entry, folder not changed", b"lock", b"record", None, set(), {entry}, False, (ec.PASS, "no entry on main admits this lock file with this record")),
            ("another record", b"lock", b"other", {entry}, {entry}, {entry}, True, (ec.FAIL, "no entry on main admits this lock file with this record")),
            ("no record", b"lock", None, {entry}, {entry}, {entry}, True, (ec.FAIL, "no entry on main admits this lock file with this record")),
            ("the change removes the entry", b"lock", b"record", {entry}, {entry}, set(), False, (ec.PASS, "the tested change removes the entry")),
            ("the change breaks the file", b"lock", b"record", {entry}, {entry}, None, True, (ec.FAIL, "the tested change removes the entry")),
            ("no lock file", None, None, {entry}, {entry}, {entry}, True, (ec.PASS, "there is no lock file")),
        ):
            with self.subTest(name):
                self.assertEqual(ec.decide(FOLDER, lock, record, main, fork, head, touched), expected)


class Places(Cases):
    def test_toolchain(self):
        self.assertEqual(ec.toolchain(b'[toolchain]\nchannel = "1.100.1"\n'), "1.100.1")
        for text in (b'[toolchain]\nchannel = "stable"', b'[toolchain]\nchannel = "1.100"', b'[toolchain]\nchannel = "1.100.1-x"', b'[toolchain]\npath = "x"', b'[toolchain]\nchannel = "1.100.1"\npath = "x"', b"toolchain = 1", b""):
            self.refused("rust-toolchain.toml names no version number", ec.toolchain, text)
        self.refused("rust-toolchain.toml is not valid TOML", ec.toolchain, b"[toolchain")

    def test_cargo_configuration(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder, "above", "checkout")
            (root / "experiments" / ".cargo").mkdir(parents=True)
            (root / "experiments" / ".cargo" / "config.toml").touch()
            ec.refuse_cargo_configuration(root)
            for place in (root, root.parent, root.parent.parent):
                for name in ("config.toml", "config"):
                    path = place / ".cargo" / name
                    path.parent.mkdir(exist_ok=True)
                    path.symlink_to("nowhere")
                    self.refused(f"Cargo configuration file: {path}", ec.refuse_cargo_configuration, root)
                    path.unlink()
            (root / ".cargo").rmdir()
            (root / ".cargo").symlink_to(".cargo")
            self.refused(f"could not look for a Cargo configuration file: {root}/.cargo/config.toml", ec.refuse_cargo_configuration, root)
            (root / ".cargo").unlink()
            (root / ".cargo").touch()
            self.refused(f"could not look for a Cargo configuration file: {root}/.cargo/config.toml", ec.refuse_cargo_configuration, root)

    def test_the_one_configuration_file_that_is_deleted(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve() / "above" / "checkout"
            settings = root / ".cargo" / "config.toml"
            settings.parent.mkdir(parents=True)
            ec.delete_cargo_settings(root)
            settings.write_text("[registry]\n")
            ec.delete_cargo_settings(root)
            self.assertFalse(os.path.lexists(settings))
            ec.refuse_cargo_configuration(root)
            for path in (root / ".cargo" / "config", root.parent / ".cargo" / "config.toml", root.parent / ".cargo" / "config"):
                path.parent.mkdir(exist_ok=True)
                path.touch()
                ec.delete_cargo_settings(root)
                self.refused(f"Cargo configuration file: {path}", ec.refuse_cargo_configuration, root)
                path.unlink()
            target = root / "target.toml"
            target.touch()
            settings.symlink_to(target)
            ec.delete_cargo_settings(root)
            self.refused(f"Cargo configuration file: {settings}", ec.refuse_cargo_configuration, root)
            settings.unlink()
            settings.parent.rmdir()
            (root / "other").mkdir()
            (root / "other" / "config.toml").touch()
            settings.parent.symlink_to("other")
            ec.delete_cargo_settings(root)
            self.refused(f"Cargo configuration file: {settings}", ec.refuse_cargo_configuration, root)
            self.assertTrue(target.exists() and (root / "other" / "config.toml").exists())

    def test_workspace(self):
        ec.check_manifest(b"[workspace]\n")
        for text in (b'[package]\nworkspace = "../.."\n', b"workspace = 1\n"):
            self.refused("the manifest has no [workspace] table of its own", ec.check_manifest, text)
        self.refused("the manifest is not valid TOML", ec.check_manifest, b"[workspace")

    def test_manifest_of_the_crate_list(self):
        good = '[package]\nname = "crate-list"\n[workspace]\n[dependencies]\nsha2 = { version = "=0.11.3", default-features = false, features = ["zeroize"] }\n'
        ec.check_list_manifest(good.encode())
        more = "the manifest of the crate list holds more than a package, an empty workspace and dependencies"
        for text in (good + "[patch.crates-io]\n", good + "[replace]\n", good + "[build-dependencies]\n", good + "[target.a.dependencies]\n", swap(good, "[workspace]\n", '[workspace]\nmembers = ["../x"]\n')):
            self.refused(more, ec.check_list_manifest, text.encode())
        table = '[package]\nname = "crate-list"\n'
        for other in ("", "package = 1\n", '[[package]]\nname = "crate-list"\n'):
            self.refused(more, ec.check_list_manifest, swap(good, table, other).encode())
        version = 'version = "=0.11.3"'
        for other in (version + ', git = "https://x.invalid/a"', version + ', path = "../x"', version + ', registry = "x"', 'version = "0.11.3"', 'version = "^0.11.3"', 'version = "~0.11.3"', 'version = ">0.11.3"', 'version = "10.11.3"', 'version = "=0.11"', 'version = "=0"', 'path = "../x"'):
            self.refused("a dependency of the crate list is not one version from crates.io", ec.check_list_manifest, swap(good, version, other).encode())
        self.refused("a dependency of the crate list is not one version from crates.io", ec.check_list_manifest, (good + 'sha1 = "=0.11.0"\n').encode())

    def test_typed_values(self):
        self.assertEqual(ec.read_typed(FOLDER, " cc@1.2.60=1.2.50\nwasi@0.11.0+wasi-snapshot-preview1=0.11.1+wasi-snapshot-preview1 "),
                         [("cc@1.2.60", "1.2.50"), ("wasi@0.11.0+wasi-snapshot-preview1", "0.11.1+wasi-snapshot-preview1")])
        self.assertEqual(ec.read_typed(FOLDER, "aws-lc-sys@0.1.0=0.1.1 A_2@1.0.0=1.0.1"), [("aws-lc-sys@0.1.0", "0.1.1"), ("A_2@1.0.0", "1.0.1")])
        self.assertEqual(ec.read_typed(FOLDER, ""), [])
        self.assertEqual(ec.read_typed("third_party/crypto-crates/lock", "cc@1.2.60=1.2.50"), [("cc@1.2.60", "1.2.50")])
        self.assertNotIn("third_party/crypto-crates/lock", ec.FOLDERS)
        for folder, typed, reason in (
            ("experiments/F1-SP-1", "", "the typed workspace is not one of the three"),
            (FOLDER, "--config@1.0.0=1.0.0", "'--config@1.0.0=1.0.0': not a package name"),
            (FOLDER, "@1.0.0=1.0.0", "'@1.0.0=1.0.0': not a package name"),
            (FOLDER, "https://x/#cc@1.0.0=1.0.0", "'https://x/#cc@1.0.0=1.0.0': not a package name"),
            (FOLDER, "1cc@1.0.0=1.0.0", "'1cc@1.0.0=1.0.0': not a package name"),
            (FOLDER, "_cc@1.0.0=1.0.0", "'_cc@1.0.0=1.0.0': not a package name"),
            (FOLDER, "c.c@1.0.0=1.0.0", "'c.c@1.0.0=1.0.0': not a package name"),
            (FOLDER, "cc@1.0=1.0.0", "'cc@1.0=1.0.0': not two full version numbers"),
            (FOLDER, "cc@1.0.0/x=1.0.0", "'cc@1.0.0/x=1.0.0': not two full version numbers"),
            (FOLDER, "cc@1.0.0=1.0.0/x", "'cc@1.0.0=1.0.0/x': not two full version numbers"),
            (FOLDER, "cc@1.0.0=*", "'cc@1.0.0=*': not two full version numbers"),
            (FOLDER, "cc@1.0.0", "'cc@1.0.0': not two full version numbers"),
        ):
            with self.subTest(typed or folder):
                self.refused(reason, ec.read_typed, folder, typed)


class Record(Cases):
    def test_form(self):
        self.assertEqual(ec.read_record(swap(RECORD, "[packages]", "# " + "a" * 198 + "\n\n    [packages]").encode())["packages"]["ring 0.17.14"], RING)
        for old, new in (
            ("```toml\n", ""),
            ("```toml", "```"),
            ("```toml", "```toml "),
            ("```toml", "\n```toml"),
            ("```toml", "\ufeff```toml"),
            ("```toml", "<!--\n```toml"),  # A page does not show what follows.
            (END, END.replace("```", "~~~")),
            (END, END.replace("```", " ```")),
            (END, END.replace("```", "\n```")),
            (END, END.replace("```", "``` x")),
            (END, END + "\n"),
            (END, END + '\n<pre lang="toml"><code>[packages]</code></pre>\n'),  # A page shows this like the block.
            (END, END.removesuffix("```\n") + "\n" * 9 + "[packages]\n```\n"),
            ("[packages]", '["""\n   ````\n<!--"""]\n[packages]'),  # The block of the page ends here.
            ("[packages]", "#\r```\r<!--\n[packages]"),
            *(("[packages]", f"# {mark * 3}\n[packages]") for mark in "`~\"'"),
            ("[packages]", "\n\n[packages]"),
            ("[packages]", "[packages] "),
            ("[packages]", "     [packages]"),
            ("[packages]", "#" * 201 + "\n[packages]"),
            *(("[packages]", f"# a{odd}b\n[packages]") for odd in ("  ", "\t", "\r", "\x7f", "\xa0", "\xad", "\u0430", "\u200b", "\u202e", "\uff43", "\udcff")),
        ):
            self.refused("the record is not one ```toml block in its fixed form", ec.read_record, swap(RECORD, old, new).encode(errors="surrogateescape"))
        for old, new, reason in (
            ("[packages]", "[packages", "the record is not valid TOML"),
            ("[packages]", "extra = 1\n[packages]", "the record is not in the fixed form"),
            ("[object_files]", "[objects]", "the record is not in the fixed form"),
            ("[placeholders]", "[folders]", "the record is not in the fixed form"),
            ("4" * 64, "4", "the record is not in the fixed form"),
            ("configuration = {}\n", "", "the record is not in the fixed form"),
            ('libraries = ["libc.so.6"]', "libraries = [6]", "the record is not in the fixed form"),
            ('libraries = ["libc.so.6"]', 'libraries = "libc.so.6"', "the record is not in the fixed form"),
            ("not_fetched =", "never_fetched =", "the record is not in the fixed form"),
            ('HOME = "{home}"\nCARGO', "HOME = 1\nCARGO", "the record is not in the fixed form"),
            ('fetched = ["ring 0.17.14"]\n', 'fetched = "ring 0.17.14"\n', "the record is not in the fixed form"),
            (f'"cargo fetch --manifest-path {FOLDER}/Cargo.toml --locked --target {TARGET}"', "1", "the record is not in the fixed form"),
            ('fetched = ["ring 0.17.14"]\n', "fetched = []\n", "a build of the record does not put each package in exactly one group"),
            ('compiled = ["aws', 'compiled = ["ring 0.17.14", "aws', "a build of the record does not put each package in exactly one group"),
            ('[[build]]\ntarget = "x86_64', '[[build]]\ntarget = "x86-64', "the record has a build for x86-64-unknown-linux-gnu, which is not one of the two targets"),
        ):
            with self.subTest(new):
                self.refused(reason, ec.read_record, swap(RECORD, old, new).encode())
        for packages, target, build in (
            ("[]", "{}", "[]"),
            ("{ x = 1 }", "{}", "[]"),
            ("{}", "[]", "[]"),
            ("{}", '{ x = ["configuration", "environment", "libraries"] }', "[]"),
            ("{}", "{ x = { configuration = {}, environment = [], libraries = [] } }", "[]"),
            ("{}", "{}", "1"),
        ):
            with self.subTest((packages, target, build)):
                record = f"```toml\npackages = {packages}\nobject_files = {{}}\nplaceholders = {{}}\ntarget = {target}\nbuild = {build}\n```\n"
                self.refused("the record is not in the fixed form", ec.read_record, record.encode())

    def test_packages_of_adr_0044(self):
        adr, = (Path(__file__).resolve().parents[2] / "docs/adr").glob("0044-*.md")
        section = adr.read_text(encoding="utf-8").split("\n## Amendment (2026-12-25): crates for the F2/S-6", 1)[1].split("\n## ", 1)[0]
        tables = section.split("Packages that are downloaded and never compiled", 1)
        rows = re.compile(r"(?m)^\| `([A-Za-z0-9_-]+)` `=([0-9.]+)` \|.*\| `([0-9a-f]{64})` \|$")
        for table, listed in zip(tables, (ec.ADMITTED, ec.NEVER_COMPILED), strict=True):
            self.assertEqual({f"{name} {version}": checksum for name, version, checksum in rows.findall(table)}, listed)

    def test_packages_of_a_build(self):
        compiled = "a build compiles it, and the first two tables of ADR 0044 do not hold it at this version and checksum"
        fetched = "a build fetches it, and no table of ADR 0044 holds it at this version and checksum"
        unused = 'compiled = []\nfetched = ["aws-lc-sys 0.48.0", "ring 0.17.14"]'
        groups = 'compiled = ["aws-lc-sys 0.48.0"]\nfetched = ["ring 0.17.14"]'
        ec.read_record(swap(RECORD, groups, unused).encode())
        for changes, reason in (
            (((groups, 'compiled = ["aws-lc-sys 0.48.0", "ring 0.17.14"]\nfetched = []'),), f"ring 0.17.14: {compiled}"),
            ((("ring 0.17.14\" = \"" + RING, "getrandom 0.2.17\" = \"ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0"), (groups, 'compiled = ["aws-lc-sys 0.48.0", "getrandom 0.2.17"]\nfetched = []')), f"getrandom 0.2.17: {compiled}"),
            ((('"aws-lc-sys 0.48.0" =', '"aws-lc-sys 0.47.0" ='), (groups, groups.replace("0.48.0", "0.47.0"))), f"aws-lc-sys 0.47.0: {compiled}"),
            (((AWS, "1" * 64),), f"aws-lc-sys 0.48.0: {compiled}"),
            (((RING, "3" * 64),), f"ring 0.17.14: {fetched}"),
            ((('"ring 0.17.14" =', '"serde 1.0.0" ='), (groups, groups.replace("ring 0.17.14", "serde 1.0.0"))), f"serde 1.0.0: {fetched}"),
            (((AWS, "1" * 64), (groups, unused)), f"aws-lc-sys 0.48.0: {fetched}"),
        ):
            record = RECORD
            for old, new in changes:
                record = swap(record, old, new)
            with self.subTest(reason):
                self.refused(reason, ec.read_record, record.encode())
        second = swap(RECORD[RECORD.index("[[build]]"):], groups, 'compiled = ["aws-lc-sys 0.48.0", "ring 0.17.14"]\nfetched = []')
        self.refused(f"ring 0.17.14: {compiled}", ec.read_record, (RECORD.removesuffix("```\n") + second).encode())

    def test_lock_file(self):
        packages = ec.read_record(RECORD.encode())["packages"]
        ec.check_lock_file(LOCK.encode(), packages)
        ring = f'name = "ring"\nversion = "0.17.14"\nsource = "{ec.CRATES_IO}"\n'
        unknown = "the lock file holds a key, a table or a value that the script does not know"
        own = 'name = "exchange"\nversion = "0.0.0"\n'
        for old, new, reason in (
            ("version = 4", 'version = 4\n[root]\nname = "ring"\nversion = "0.1.0"', unknown),
            ("version = 4", "version = 4\nextra = 1", unknown),
            (own, own + 'replace = "ring 0.17.14"\n', unknown),
            (own, 'name = ["ring"]\nversion = "0.0.0"\n', unknown),
            (own, 'name = "exchange"\n', unknown),
            (own, 'name = "subtle"\nversion = "2.6.1"\n', "subtle 2.6.1: a package without a source carries the name of a package that ADR 0044 lists"),
            (ring, ring.replace("registry+https", "sparse+https"), "ring 0.17.14: the source in the lock file is not crates.io"),
            (f'checksum = "{RING}"\n', "", "ring 0.17.14: no checksum in the lock file"),
            (RING, "5" * 64, "lock file and record differ: ring 0.17.14"),
            ('"0.17.14"', '"0.17.13"', "lock file and record differ: ring 0.17.13, ring 0.17.14"),
            ('name = "exchange"\nversion = "0.0.0"\n', f'name = "cc"\nversion = "1.0.0"\nsource = "{ec.CRATES_IO}"\nchecksum = "{"6" * 64}"\n', "lock file and record differ: cc 1.0.0"),
            (f'[[package]]\n{ring}checksum = "{RING}"\n', "", "lock file and record differ: ring 0.17.14"),
            ("version = 4", "version = ", "the lock file is not valid TOML"),
            ('name = "exchange"\nversion = "0.0.0"\n', 'name = "aws-lc-sys"\nversion = "0.48.0"\n', "aws-lc-sys 0.48.0: a package without a source carries the name of a package that ADR 0044 lists"),
            ('name = "exchange"\nversion = "0.0.0"\n', 'name = "ring"\nversion = "9.0.0"\n', "ring 9.0.0: a package without a source carries the name of a package that ADR 0044 lists"),
            # A listed name written another way: in other letters of the two cases, or with "-" for "_" and the other way round.
            *((own, f'name = "{name}"\nversion = "9.0.0"\n', f"{name} 9.0.0: a package without a source carries the name of a package that ADR 0044 lists") for name in ("Ring", "aws_lc_sys", "AWS_LC-rs", "once-cell")),
            (own, own + f'checksum = "{"6" * 64}"\n', "exchange 0.0.0: a package without a source has a checksum"),
        ):
            with self.subTest(new):
                self.refused(reason, ec.check_lock_file, swap(LOCK, old, new).encode(), packages)

    def test_types_of_the_lock_file(self):
        packages = ec.read_record(RECORD.encode())["packages"]
        unknown = "the lock file holds a key, a table or a value that the script does not know"
        own = 'name = "exchange"\nversion = "0.0.0"\n'
        for value in ('"4"', "4.0", "true", "[4]", '{ unknown = "x" }'):
            with self.subTest(version=value):
                self.refused(unknown, ec.check_lock_file, swap(LOCK, "version = 4", f"version = {value}").encode(), packages)
        with self.subTest("[version]"):
            self.refused(unknown, ec.check_lock_file, (swap(LOCK, "version = 4\n", "") + '[version]\nunknown = "x"\n').encode(), packages)
        for value in ("[package]\n", 'package = ""\n', "package = {}\n"):  # Empty, so that no entry is left to be refused.
            with self.subTest(package=value):
                self.refused(unknown, ec.check_lock_file, f"version = 4\n{value}".encode(), {})
        for value in ('"ring"', "1", '{ name = "ring" }', "[1]", '["ring", 1]', '[{ name = "ring" }]', '[["ring"]]'):
            with self.subTest(dependencies=value):
                self.refused(unknown, ec.check_lock_file, swap(LOCK, own, f"{own}dependencies = {value}\n").encode(), packages)
        with self.subTest("an unused patch"):
            self.refused(unknown, ec.check_lock_file, (LOCK + '[[patch.unused]]\nname = "ring"\nversion = "0.17.14"\n').encode(), packages)

    def test_a_package_listed_twice(self):
        packages = ec.read_record(RECORD.encode())["packages"]
        head = "version = 4\n"
        ring = f'[[package]]\nname = "ring"\nversion = "0.17.14"\nsource = "{ec.CRATES_IO}"\nchecksum = "{RING}"\n'
        wrong = ring.replace(RING, "5" * 64)
        own = '[[package]]\nname = "exchange"\nversion = "0.0.0"\n'
        local = '[[package]]\nname = "r-efi"\nversion = "6.0.0"\n'
        for case, text, label in (
            ("wrong checksum first", swap(LOCK, head, head + wrong), "ring 0.17.14"),
            ("wrong checksum last", LOCK + wrong, "ring 0.17.14"),
            ("the same twice", LOCK + ring, "ring 0.17.14"),
            ("without a source", LOCK + own, "exchange 0.0.0"),
            ("without a source first", swap(LOCK, head, head + local), "r-efi 6.0.0"),
            ("without a source last", LOCK + local, "r-efi 6.0.0"),
        ):
            with self.subTest(case):
                self.refused(f"{label}: the lock file lists this package more than once", ec.check_lock_file, text.encode(), packages)

    def test_lock_file_of_all_listed_packages(self):
        listed = ec.ADMITTED | ec.NEVER_COMPILED
        blocks = ["version = 4\n", '[[package]]\nname = "exchange"\nversion = "0.0.0"\ndependencies = ["ring", "rustls"]\n']
        for label, checksum in listed.items():
            name, version = label.split()
            dependencies = 'dependencies = [\n "getrandom 0.2.17",\n "libc",\n]\n' if name in ("ring", "rustls") else ""
            blocks.append(f'[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "{ec.CRATES_IO}"\nchecksum = "{checksum}"\n{dependencies}')
        rows = "".join(f'"{label}" = "{checksum}"\n' for label, checksum in listed.items())
        record = swap(RECORD, RECORD[RECORD.index("[packages]\n"):RECORD.index("\n[object_files]")], "[packages]\n" + rows)
        groups = "".join(f"{key} = [\n" + "".join(f'  "{label}",\n' for label in labels) + "]\n" for key, labels in (("compiled", ec.ADMITTED), ("fetched", ec.NEVER_COMPILED), ("not_fetched", ())))
        record = swap(record, record[record.index("compiled = "):record.rindex("```")], groups)
        read = ec.read_record(record.encode())["packages"]
        self.assertEqual(read, listed)
        ec.check_lock_file("".join(blocks).encode(), read)

    def test_lists(self):
        def check(text):
            return ec.builds(ec.read_record(text.encode()), FOLDER, TARGET, "1.100.1")

        self.assertEqual([build["compiled"] for build in check(RECORD)], [["aws-lc-sys 0.48.0"]])
        self.assertEqual(ec.variables("aarch64-apple-darwin", "1.100.1")["PATH"], "/opt/homebrew/opt/rustup/bin:/usr/bin:/bin")
        second = '["r-efi 6.0.0"]\n' + RECORD[RECORD.index("[[build]]"):]
        placeholders = "the record does not define {home} and {temp} as the script fills them"
        variables = f"{TARGET}: the variables of the record are not those that the script allows (to move the toolchain: remove the entries on main, change rust-toolchain.toml, add a new record and a new entry): "
        for old, new, reason in (
            (f'[[build]]\ntarget = "{TARGET}"', '[[build]]\ntarget = "aarch64-apple-darwin"', f"the record has no build for {TARGET}"),
            (RECORD[RECORD.index("[target."):RECORD.index("[[build]]")], "[target]\n", f"the record has no build for {TARGET}"),
            ("configuration = {}", 'configuration = { "build.rustc-wrapper" = "x" }', f"{TARGET}: the record holds a Cargo configuration key"),
            ('home = "the', 'home = "not the', placeholders),
            ('temp = "a new', 'root = "the checkout"\ntemp = "a new', placeholders),
            ('temp = "a new and empty folder for each build', 'temp = "one folder for all builds', placeholders),
            *((END, swap(second, f"cargo {name}", f"cargo +nightly {name}"), f"{TARGET}: the script does not allow this command line for cargo {name}") for name in ("fetch", "build", "test")),
            ("cargo fetch", "cargo +nightly fetch", f"{TARGET}: the script does not allow this command line for cargo fetch"),
            (f"--locked --target {TARGET}\"", "--locked\"", f"{TARGET}: the script does not allow this command line for cargo fetch"),
            (f"--locked --target {TARGET}\"", f"--locked --target {TARGET} --features tls\"", f"{TARGET}: the script does not allow this command line for cargo fetch"),
            (RECORD[RECORD.index("cargo build"):RECORD.index(' --features exchange/tls"\ntest')], "", f"{TARGET}: the script does not allow this command line for cargo build"),
            ("cargo build", "cargo run", f"{TARGET}: the script does not allow this command line for cargo build"),
            ("exchange/tls\"\ntest", "exchange/tls --exclude kit\"\ntest", f"{TARGET}: the script does not allow this command line for cargo build"),
            ("--features exchange/tls\"\ntest", "--config a.b=1\"\ntest", f"{TARGET}: the script does not allow this command line for cargo build"),
            ("exchange/tls\"\ncompiled", "--no-run\"\ncompiled", f"{TARGET}: the script does not allow this command line for cargo test"),
            ("exchange/tls\"\ncompiled", "exchange/tls -- --skip x\"\ncompiled", f"{TARGET}: the script does not allow this command line for cargo test"),
            ("RUSTUP_TOOLCHAIN =", 'CC = "x"\nRUSTUP_TOOLCHAIN =', variables + "CC"),
            ("RUSTUP_TOOLCHAIN =", 'AWS_LC_SYS_USE_SYSTEM = "0"\nRUSTUP_TOOLCHAIN =', variables + "AWS_LC_SYS_USE_SYSTEM"),
            ('RUSTUP_TOOLCHAIN = "1.100.1"\n', "", variables + "RUSTUP_TOOLCHAIN"),
            ("1.100.1", "1.100.0", variables + "RUSTUP_TOOLCHAIN"),
            ('_gnu = "0"', '_gnu = ""', variables + "AWS_LC_SYS_USE_SYSTEM_x86_64_unknown_linux_gnu"),
            ('OUTPUT = "1"', 'OUTPUT = "true"', variables + "CC_ENABLE_DEBUG_OUTPUT"),
        ):
            with self.subTest(new):
                self.refused(reason, check, swap(RECORD, old, new))

    def test_output_of_the_provider(self):
        probe = 'running: "cc" "-O0" "-c" "/temp/out/flag_check.c"\n'
        passes = 'cargo:warning=Building with: CC\n' + probe + 'running: "cc" "-O2" "-DNDEBUG" "-c" "/src/aws-lc/crypto/fipsmodule/bcm.c"\nexit status: 0\n'
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            ec.check_provider(passes)
        self.assertEqual(printed.getvalue().splitlines(), [
            "Output of the build script of aws-lc-sys:", "  cargo:warning=Building with: CC",
            '  compiler arguments: "cc" "-O0" "-c" {file}', '    "/temp/out/flag_check.c"',
            '  compiler arguments: "cc" "-O2" "-DNDEBUG" "-c" {file}', '    "/src/aws-lc/crypto/fipsmodule/bcm.c"'])
        jitter, unseen = "aws-lc-sys leaves out its jitter entropy source", "the output of the build script of aws-lc-sys does not show "
        for old, new, reason in (
            ("cargo:warning=Building", "Building", unseen + "its warnings"),
            ("Building with: CC", "Building with: CC\ncargo:warning=x.h not available; automatically disabling CPU jitter entropy.", jitter),
            ("-DNDEBUG", "-DDISABLE_CPU_JITTER_ENTROPY=1", jitter),
            ("exit status: 0", 'runexit status: 0ning: "cc" "-DDISABLE_CPU_JITTER_ENTROPY" "-c"', jitter),
            ("bcm.c", "other.c", unseen + "how it compiles bcm.c"),
            ('"-DNDEBUG" "-c"', '"-DNDEBUG" "-E"', unseen + "how it compiles bcm.c"),
            ('running: "cc" "-O2"', 'cargo:warning="cc" "-O2"', unseen + "how it compiles bcm.c"),
        ):
            with self.subTest(new):
                self.refused(reason, ec.check_provider, swap(passes, old, new))


    def test_arguments_of_the_provider(self):
        def line(source, *options, program=('"cc"',)):
            return "running: " + " ".join([*program, *options, '"-o"', f'"/out/{source}.o"', '"-c"', "--", f'"/src/{source}"']) + "\n"

        quoted = r'"-DNAME=\"two words\""'
        output = "cargo:warning=Building with: CC\n" + line("bcm.c", '"-O2"', quoted, '"value"') + line("other.c", '"-O0"', quoted, program=('LC_ALL="C"', '"cc"')) + line("last.S", '"-O2"', quoted, '"value"') + line("low.s", '"-O2"', quoted, '"value"') + line("win.asm", '"-O2"', quoted, '"value"')
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            ec.check_provider(output + 'running: "cc" "-c" "-v"\n')
        self.assertEqual(printed.getvalue().splitlines()[2:], [
            f'  compiler arguments: "cc" "-O2" {quoted} "value" "-o" {{object}} "-c" -- {{file}}', '    "/src/bcm.c"', '    "/src/last.S"', '    "/src/low.s"', '    "/src/win.asm"',
            f'  compiler arguments: LC_ALL="C" "cc" "-O0" {quoted} "-o" {{object}} "-c" -- {{file}}', '    "/src/other.c"',
            '  compiler arguments: "cc" "-c" "-v"'])

    def test_arguments_with_an_unclosed_quote(self):
        rest = '"a\\' * 20000
        printed = io.StringIO()
        start = time.monotonic()
        with contextlib.redirect_stdout(printed):
            ec.show_arguments(['running: "cc" "-c" ' + rest])
        self.assertLess(time.monotonic() - start, 5)
        self.assertEqual(printed.getvalue(), f'  compiler arguments: "cc" "-c" {rest}\n')


class Features(Cases):
    def check(self, root=MANIFEST, member=MEMBER, line="cargo test --features exchange/tls"):
        ec.check_features({"Cargo.toml": root.encode(), "crates/exchange/Cargo.toml": member.encode()}, [line])

    def test_features(self):
        self.check()
        self.check(member="[target.'cfg(unix)'.dev-dependencies]\n" + RUSTLS)
        self.check(line="cargo test --features rustls")
        root, member = "Cargo.toml: the features of rustls are not those of ADR 0044", "crates/exchange/Cargo.toml: the features of rustls are not those of ADR 0044"
        for reason, changed in (
            (root, {"root": swap(MANIFEST, '"tls12", ', "")}),
            (root, {"root": swap(MANIFEST, '"std", ', '"std", "logging", ')}),
            (root, {"root": swap(MANIFEST, "default-features = false, ", "")}),
            (root, {"root": swap(MANIFEST, "rustls = { version", 'tls = { package = "rustls", version').replace('"std", ', "")}),
            (member, {"member": '[build-dependencies]\nrustls = "0.23"\n'}),
            (member, {"member": "[target.'cfg(unix)'.dependencies]\n" + swap(RUSTLS, '"tls12", ', "")}),
            (member, {"member": swap(MEMBER, "workspace = true,", 'workspace = true, features = ["ring"],')}),
            (member, {"member": "[dev_dependencies]\n" + swap(RUSTLS, '"tls12", ', "")}),
            (member, {"member": swap(MEMBER, "workspace = true,", "workspace = true, default-features = true,")}),
            (member, {"member": swap(MEMBER, "workspace = true,", "workspace = true, default_features = true,")}),
            (member, {"member": swap(MEMBER, "rustls/std", "rustls?/logging")}),
            (member, {"member": swap(MEMBER, "rustls/std", "secure/ring") + 'secure = { package = "rustls", workspace = true }\n'}),
            ("command line: the features of rustls are not those of ADR 0044", {"line": "cargo test --features exchange/tls,rustls/logging,exchange/std"}),
        ):
            with self.subTest(changed):
                self.refused(reason, lambda: self.check(**changed))


if __name__ == "__main__":
    unittest.main()
