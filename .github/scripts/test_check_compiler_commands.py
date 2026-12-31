"""Tests of check_compiler_commands.py, with made-up output of Cargo."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check_compiler_commands.py")
RUSTC = "/home/user/.rustup/toolchains/1.90.0/bin/rustc"
VERSION = "release: 1.90.0\ncommit-hash: " + "a" * 40 + "\n"
SETTINGS = ("opt-level=3", "panic=abort", "codegen-units=1")
AEAD, SHA1, BUILD, PROGRAM = "1" * 16, "2" * 16, "3" * 16, "4" * 16


def command(source, name, kind, number, *more, settings=SETTINGS):
    """One line of Cargo for a command of the compiler."""
    level = "".join(f"-C {setting} " for setting in settings)
    return (
        f"     Running `{RUSTC} --crate-name {name} --edition=2024 {source} --error-format=json --json=artifacts --diagnostic-width=120 --crate-type {kind} "
        f"--emit=dep-info,link {level}-C embed-bitcode=no -C metadata={number} -C extra-filename=-{number} --out-dir CHECKOUT/target/release/deps "
        f"-L dependency=CHECKOUT/target/release/deps {' '.join(more)}`\n"
    )


def output(folder, aead=(), sha1=("--cfg 'sha1_backend=\"soft\"'",), program=(), **options):
    """The whole output of a build with two outside packages, a build script and one program."""
    packages = "/home/user/cargo-home/registry/src/index.crates.io-1949cf8c6b5b557f"
    text = VERSION + VERSION + "   Compiling aead v0.6.1\n"
    text += command(f"{packages}/aead-0.6.1/src/lib.rs", "aead", "lib", AEAD, "--cfg 'feature=\"alloc\"'", "--cap-lints allow", *aead, **options)
    text += command(f"{packages}/sha1-0.11.0/src/lib.rs", "sha1", "lib", SHA1, "--cfg 'feature=\"zeroize\"'", *sha1)
    text += command(f"{packages}/sha1-0.11.0/build.rs", "build_script_build", "bin", BUILD, *sha1, settings=())
    text += f"     Running `CHECKOUT/target/release/build/sha1-{BUILD}/build-script-build`\n"
    externs = [f"--extern aead=CHECKOUT/target/release/deps/libaead-{AEAD}.rmeta", f"--extern sha1=CHECKOUT/target/release/deps/libsha1-{SHA1}.rmeta"]
    text += command("crates/kexat/src/main.rs", "kexat", "bin", PROGRAM, *externs, *program)
    text += "    Finished `release` profile [optimized] target(s) in 1.00s\n"
    text += f'running: "cc" "--version"\nrunning: "cc" "-O3" "-DFIRST=2" "-UFIRST" "-DFIRST=3" "-o" "CHECKOUT/target/release/build/a.o" "-c" "{packages}/sqlcipher-src-1.0.0+a-1/sqlcipher/sqlcipher.c"\n'
    return text.replace("CHECKOUT", str(folder))


class CompilerCommands(unittest.TestCase):
    """What the check accepts, refuses and names."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name).resolve()
        (self.folder / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.90.0"\n')

    def run_check(self, text, argument="record.txt"):
        """The exit code and the output of the check."""
        done = subprocess.run([sys.executable, "-I", "-B", SCRIPT, argument], input=text, cwd=self.folder, capture_output=True, text=True, check=False)
        return done.returncode, done.stdout + done.stderr

    def record(self, text):
        """Record the build as the check prints it."""
        code, said = self.run_check(text)
        self.assertEqual(code, 1, said)
        (self.folder / "record.txt").write_text(said.split("The record that fits this build:\n")[1].split("End of the record.")[0])

    def test_a_recorded_build_passes_in_any_order_and_width(self):
        text = output(self.folder)
        self.record(text)
        self.assertEqual(self.run_check(text), (0, "All 4 commands and the one for SQLCipher are as recorded.\n"))
        self.assertEqual(self.run_check(text.replace("--diagnostic-width=120 ", ""))[0], 0)
        lines = text.splitlines(keepends=True)
        lines[5], lines[6] = lines[6], lines[5]
        self.assertEqual(self.run_check("".join(lines))[0], 0)

    def test_the_setting_for_sha1_may_stand_in_every_command(self):
        text = output(self.folder, aead=["--cfg 'sha1_backend=\"soft\"'"])
        self.record(text)
        self.assertEqual(self.run_check(text)[0], 0)

    def test_the_compiler_may_stand_without_its_folder(self):
        text = output(self.folder).replace(RUSTC, "rustc")
        self.record(text)
        self.assertEqual(self.run_check(text)[0], 0)
        code, said = self.run_check(output(self.folder))
        self.assertEqual(code, 1, said)
        self.assertIn(f"sha1 0.11.0 (lib): no longer rustc; now {RUSTC}", said)

    def test_a_build_without_a_record_does_not_pass(self):
        self.assertEqual(self.run_check(output(self.folder))[0], 1)

    def test_every_difference_is_named(self):
        text = output(self.folder)
        self.record(text)
        for changed, part in (
            (output(self.folder, aead=["--cfg 'feature=\"dev\"'"]), 'aead 0.6.1 (lib): now --cfg feature="dev"'),
            (text.replace("--cap-lints allow", ""), "aead 0.6.1 (lib): no longer --cap-lints allow"),
            (text.replace("aead-0.6.1", "aead-0.6.2"), "new command: aead 0.6.2 (lib)"),
            (text.replace("aead-0.6.1", "aead-0.6.2"), "command gone: aead 0.6.1 (lib)"),
            (text.replace("a" * 40, "b" * 40), "now version: rustc 1.90.0 " + "b" * 40),
            (text.replace("/home/user/.rustup", "/home/other/.rustup"), "sha1 0.11.0 (lib)"),
            (text.replace(AEAD, "5" * 16), "2 more commands differ only in hashes"),
            (text.replace('"-DFIRST=3" ', ""), "now C: cc -O3 -DFIRST=2 -UFIRST -o"),
            (text.replace('"-UFIRST" "-DFIRST=3"', '"-DFIRST=3" "-UFIRST"'), "was C: cc -O3 -DFIRST=2 -UFIRST -DFIRST=3 -o"),
            (text.replace('"cc" "-O3"', '"other-cc" "-O3"'), "now C: other-cc -O3"),
        ):
            with self.subTest(part):
                code, said = self.run_check(changed)
                self.assertEqual(code, 1, said)
                self.assertIn(part, said)

    def test_what_item_5_does_not_allow_is_refused_even_when_recorded(self):
        for options, part in (
            ({"aead": ["--cfg 'getrandom_backend=\"custom\"'"]}, "does not name the argument"),
            ({"aead": ["--cfg 'sha1_backend=\"other\"'"]}, "does not name the argument"),
            ({"aead": ["-C debug-assertions=on"]}, "does not name the argument"),
            ({"aead": ["-C overflow-checks=on"]}, "does not name the argument"),
            ({"aead": ["-C opt-level=1"]}, "does not name the argument"),
            ({"aead": ["-C target-cpu=native"]}, "does not name the argument"),
            ({"program": ["-C linker=/tmp/other"]}, "does not name the argument"),
            ({"program": ["-Zunstable-options"]}, "does not name the argument"),
            ({"sha1": []}, 'sha1 0.11.0 (lib): the argument --cfg sha1_backend="soft" is missing'),
            ({"aead": ["-C panic=unwind"]}, "does not name the argument"),
            ({"aead": ["-C codegen-units=16"]}, "does not name the argument"),
            *(({"settings": [kept for kept in SETTINGS if kept != setting]}, f"aead 0.6.1 (lib): its code goes into a program, and it is built without {setting}") for setting in SETTINGS),
        ):
            with self.subTest(options):
                (self.folder / "record.txt").unlink(missing_ok=True)
                text = output(self.folder, **options)
                self.record(text)
                code, said = self.run_check(text)
                self.assertEqual(code, 1, said)
                self.assertIn(part, said)
                self.assertNotIn("not as recorded", said)

    def test_it_does_not_decide_on_other_output(self):
        text = output(self.folder)
        for other in (
            "",
            text.replace("Finished", "Stopped"),
            text.replace("`release`", "`dev`"),
            text.replace("   Compiling aead", "       Fresh aead"),
            text.replace(VERSION, "", 1),
            text.replace("release: 1.90.0", "release: 1.91.0", 1),
            text.replace(RUSTC, "/tmp/wrapper"),
            text.replace(" --crate-type bin", " --crate-type lib"),
            text.replace('"-c"', '"-E"'),
            text + text.splitlines()[-1] + "\n",
            text + 'running: "cc" "-c" "/tmp/other.c"\n',
            text.replace("sqlcipher/sqlcipher.c", "sqlcipher/other.c"),
        ):
            with self.subTest(other[:60]):
                self.assertEqual(self.run_check(other)[0], 2)

    def test_features_are_printed_for_the_outside_packages(self):
        text = output(self.folder)
        tests = "       Fresh aead v0.6.1\n     Running `/tmp/target/release/deps/known_answers-1`\n" + text.replace('feature=\"alloc\"', 'feature=\"dev\"')
        self.assertEqual(self.run_check(text, "features"), (0, "aead v0.6.1 [alloc]\nsha1 v0.11.0 []\nsha1 v0.11.0 [zeroize]\n"))
        self.assertEqual(self.run_check(text + tests, "features"), (0, "aead v0.6.1 [alloc]\naead v0.6.1 [dev]\nsha1 v0.11.0 []\nsha1 v0.11.0 [zeroize]\n"))
        self.assertEqual(self.run_check(text + tests)[0], 2)


if __name__ == "__main__":
    unittest.main()
