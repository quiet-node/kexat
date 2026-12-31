"""Tests of check_programs.py. Each case builds small programs of its own, which use no package from outside."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_programs  # noqa: E402

SCRIPT = Path(check_programs.__file__)
# A stand-in for `kexat-sys`: each feature adds what the real crate has behind it.
SYS = """
#[cfg(feature = "sqlite")]
#[unsafe(no_mangle)]
pub extern "C" fn sqlite3_initialize() -> i32 { 0 }
#[cfg(feature = "seam")]
pub mod sqlite { pub mod seam { #[inline(never)] pub fn calls() -> usize { std::process::id() as usize } } }
#[inline(never)]
pub fn own() -> u32 { std::process::id() }
"""
CALLS = {"": "kexat_sys::own();", "sqlite": "kexat_sys::sqlite3_initialize();", "seam": "kexat_sys::sqlite::seam::calls();"}


class Programs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def write(self, name, source, text, lines):
        folder = self.root / "crates" / name
        (folder / "src").mkdir(parents=True)
        (folder / "src" / source).write_text(text)
        (folder / "Cargo.toml").write_text(f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n{lines}')

    def result(self, programs, profile=""):
        """Run the script on a workspace: {program: the feature of `kexat-sys` that it turns on and calls}."""
        self.write("kexat-sys", "lib.rs", SYS, "[features]\nsqlite = []\nseam = []\n")
        for program, feature in programs.items():
            features = f'"{feature}"' if feature else ""
            self.write(program, "main.rs", f"fn main() {{ {CALLS[feature]} }}\n", f'[dependencies]\nkexat-sys = {{ path = "../kexat-sys", features = [{features}] }}\n')
        (self.root / "Cargo.toml").write_text(f'[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n{profile}')
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.root, check=True, capture_output=True, timeout=60)
        done = subprocess.run([sys.executable, "-I", SCRIPT, "cargo"], cwd=self.root, capture_output=True, text=True, timeout=300)
        return done.returncode, [line.removeprefix("::error::").strip('"') for line in done.stdout.splitlines()]

    def test_only_the_core_may_hold_sqlite(self):
        """The workspace build would give both programs the feature. Built one by one, only the one that asks for it has it."""
        self.assertEqual(self.result({"kexatd": "sqlite", "kexat": ""}), (0, ["No program holds SQLCipher or test code that it may not hold."]))

    def test_a_symbol_of_sqlite_is_refused(self):
        self.assertEqual(self.result({"kexat": "sqlite"}), (1, ["kexat: it holds a symbol of SQLite or SQLCipher"]))

    def test_the_test_code_is_refused_in_the_core_too(self):
        self.assertEqual(self.result({"kexatd": "seam"}), (1, ["kexatd: it holds the code that a test starts SQLite with"]))

    def test_a_program_without_symbols_is_not_judged(self):
        code, lines = self.result({"kexat": "sqlite"}, '[profile.dev]\nstrip = "symbols"\n')
        # A tool of macOS leaves the names that the loader needs, so the check can still find what the program holds.
        self.assertIn(code, (1, 2))
        self.assertNotIn("No program", lines[0])

    def test_a_library_that_the_program_loads_is_refused(self):
        def rustc(*words):
            subprocess.run(["rustc", "--edition", "2024", "-L", self.root, *words], cwd=self.root, check=True, capture_output=True, timeout=120)

        Path(self.root, "library.rs").write_text('#[unsafe(no_mangle)]\npub extern "C" fn start() {}\n')
        Path(self.root, "program.rs").write_text('#[link(name = "sqlite3")]\nunsafe extern "C" { safe fn start(); }\nfn main() { start(); }\n')
        rustc("--crate-type", "cdylib", "--crate-name", "sqlite3", "library.rs")
        rustc("program.rs")
        found = list(check_programs.check_program("kexat", self.root / "program"))
        self.assertEqual(len(found), 1, found)
        self.assertRegex(found[0], "^kexat: it loads .*libsqlite3")
        self.assertEqual(list(check_programs.check_program("kexatd", self.root / "program")), [])

    def test_no_words_for_cargo_is_an_error(self):
        done = subprocess.run([sys.executable, "-I", SCRIPT], capture_output=True, timeout=60)
        self.assertEqual(done.returncode, 2)


if __name__ == "__main__":
    unittest.main()
