"""Tests of check_compiler_commands.py, with made-up output of Cargo in the form that the build of a release has."""

import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check_compiler_commands.py")
RUSTC = "rustc"
CARGO_HOME = "/home/user/cargo-home"
PACKAGES = f"{CARGO_HOME}/registry/src/index.crates.io-1949cf8c6b5b557f"
VERSION = "release: 1.90.0\ncommit-hash: " + "a" * 40 + "\n"
SETTINGS = ("opt-level=3", "panic=abort", "codegen-units=1")
AEAD, SHA1, BUILD, PROGRAM, SQLITE, OBJECT = "1" * 16, "2" * 16, "3" * 16, "4" * 16, "7" * 16, "8" * 16


def command(source, name, kind, number, *more, settings=SETTINGS):
    """One line of Cargo for a command of the compiler."""
    level = "".join(f"-C {setting} " for setting in settings)
    return (
        f"     Running `{RUSTC} --crate-name {name} --edition=2024 {source} --error-format=json --json=artifacts --diagnostic-width=120 --crate-type {kind} "
        f"--emit=dep-info,link {level}-C embed-bitcode=no -C metadata={number} -C extra-filename=-{number} --out-dir {out(name, number)} "
        f"-L dependency={out('aead', AEAD)} {' '.join(more)}`\n"
    )


def out(name, number):
    """The folder for what one command builds."""
    return f"CHECKOUT/target/release/build/{name}/{number}/out"


def running(*words):
    """One line that a build script leaves for a program it starts."""
    return "running: " + " ".join(f'"{word}"' for word in words) + "\n"


def output(folder, aead=(), sha1=("--cfg 'sha1_backend=\"soft\"'",), program=(), **options):
    """The whole output of a build with three outside packages, two build scripts and one program."""
    text = VERSION + VERSION + "   Compiling aead v0.6.1\n"
    text += command(f"{PACKAGES}/aead-0.6.1/src/lib.rs", "aead", "lib", AEAD, "--cfg 'feature=\"alloc\"'", "--cap-lints allow", *aead, **options)
    text += command(f"{PACKAGES}/sha1-0.11.0/src/lib.rs", "sha1", "lib", SHA1, "--cfg 'feature=\"zeroize\"'", *sha1)
    text += command(f"{PACKAGES}/sha1-0.11.0/build.rs", "build_script_build", "bin", BUILD, *sha1, settings=())
    text += f"     Running `{out('sha1', BUILD)}/build_script_build`\n"
    text += command(f"{PACKAGES}/libsqlite3-sys-0.37.0/src/lib.rs", "libsqlite3_sys", "lib", SQLITE, f"-L native={out('libsqlite3-sys', BUILD)}", "-l static=sqlcipher")
    externs = [f"--extern {name}={out(name, number)}/lib{name}-{number}.rmeta" for name, number in (("aead", AEAD), ("sha1", SHA1), ("libsqlite3_sys", SQLITE))]
    text += command("crates/kexat/src/main.rs", "kexat", "bin", PROGRAM, *(extern.replace("build/libsqlite3_sys", "build/libsqlite3-sys") for extern in externs), *program)
    text += "    Finished `release` profile [optimized] target(s) in 1.00s\n"
    folder_of_c = out("libsqlite3-sys", BUILD)
    text += running("cc", "-E", f"{folder_of_c}/123detect_compiler_family.c") + running("cc", "-?") + running("cc", "--version")
    text += running("xcrun", "--show-sdk-version", "--sdk", "macosx")
    text += running(
        *("cc", "-O3", "-ffunction-sections", "-fPIC", "--target=arm64-apple-macosx", "-mmacosx-version-min=15.5", "-w", "-DFIRST=2", "-UFIRST", "-DFIRST=3"),
        *("-o", f"{folder_of_c}/{OBJECT}-sqlcipher.o", "-c", f"{PACKAGES}/sqlcipher-src-1.0.0+a-1/sqlcipher/sqlcipher.c"),
    )
    text += running("ar", "cqD", f"{folder_of_c}/libsqlcipher.a", f"{folder_of_c}/{OBJECT}-sqlcipher.o") + running("ar", "s", f"{folder_of_c}/libsqlcipher.a")
    return text.replace("build/libsqlite3_sys", "build/libsqlite3-sys").replace("CHECKOUT", str(folder))


