"""Tests of check_programs.py. Each case builds small programs, which need no package from outside. The wrong builds of the real programs are in try_wrong_programs.py."""

import contextlib
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_programs  # noqa: E402

ROOT = Path(check_programs.__file__).parents[2]
# In place of `kexat-sys`: its real file for the start of SQLite, with the module that only tests may hold, over a library of one function.
SQLITE = """
mod rusqlite { pub mod ffi {
    pub const SQLITE_OK: i32 = 0;
    #[unsafe(no_mangle)]
    #[inline(never)]
    pub extern "C" fn sqlite3_initialize() -> i32 { i32::from(std::process::id() == 0) }
} }
"""
CALL = "fn main() { std::process::exit(i32::from(kexat_sys::start_sqlite())) }\n"


class Programs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def found(self, kexat="fn main() {}\n", features="", profile=""):
        """Build the two programs with the release profile of Kexat and return what the check says. `kexatd` always starts SQLite."""
        release = "".join(f"{key} = {str(value).lower() if isinstance(value, bool) else repr(value)}\n" for key, value in tomllib.loads((ROOT / "Cargo.toml").read_text())["profile"]["release"].items())
        self.write("Cargo.toml", f'[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n[profile.release]\n{release}{profile}')
        self.package("kexat-sys", "lib.rs", SQLITE + (ROOT / "crates/kexat-sys/src/sqlite.rs").read_text(), "[features]\nsqlite-start-seam = []\nsqlite-test-allocator = []\n")
        needs = f'[dependencies]\nkexat-sys = {{ path = "../kexat-sys", features = [{features}] }}\n'
        self.package("kexat", "main.rs", kexat, needs)
        self.package("kexatd", "main.rs", CALL, needs)
        with contextlib.chdir(self.root):
            subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True, capture_output=True, timeout=60)
            return check_programs.check(["cargo"])

    def package(self, name, source, text, lines):
        self.write(f"crates/{name}/src/{source}", text)
        self.write(f"crates/{name}/Cargo.toml", f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n{lines}')

    def write(self, name, text):
        (self.root / name).parent.mkdir(parents=True, exist_ok=True)
        (self.root / name).write_text(text)

    def test_only_the_core_may_hold_sqlite(self):
        self.assertEqual(self.found(), [])
        self.assertEqual(self.found(kexat=CALL), ["kexat: it holds a symbol of SQLite or SQLCipher"])

    def test_the_code_for_tests_is_refused_in_the_core_too(self):
        self.assertEqual(self.found(features='"sqlite-start-seam"'), ["kexatd: it holds test code, kexat_sqlite_test_start"])

    def test_a_program_without_its_symbols_is_not_judged(self):
        with self.assertRaises(check_programs.CheckError):
            self.found(kexat=CALL, profile='strip = "symbols"\n')

    def test_the_core_without_sqlite_is_not_judged(self):
        """Then the search for its symbols has missed them, or this is not the core."""
        file = self.rustc("kexatd", "fn main() {}\n")
        with self.assertRaisesRegex(check_programs.CheckError, "sqlite3_initialize"):
            list(check_programs.check_program("kexatd", file))

    def test_a_library_that_the_program_loads_is_refused(self):
        self.rustc("sqlite3", '#[unsafe(no_mangle)]\npub extern "C" fn start() {}\n', "--crate-type", "cdylib")
        file = self.rustc("kexat", '#[link(name = "sqlite3")]\nunsafe extern "C" { safe fn start(); }\nfn main() { start(); }\n')
        found = list(check_programs.check_program("kexat", file))
        self.assertEqual(len(found), 1, found)
        self.assertRegex(found[0], "^kexat: it loads .*libsqlite3")

    def rustc(self, name, text, *words):
        """Compile one file without Cargo and return the program."""
        self.write(f"{name}.rs", text)
        subprocess.run(["rustc", "--edition", "2024", "-L", self.root, "--crate-name", name, *words, f"{name}.rs"], cwd=self.root, check=True, capture_output=True, timeout=120)
        return self.root / name


class Systems(unittest.TestCase):
    @unittest.skipIf(sys.platform == "darwin", "macOS is the system that a release is for")
    def test_a_release_of_the_core_for_another_system_stops(self):
        """ADR 0013, item 3, "Provider". The compiler gets no other crate, so it fails both times. It meets the stop before it looks for them, and the error about a missing crate shows that it read the file."""
        for assertions, stops in (("off", True), ("on", False)):
            with self.subTest(debug_assertions=assertions), tempfile.TemporaryDirectory() as folder:
                words = ["--edition", "2024", "--crate-type", "bin", "--emit", "metadata", "--out-dir", folder, "-C", f"debug-assertions={assertions}"]
                done = subprocess.run(["rustc", *words, "crates/kexatd/src/main.rs"], cwd=ROOT, capture_output=True, text=True, timeout=60)
                self.assertEqual("error: a release build of `kexatd` is for macOS only" in done.stderr, stops, done.stderr)
                self.assertIn("kexat_ipc", done.stderr)


if __name__ == "__main__":
    unittest.main()
