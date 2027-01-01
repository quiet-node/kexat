"""Tests of check_deps.py. Each case is a small workspace that Cargo reads; none is compiled."""

import contextlib
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_deps  # noqa: E402

SCRIPT = Path(check_deps.__file__)
PLAN = SCRIPT.parents[2] / "docs/architecture/IMPLEMENTATION_PLAN.md"
SYS, STORE, CORE, CLI = "kexat/crates/kexat-sys/", "kexat/crates/kexat-store/", "kexat/crates/kexatd/", "kexat/crates/kexat/"
PACKAGE = '[package]\nname = "{}"\nversion = "0.1.0"\nedition = "2024"\n{}'
NEEDS_SYS = 'kexat-sys = { path = "../kexat-sys" }\n'
NEEDS_TYPES = 'kexat-types = { path = "../kexat-types" }\n'
# A workspace in the shape of the real one, which the check accepts with the lists that it has for the real one. The folders beside it stand in for the packages from outside.
GOOD = {
    "kexat/Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n',
    SYS + "Cargo.toml": PACKAGE.format("kexat-sys", '[features]\nsqlite = ["dep:rusqlite"]\nsqlite-start-seam = ["sqlite"]\nsqlite-test-allocator = ["sqlite"]\n[dependencies]\nrusqlite = { path = "../../../rusqlite", optional = true }\n'),
    SYS + "src/lib.rs": "",
    SYS + "src/sqlite.rs": "// sqlite3_initialize()\n",
    "kexat/crates/kexat-types/Cargo.toml": PACKAGE.format("kexat-types", ""),
    "kexat/crates/kexat-types/src/lib.rs": "",
    STORE + "Cargo.toml": PACKAGE.format("kexat-store", '[features]\nplain-logins = []\n[dependencies]\nkexat-sys = { path = "../kexat-sys", features = ["sqlite"] }\nrusqlite = { path = "../../../rusqlite" }\n[dev-dependencies]\nkexat-sys = { path = "../kexat-sys", features = ["sqlite-start-seam", "sqlite-test-allocator"] }\n'),
    STORE + "src/lib.rs": "",
    STORE + "src/database.rs": "// Connection::open_with_flags() and Connection::open_in_memory()\n",
    STORE + "src/database/tests.rs": "// Connection::open()\n",
    STORE + "tests/held_start.rs": "// Connection::open()\n",
    CORE + "Cargo.toml": PACKAGE.format("kexatd", f'[dev-dependencies]\nkexat-store = {{ path = "../kexat-store", features = ["plain-logins"] }}\n[dependencies]\n{NEEDS_SYS}{NEEDS_TYPES}kexat-store = {{ path = "../kexat-store" }}\n'),
    CORE + "src/main.rs": "fn main() {}\n",
    CLI + "Cargo.toml": PACKAGE.format("kexat", f"[dependencies]\n{NEEDS_SYS}{NEEDS_TYPES}"),
    CLI + "src/main.rs": "fn main() {}\n",
    "rusqlite/Cargo.toml": PACKAGE.format("rusqlite", '[features]\nsession = []\n[dependencies]\nlibsqlite3-sys = { path = "../libsqlite3-sys" }\n'),
    "rusqlite/src/lib.rs": "",
    "libsqlite3-sys/Cargo.toml": PACKAGE.format("libsqlite3-sys", "").replace("0.1.0", "0.41.0"),
    "libsqlite3-sys/src/lib.rs": "",
    "libsqlite3-sys/build.rs": "// sqlite3_shutdown()\n",
}


