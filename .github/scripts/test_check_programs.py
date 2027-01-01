"""Tests of check_programs.py, and of try_wrong_programs.py, which makes wrong builds of the real programs. Each case here builds small programs, which need no package from outside."""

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
# In place of the module on the allocator, which the file for the start calls.
ALLOCATOR = """
#[cfg(feature = "sqlite-test-allocator")]
mod kexat_sqlite_test_allocator {
    #[inline(never)]
    pub fn start_begins() { std::hint::black_box(0); }
    #[inline(never)]
    pub fn close() { std::hint::black_box(0); }
}
"""
CALL = "fn main() { std::process::exit(i32::from(kexat_sys::start_sqlite())) }\n"


class Programs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def found(self, kexat="fn main() {}\n", features="", profile="", allocator=ALLOCATOR, ask=lambda: check_programs.check(["cargo"])):
        """Make the two programs with the release profile of Kexat and return what the check, or another question, says. `kexatd` always starts SQLite."""
        release = "".join(f"{key} = {str(value).lower() if isinstance(value, bool) else repr(value)}\n" for key, value in tomllib.loads((ROOT / "Cargo.toml").read_text())["profile"]["release"].items())
        self.write("Cargo.toml", f'[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n[profile.release]\n{release}{profile}')
        self.package("kexat-sys", "lib.rs", SQLITE + allocator + (ROOT / "crates/kexat-sys/src/sqlite.rs").read_text(), "[features]\nsqlite = []\nsqlite-start-seam = []\nsqlite-test-allocator = []\n")
        needs = f'[dependencies]\nkexat-sys = {{ path = "../kexat-sys"{features and f", features = [{features}]"} }}\n'
        self.package("kexat", "main.rs", kexat, needs)
        self.package("kexatd", "main.rs", CALL, needs)
        with contextlib.chdir(self.root):
            subprocess.run(["cargo", "generate-lockfile", "--offline"], check=True, capture_output=True, timeout=60)
            return ask()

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

    def exit_of(self, script, *cargo):
        """Run a script as CI does, in the current folder, and return its exit code and what it prints."""
        done = subprocess.run([sys.executable, "-I", ROOT / ".github/scripts" / script, *cargo], stdout=subprocess.PIPE, text=True, timeout=300)
        return done.returncode, done.stdout

    def test_the_exit_code_says_what_the_check_found(self):
        def ask():
            return self.exit_of("check_programs.py", "cargo")

        self.assertEqual(self.found(ask=ask), (0, "No program holds SQLCipher or test code that it may not hold.\n"))
        self.assertEqual(self.found(kexat=CALL, ask=ask), (1, '::error::"kexat: it holds a symbol of SQLite or SQLCipher"\n'))

    def test_the_wrong_builds_follow_the_settings_of_the_checkout_and_leave_its_programs_alone(self):
        """Cargo and rustup look for their settings from the folder in which Cargo starts. The words that start it here refuse a folder without them."""
        for name in ("rust-toolchain.toml", ".cargo/config.toml"):
            self.write(name, (ROOT / name).read_text())
        self.write("target/release/kexatd", "the right program")
        cargo = ("sh", "-c", 'test -f rust-toolchain.toml && test -f .cargo/config.toml && exec cargo "$@"', "cargo")
        self.assertEqual(self.found(ask=lambda: self.exit_of("try_wrong_programs.py", *cargo)), (0, "Every wrong program is refused.\n"))
        self.assertEqual([path.relative_to(self.root).as_posix() for path in self.root.glob("target/**/kexat*")], ["target/release/kexatd"])
        self.assertEqual((self.root / "target/release/kexatd").read_text(), "the right program")

    def test_a_wrong_program_that_passes_is_reported(self):
        """Test code that the compiler puts into its caller leaves no name behind."""
        found = self.found(allocator=ALLOCATOR.replace("never", "always"), ask=lambda: self.exit_of("try_wrong_programs.py", "cargo"))
        self.assertEqual(found, (1, '::error::"check_programs.py does not refuse kexatd with the feature sqlite-test-allocator"\n'))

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