class CompilerCommands(unittest.TestCase):
    """What the check accepts, refuses and names."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name).resolve()
        (self.folder / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.90.0"\n')

    def run_check(self, text, argument="record.txt"):
        """The exit code and the output of the check."""
        done = subprocess.run([sys.executable, "-I", "-B", SCRIPT, argument], input=text, cwd=self.folder, env={"CARGO_HOME": CARGO_HOME}, capture_output=True, text=True, check=False)
        self.raw = done.stdout + done.stderr
        return done.returncode, re.sub(r'^::error::(".*")$', lambda match: "::error::" + json.loads(match[1]), done.stdout, flags=re.M) + done.stderr

    def record(self, text):
        """Record the build as the check prints it."""
        code, said = self.run_check(text)
        self.assertEqual(code, 1, said)
        (self.folder / "record.txt").write_text(said.split("The record that fits this build:\n")[1].split("End of the record.")[0])

    def test_a_recorded_build_passes_in_any_order_and_width(self):
        text = output(self.folder)
        self.record(text)
        self.assertEqual(self.run_check(text), (0, "All 6 commands are as recorded.\n"))
        self.assertEqual(self.run_check(text.replace("--diagnostic-width=120 ", ""))[0], 0)
        lines = text.splitlines(keepends=True)
        lines[5], lines[6] = lines[6], lines[5]
        self.assertEqual(self.run_check("".join(lines))[0], 0)

    def test_the_setting_for_sha1_may_stand_in_every_command(self):
        text = output(self.folder, aead=["--cfg 'sha1_backend=\"soft\"'"])
        self.record(text)
        self.assertEqual(self.run_check(text)[0], 0)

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
            (text.replace("aead-0.6.1/src/lib.rs", "aead-0.6.1/src/other.rs"), "now <packages>/aead-0.6.1/src/other.rs"),
            (text.replace("--edition=2024 ", "").replace("--cap-lints allow", "--cap-lints allow --edition=2024"), "aead 0.6.1 (lib): the same arguments in another order"),
            (text.replace("--cap-lints allow", "--cap-lints warn"), "aead 0.6.1 (lib): no longer --cap-lints allow; now --cap-lints warn"),
            (text.replace(AEAD, "5" * 16), "5 more commands differ only in hashes"),
            (text.replace('"-DFIRST=3" ', ""), " -DFIRST=2 -UFIRST -o"),
            (text.replace('"-UFIRST" "-DFIRST=3"', '"-DFIRST=3" "-UFIRST"'), " -DFIRST=2 -DFIRST=3 -UFIRST -o"),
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

    def check_that_it_is_refused(self, text, part):
        """The check names the part and does not pass, also when the build is recorded."""
        (self.folder / "record.txt").unlink(missing_ok=True)
        self.record(text)
        code, said = self.run_check(text)
        self.assertEqual(code, 1, said)
        self.assertIn(part, said)
        self.assertNotIn("not as recorded", said)

    def test_an_argument_file_or_another_value_is_refused(self):
        other = f"--extern aead=/tmp/other/libaead-{AEAD}.rlib"
        elsewhere = f"--extern aead=CHECKOUT/target/release/build/sha1/{SHA1}/out/libaead-{AEAD}.rlib"
        unknown = f"--extern aead=CHECKOUT/target/release/build/aead/{'9' * 16}/out/libaead-{'9' * 16}.rlib"
        for argument in ("--cap-lints @/tmp/file", "-L @/tmp/file", "-L native=/tmp/other", "-l static=other", "--check-cfg @/tmp/file", "--remap-path-prefix @/tmp/file"):
            with self.subTest(argument):
                self.check_that_it_is_refused(output(self.folder, program=[argument]), f"does not name the argument {argument}")
        for argument in ("--extern aead=/tmp/other/libaead.rlib", "--extern aead", other):
            with self.subTest(argument):
                self.check_that_it_is_refused(output(self.folder, program=[argument]), f"does not name the argument {argument}")
        for argument in (elsewhere, unknown):
            with self.subTest(argument):
                self.check_that_it_is_refused(output(self.folder, program=[argument]), "no command of this build makes the library")

    def test_another_compiler_or_source_folder_is_refused(self):
        text = output(self.folder)
        for changed, part in (
            (text.replace("`rustc ", "`/tmp/other/bin/rustc ", 1), "aead 0.6.1 (lib): it starts another compiler, /tmp/other/bin/rustc"),
            (text.replace(f"{PACKAGES}/aead", "/tmp/other/registry/src/index.crates.io-1949cf8c6b5b557f/aead"), "its source is neither in"),
            (text.replace(f"{PACKAGES}/aead", f"{CARGO_HOME}/registry/src/other-1949cf8c6b5b557f/aead"), "its source is neither in"),
            (text.replace("crates/kexat/src/main.rs", "crates/../other/main.rs"), "its source is neither in"),
            (output(self.folder, sha1=()).replace(f"{PACKAGES}/sha1-0.11.0/", f"{self.folder}/vendor/sha1/"), 'the argument --cfg sha1_backend="soft" is missing'),
        ):
            with self.subTest(part):
                self.check_that_it_is_refused(changed, part)

    def test_the_folders_may_be_remapped_and_the_record_holds_how(self):
        for form in ("--remap-path-prefix={}=/kexat", "--remap-path-prefix {}=/kexat"):
            with self.subTest(form):
                (self.folder / "record.txt").unlink(missing_ok=True)
                self.record(output(self.folder, program=[form.format(self.folder)]))
                self.assertEqual(self.run_check(output(self.folder, program=[form.format(self.folder)]))[0], 0)
                self.assertIn("<checkout>=/kexat", (self.folder / "record.txt").read_text())
                code, said = self.run_check(output(self.folder, program=[form.format("/other")]))
                self.assertEqual(code, 1, said)
                self.assertIn("/other=/kexat", said)

    def test_a_cfg_counts_only_for_the_package_whose_build_script_sets_it(self):
        text = output(self.folder, aead=["--cfg fast"])
        for package in ("aead", "sha1"):
            for form in ("cargo:", "cargo::"):
                with self.subTest(f"{package} {form}"):
                    whole = text + f"target/release/build/{package}/{BUILD}/output:{form}rustc-cfg=fast\n"
                    if package != "aead":
                        self.check_that_it_is_refused(whole, "aead 0.6.1 (lib): item 5 does not name the argument --cfg fast")
                    else:
                        (self.folder / "record.txt").unlink(missing_ok=True)
                        self.record(whole)
                        self.assertEqual(self.run_check(whole)[0], 0)

    def test_a_build_script_in_another_file_is_no_program(self):
        script = command(f"{PACKAGES}/foo-1.0.0/build/main.rs", "build_script_main", "bin", "6" * 16, settings=()).replace("CHECKOUT", str(self.folder))
        text = output(self.folder).replace("    Finished", script + "    Finished")
        self.record(text)
        self.assertEqual(self.run_check(text)[0], 0)

    def test_sqlcipher_is_the_only_c_file_and_only_where_it_is_used(self):
        text = output(self.folder)
        compiling = next(line for line in text.splitlines(keepends=True) if '"-c"' in line)
        started = "a build script starts something else"
        for changed, part in (
            (text + running("cc", "-c", "/tmp/other.c"), started),
            (text + running("cc", "--compile", "/tmp/other.c"), started),
            (text + running("ar", "cq", f"{self.folder}/target/release/build/libsqlite3-sys/{BUILD}/out/libsqlcipher.a", "/tmp/other.o"), started),
            (text + "running: \n", started),
            (text.replace('"-c" ', '"-c" "/tmp/other.c" '), started),
            (text.replace('"-w" ', '"-w" "@/tmp/file" '), started),
            (text.replace('"-w" ', '"-w" "-I/tmp/other" '), started),
            (text.replace('"cc" "-O3"', '"other-cc" "-O3"'), started),
            (text.replace("sqlcipher/sqlcipher.c", "sqlcipher/other.c"), started),
            (text.replace(f"{PACKAGES}/sqlcipher-src", "/tmp/other/registry/src/any/sqlcipher-src"), started),
            (text + compiling, "compiles SQLCipher 2 times and has to do it 1 times"),
            (text.replace(compiling, ""), "compiles SQLCipher 0 times and has to do it 1 times"),
        ):
            with self.subTest(part):
                self.check_that_it_is_refused(changed, part)
        without = "".join(line for line in text.splitlines(keepends=True) if not line.startswith("running:") and "libsqlite3-sys-0.37.0" not in line)
        without = re.sub(r"--extern libsqlite3_sys=[^ `]+", "", without)
        self.check_that_it_is_refused(without + compiling, "compiles SQLCipher 1 times and has to do it 0 times")
        (self.folder / "record.txt").unlink()
        self.record(without)
        self.assertEqual(self.run_check(without), (0, "All 4 commands are as recorded.\n"))

    def test_a_damaged_record_is_no_changed_build(self):
        text = output(self.folder)
        self.record(text)
        record = self.folder / "record.txt"
        kept = record.read_text()
        for damage in ("\n", "rustc\n", "rustc 'open\n"):
            with self.subTest(damage):
                record.write_text(kept + damage)
                self.assertEqual(self.run_check(text)[0], 2)

    def test_text_of_a_build_is_no_command_for_the_runner(self):
        text = output(self.folder)
        self.record(text)
        for changed in (text.replace("-DFIRST=2", "-DFIRST=##[add-mask]a"), text.replace("aead-0.6.1/src", "aead-0.6.1/##[add-mask]a"), text.replace("release: 1.90.0", "release: ##[add-mask]a", 1)):
            code, said = self.run_check(changed)
            self.assertEqual(code, 2, said)
            self.assertNotIn("##[", self.raw)

    def test_it_does_not_decide_on_other_output(self):
        text = output(self.folder)
        for other in (
            "",
            text.replace("Finished", "Stopped"),
            text.replace("`release`", "`dev`"),
            text.replace("   Compiling aead", "       Fresh aead"),
            text.replace(VERSION, "", 1),
            text.replace("release: 1.90.0", "release: 1.91.0", 1),
            text.replace("`rustc", "`/tmp/wrapper"),
            text.replace("`rustc", "`/tmp/wrapper rustc", 1),
            text.replace("--cap-lints allow", "--sysroot /tmp/other"),
            text.replace(" --crate-type bin", " --crate-type lib"),
        ):
            with self.subTest(other[:60]):
                self.assertEqual(self.run_check(other)[0], 2)

    def test_features_are_printed_for_the_outside_packages(self):
        text = output(self.folder)
        tests = f"       Fresh aead v0.6.1\n     Running `{self.folder}/target/release/deps/known_answers-1 --quiet`\n     Running `rustdoc --edition=2024 --test crates/kexat/src/lib.rs`\n" + text.replace('feature=\"alloc\"', 'feature=\"dev\"')
        self.assertEqual(self.run_check(text, "features"), (0, "aead v0.6.1 [alloc]\nlibsqlite3-sys v0.37.0 []\nsha1 v0.11.0 []\nsha1 v0.11.0 [zeroize]\n"))
        self.assertEqual(self.run_check(text + tests, "features"), (0, "aead v0.6.1 [alloc]\naead v0.6.1 [dev]\nlibsqlite3-sys v0.37.0 []\nsha1 v0.11.0 []\nsha1 v0.11.0 [zeroize]\n"))
        self.assertEqual(self.run_check(text + tests)[0], 2)
        for other in (
            text.replace("`rustc", "`/tmp/wrapper rustc", 1),
            text.replace("`rustc", "`/tmp/other/bin/rustc", 1),
            text.replace(f"{PACKAGES}/aead", "/tmp/other/aead"),
            text + "     Running `/tmp/other/target/release/deps/known_answers-1`\n",
        ):
            self.assertEqual(self.run_check(other, "features")[0], 2)


if __name__ == "__main__":
    unittest.main()