class Workspaces(unittest.TestCase):
    def found(self, added=(), replaced=(), ask=lambda: check_deps.check(["cargo"])):
        """Return what the check, or another question, says about the good workspace with a text added at the end of some files, which may be new, and some texts replaced."""
        files = dict(GOOD)
        for name, text in dict(added).items():
            files[name] = files.get(name, "") + text
        for name, (old, new) in dict(replaced).items():
            self.assertEqual(files[name].count(old), 1)
            files[name] = files[name].replace(old, new)
        with tempfile.TemporaryDirectory() as folder:
            for name, text in files.items():
                Path(folder, name).parent.mkdir(parents=True, exist_ok=True)
                Path(folder, name).write_text(text)
            with contextlib.chdir(Path(folder, "kexat")):
                subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True, capture_output=True, timeout=60)
                return ask()

    def test_the_good_workspace_passes(self):
        """Its tests turn the features for tests on and open connections; its programs do neither. The workspace as a whole would give `kexat` the feature `sqlite`."""
        self.assertEqual(self.found(), [])

    def test_sqlcipher_in_the_command_line_program_is_refused(self):
        found = self.found(replaced={CLI + "Cargo.toml": (NEEDS_SYS, NEEDS_SYS.replace(" }", ', features = ["sqlite"] }'))})
        self.assertEqual(found, ["kexat: it links libsqlite3-sys, a part of SQLCipher", "kexat: it links rusqlite, a part of SQLCipher", "kexat: it turns on the feature sqlite of kexat-sys", "kexat: kexat-sys brings in rusqlite, which its row does not name"])

    def test_a_feature_for_tests_or_session_is_refused_in_the_core_too(self):
        for feature in ("sqlite-start-seam", "sqlite-test-allocator"):
            with self.subTest(feature=feature):
                found = self.found(replaced={CORE + "Cargo.toml": (NEEDS_SYS, NEEDS_SYS.replace(" }", f', features = ["{feature}"] }}'))})
                self.assertEqual(found, [f"kexatd: it turns on the feature {feature} of kexat-sys"])
        found = self.found(replaced={CORE + "Cargo.toml": ('"../kexat-store" }', '"../kexat-store", features = ["plain-logins"] }')})
        self.assertEqual(found, ["kexatd: it turns on the feature plain-logins of kexat-store"])
        found = self.found(replaced={STORE + "Cargo.toml": ('"../../../rusqlite" }', '"../../../rusqlite", features = ["session"] }')})
        self.assertEqual(found, ["kexatd: it turns on the feature session of rusqlite"])

    def test_a_crate_outside_the_row_is_refused(self):
        """Also when a build script needs it."""
        for table in ("", "[build-dependencies]\n"):
            with self.subTest(table=table):
                found = self.found({CLI + "Cargo.toml": table + 'kexat-log = { path = "../kexat-log" }\n', "kexat/crates/kexat-log/Cargo.toml": PACKAGE.format("kexat-log", ""), "kexat/crates/kexat-log/src/lib.rs": ""})
                self.assertEqual(found, ["kexat: it links kexat-log, which its row does not name"])
        found = self.found({CORE + "Cargo.toml": 'tls = { path = "../../../tls" }\n', "tls/Cargo.toml": PACKAGE.format("tls", ""), "tls/src/lib.rs": ""})
        self.assertEqual(found, ["kexatd: kexatd brings in tls, which its row does not name"])

    def test_a_program_without_the_check_for_sha3_is_refused(self):
        for program, file in (("kexat", CLI), ("kexatd", CORE)):
            with self.subTest(program=program):
                found = self.found(replaced={file + "Cargo.toml": (NEEDS_TYPES, "")})
                self.assertEqual(found, [f"{program}: it does not link kexat-types, which every program needs"])

    def test_a_program_without_a_row_is_refused(self):
        found = self.found({"kexat/crates/kexat-new/Cargo.toml": PACKAGE.format("kexat-new", ""), "kexat/crates/kexat-new/src/main.rs": "fn main() {}\n", CLI + "src/bin/second.rs": "fn main() {}\n"})
        self.assertEqual(found, ["kexat-new, a program of the package kexat-new: section 3.6 has no row for it", "second, a program of the package kexat: section 3.6 has no row for it"])

    def test_a_call_that_shuts_sqlite_down_is_refused(self):
        """The two wrong builds of ADR 0013: a call in the code of Kexat and one in a crate, with each of the two names."""
        said = ": a function that shuts SQLite down stands there more often than check_deps.py records"
        self.assertIn(f"kexatd/src/main.rs{said} (1, not 0)", self.found({CORE + "src/main.rs": "fn stop() { unsafe { rusqlite::ffi::sqlite3_shutdown(); } }\n"}))
        self.assertEqual(self.found({"rusqlite/src/lib.rs": "pub fn stop() { unsafe { sqlcipher_extra_shutdown() } }\n"}), [f"rusqlite-0.1.0/src/lib.rs{said} (1, not 0)"])
        self.assertEqual(self.found({"libsqlite3-sys/build.rs": "pub fn stop() { unsafe { sqlite3_shutdown() } }\n"}), [f"libsqlite3-sys-0.41.0/build.rs{said} (2, not 1)"])

    def test_another_call_of_sqlite_is_refused(self):
        for file, count in ((CORE + "src/main.rs", "(1, not 0)"), (STORE + "src/database.rs", "(3, not 2)")):
            for call in ("Connection::open(path)", "Connection ::\n    open_in_memory()", "use rusqlite::Connection as Other;", "reset_auto_extension()", "ffi::sqlite3_mutex_alloc(0)"):
                with self.subTest(file=file, call=call):
                    self.assertEqual(self.found({file: call}), [f"{file.removeprefix('kexat/crates/')}: a call of SQLite stands there more often than check_deps.py records {count}"])

    def test_a_call_counts_in_every_file_of_a_crate(self):
        """The name of a file or folder does not show whether a program holds it."""
        for file in ("src/tests.rs", "src/store/tests/one.rs", "src/one.txt", "tests/one.rs", "benches/one.rs", "examples/one.rs", "build.rs"):
            with self.subTest(file=file):
                self.assertEqual(self.found({CORE + file: "// Connection::open()\n"}), [f"kexatd/{file}: a call of SQLite stands there more often than check_deps.py records (1, not 0)"])

    def test_a_call_in_a_test_file_that_a_program_takes_in_is_refused(self):
        """However the source spells it."""
        for text in ('#[cfg_attr(unix, doc = "see [1]", path = "../tests/one.rs")] mod one;', '#[path /* here */ = "../tests/one.rs"] mod one;', 'use core::include as take; take!("../tests/one.rs");'):
            with self.subTest(text=text):
                self.assertIn("kexatd/tests/one.rs: a call of SQLite stands there more often than check_deps.py records (1, not 0)", self.found({CORE + "src/one.rs": text, CORE + "tests/one.rs": "// Connection::open()\n"}))

    def test_a_file_from_outside_the_crate_is_refused(self):
        """No search reads it."""
        for text in ('#[path = "../../../one.rs"]\nmod one;\n', '#[cfg_attr(unix, path = "../../../one.rs")]\nmod one;\n', '#[path\n= r"../../../one.rs"] mod one;\n', 'include!("../../../one.rs");\n', 'std::include ! {"../../../one.rs"}\n'):
            with self.subTest(text=text):
                self.assertEqual(self.found({STORE + "src/lib.rs": text}), ["kexat-store/src/lib.rs: it takes in a file by its path, which may be one that no search reads"])

    def test_a_link_is_refused(self):
        """To a folder or a file, in a crate of Kexat and in one from outside, and also when it leads nowhere."""
        def ask():
            Path("shared").mkdir()
            Path("shared/mod.rs").write_text("// Connection::open() and sqlite3_shutdown()\n")
            for link, target in (("crates/kexatd/src/more", "shared"), ("crates/kexatd/src/more.rs", "shared/mod.rs"), ("../rusqlite/src/more", "shared"), ("../rusqlite/none", "none")):
                Path(link).symlink_to(Path(target).absolute())
            return check_deps.check(["cargo"])

        said = ": it is a symbolic link, which the searches do not follow"
        self.assertEqual([line for line in self.found(ask=ask) if "link" in line], [f"{file}{said}" for file in ("kexatd/src/more.rs", "kexatd/src/more", "rusqlite-0.1.0/none", "rusqlite-0.1.0/src/more")])

    def test_the_exit_code_says_what_the_check_found(self):
        def ask():
            done = subprocess.run([sys.executable, "-I", SCRIPT, "cargo"], capture_output=True, text=True, timeout=60)
            return done.returncode, done.stdout

        self.assertEqual(self.found(ask=ask), (0, "Each program links what its row names, and SQLite is used only at the recorded places.\n"))
        code, printed = self.found({CORE + "src/main.rs": "// Connection::open()\n"}, ask=ask)
        self.assertEqual(code, 1)
        self.assertRegex(printed, r"\A::error::.*kexatd/src/main\.rs: a call of SQLite stands there more often.*\n\Z")

    def test_a_check_that_cannot_decide_stops(self):
        cases = (
            ({"libsqlite3-sys/build.rs": ("sqlite3_shutdown", "")}, "finds no recorded place"),
            ({CORE + "Cargo.toml": ('name = "kexatd"', 'name = "kexat-other"')}, "no program kexatd"),
        )
        for replaced, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(check_deps.CheckError, message):
                self.found(replaced=replaced)
        for words in ([], ["cargo"], ["no-such-program"], ["true"]):
            with self.subTest(words=words), tempfile.TemporaryDirectory() as folder:
                self.assertEqual(subprocess.run([sys.executable, "-I", SCRIPT, *words], cwd=folder, capture_output=True, timeout=60).returncode, 2)


class Rows(unittest.TestCase):
    def test_the_rows_are_those_of_the_plan(self):
        section = PLAN.read_text(encoding="utf-8").split("**What each program links.**")[1].split("\n\n")[1]
        rows = {cells[1].strip(" `"): cells for cells in (line.split("|") for line in section.splitlines()[2:])}
        for program, (crates, outside) in check_deps.ROWS.items():
            with self.subTest(program=program):
                self.assertEqual(set(re.findall(r"`([^`]+)`", rows[program][2])), crates)
                if program == "kexat":
                    self.assertEqual(set(re.findall(r"`([^`]+)`", rows[program][3])), outside)
        self.assertLessEqual({"libc", "rusqlite", "zeroize"}, check_deps.ROWS["kexatd"][1])


if __name__ == "__main__":
    unittest.main()
