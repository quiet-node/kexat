"""Tests of the check of the compiler commands. Every command here is made up."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import check_compiler_commands as check

COMMIT = "ab" * 20
OTHER_COMMIT = "cd" * 20
COMMON = "--error-format=json --json=artifacts,future-incompat"
OPTIMISED = "-C opt-level=3 -C panic=abort -C embed-bitcode=no -C codegen-units=1"
ROWS = {("sha1", "0.11.0"): {"Features": "none"}, ("zeroize", "1.9.2"): {"Features": "alloc, derive"}}


def versions(release="1.100.1", commit=COMMIT, cargo="1.100.1"):
    """Return what Cargo and the compiler print about themselves."""
    return f"cargo {cargo} (x 2026-11-05)\nrelease: {cargo}\ncommit-hash: {OTHER_COMMIT}\nrustc {release} (x 2026-11-25)\nbinary: rustc\ncommit-hash: {commit}\nrelease: {release}\n"


class CompilerCommands(unittest.TestCase):
    """Runs the check in a made-up checkout, with the output of three made-up builds."""

    def setUp(self):
        """Write a checkout whose record holds the builds of `self.logs`."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.packages = self.top / "home/registry/src/index"
        self.packages.mkdir(parents=True)
        (self.top / ".github").mkdir()
        (self.top / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.100.1"\n')
        self.logs = {name: self.log(name) for name in ("kexat", "kexatd", "vectors")}
        self.versions = versions()
        code, output = self.run_check(record=check.write("1.100.1", COMMIT, {"kexat": ["rustc x"], "kexatd": ["rustc x"]}))
        self.assertEqual(code, 3, output)
        self.record = output.split("The new record:\n")[1][:-1]

    def log(self, name):
        """Return what Cargo prints for one build: a library, a build script with its run, and the program or the test."""
        out = f"{self.top}/{name}/release/build"
        last = f"--test {OPTIMISED}" if name == "vectors" else f"--crate-type bin {OPTIMISED}"
        return "".join(f"   Compiling {name} v0.1.0\n" if line is None else f"     Running `{line}`\n" for line in (
            f"rustc --crate-name zeroize --edition=2024 {self.packages}/zeroize-1.9.2/src/lib.rs {COMMON} --crate-type lib --emit=dep-info,metadata,link {OPTIMISED} --cfg 'feature=\"alloc\"' --cfg 'feature=\"derive\"' "
            f"--check-cfg 'cfg(feature, values(\"alloc\"))' -C metadata=0a -C extra-filename=-0a --out-dir {out}/zeroize/0a/out --cap-lints warn",
            None,
            f"rustc --crate-name build_script_build --edition=2024 crates/{name}/build.rs {COMMON} --crate-type bin --emit=dep-info,link -C embed-bitcode=no -C debug-assertions=off -C metadata=0b --out-dir {out}/b/0b/out",
            f"{out}/b/0b/build-script-build",
            f"CARGO=/x/cargo CARGO_PKG_DESCRIPTION='two\nlines' rustc --crate-name {name} --edition=2024 crates/{name}/src/main.rs {COMMON} {last} --emit=dep-info,link -C metadata=0c --diagnostic-width=90 --out-dir {out}/{name}/0c/out "
            f"-L dependency={out}/zeroize/0a/out --extern zeroize={out}/zeroize/0a/out/libzeroize-0a.rlib -L native={out}/b/0b/out -l static=x",
        ))

    def run_check(self, record=None):
        """Run the check on `self.logs` and return its exit code and output."""
        if record is not None:
            (self.top / check.RECORD).write_text(record)
        (self.top / "versions").write_text(self.versions)
        arguments = [str(self.top / "versions"), str(self.top / "home")]
        for name, log in self.logs.items():
            (self.top / f"{name}.txt").write_text(log)
            arguments += [name, str(self.top / f"{name}.txt"), str(self.top / name)]
        output = io.StringIO()
        with mock.patch.object(Path, "cwd", return_value=self.top), mock.patch.object(check, "read_lists", return_value=({"Product": ROWS}, [])), contextlib.redirect_stdout(output):
            return check.main(arguments), output.getvalue()

    def replaced(self, name, old, new):
        """Change one build, run the check against the record and return its exit code and output."""
        before = self.logs[name]
        self.assertIn(old, before)
        self.logs[name] = before.replace(old, new)
        result = self.run_check(self.record)
        self.logs[name] = before
        return result

    def test_the_same_commands_are_equal_to_the_record(self):
        self.assertEqual(self.run_check(self.record)[0], 0)

    def test_what_the_comparison_skips_changes_nothing(self):
        self.assertEqual(self.replaced("kexatd", "--diagnostic-width=90 ", "")[0], 0)
        self.assertEqual(self.replaced("kexatd", f"-L dependency={self.top}/kexatd/release/build/zeroize/0a/out ", "")[0], 0)
        # The record holds no path of the machine.
        self.assertNotIn(str(self.top), self.record)

    def test_a_difference_is_named_and_has_its_own_exit_code(self):
        for name, old, new, named in (
            ("kexat", "-C metadata=0c", "-C metadata=0d", "metadata=0d"),
            ("kexatd", " -l static=x", "", "static=x"),
            ("kexatd", "--cap-lints warn", "--cap-lints allow", "allow"),
            ("kexat", "crates/kexat/src/main.rs", "crates/kexat/src/other.rs", "only in the record"),
            ("kexat", f"{OPTIMISED} --emit=dep-info,link", f"--emit=dep-info,link {OPTIMISED}", "another order"),
        ):
            with self.subTest(old):
                code, output = self.replaced(name, old, new)
                self.assertEqual(code, 3, output)
                self.assertIn("::warning::", output)
                self.assertIn(named, output.split("The new record:")[0])

    def test_the_build_of_the_tests_has_no_record(self):
        self.assertEqual(self.replaced("vectors", "-C metadata=0c", "-C metadata=0d")[0], 0)

    def test_an_argument_that_the_adr_does_not_name_is_refused_in_every_build(self):
        last = " --diagnostic-width=90"
        for argument in (
            "-C target-cpu=native", "-C opt-level=2", "-C debug-assertions=on", "-C overflow-checks=on", "-C linker=/x", "-C link-arg=-x", "--cfg getrandom_backend=\\\"custom\\\"", "--cfg other",
            "-Z x", "@file", "-Copt-level=0", "-O", "-l dylib=x", "-L native=/outside", "-L /outside", "--extern x=/outside/x.rlib", "--sysroot /x", "--print cfg", "crates/second/src/lib.rs", "--crate-name second",
        ):
            for name in self.logs:
                with self.subTest(argument, name=name):
                    code, output = self.replaced(name, last, f"{last} {argument}")
                    self.assertEqual(code, 1, output)
                    self.assertIn("does not name", output)

    def test_the_arguments_that_the_adr_names_are_allowed(self):
        code, output = self.replaced("kexatd", " --diagnostic-width=90", ' --print link-args --remap-path-prefix /a=b --cfg sha1_backend=\\"soft\\"')
        self.assertEqual(code, 3, output)

    def test_what_goes_into_a_program_is_optimised(self):
        for name in self.logs:
            for crate in ("zeroize", name):
                with self.subTest(name, crate=crate):
                    log = self.logs[name]
                    at = log.index(f"--crate-name {crate} ")
                    self.logs[name] = log[:at] + log[at:].replace("-C opt-level=3 ", "", 1)
                    code, output = self.run_check(self.record)
                    self.logs[name] = log
                    self.assertEqual(code, 1, output)
                    self.assertIn(f"{name}: {crate}: this goes into a program and has no opt-level=3", output.replace("\\", ""))

    def test_the_features_are_those_of_the_list_in_both_directions(self):
        for new in ("", "--cfg 'feature=\"derive\"' --cfg 'feature=\"serde\"' "):
            code, output = self.replaced("vectors", "--cfg 'feature=\"derive\"' ", new)
            self.assertEqual(code, 1, output)
            self.assertIn("other features", output)
        code, output = self.replaced("kexat", "zeroize-1.9.2/src", "zeroize-1.9.3/src")
        self.assertEqual(code, 1, output)
        self.assertIn("no row for zeroize 1.9.3", output)

    def test_sha1_has_the_setting_that_the_adr_asks_for(self):
        command = f"rustc --crate-name sha1 --edition=2024 {self.packages}/sha1-0.11.0/src/lib.rs --crate-type lib"
        log = self.logs["kexat"]
        for more, code in (("", 1), (" --cfg sha1_backend=\\\"soft\\\"", 3), (" --cfg sha1_backend=\\\"x86\\\"", 1)):
            self.logs["kexat"] = f"{log}     Running `{command}{more}`\n"
            self.assertEqual(self.run_check(self.record)[0], code, more)

    def test_a_build_without_its_program_is_refused(self):
        for name in self.logs:
            self.assertEqual(self.replaced(name, f"--crate-name {name} ", "--crate-name build_script_x ")[0], 1 if name != "vectors" else 0)
        code, output = self.replaced("vectors", "--test ", "--crate-type lib ")
        self.assertEqual(code, 1, output)

    def test_a_variable_that_cargo_does_not_set_is_refused(self):
        for name in self.logs:
            for variable in ("RUSTC_BOOTSTRAP=1", "RUSTFLAGS='-C target-cpu=native'", "CARGO_PROFILE_RELEASE_LTO=true", "OPT_LEVEL=3"):
                with self.subTest(name, variable=variable):
                    code, output = self.replaced(name, f"rustc --crate-name {name} ", f"{variable} rustc --crate-name {name} ")
                    self.assertEqual(code, 2, output)
                    self.assertIn(f"a command has the variable {variable.split('=')[0]},", output)
        script = f"`{self.top}/kexat/release/build/b/0b/build-script-build"
        self.assertEqual(self.replaced("kexat", script, script.replace("`", "`OPT_LEVEL=3 CARGO_CFG_TARGET_OS=macos "))[0], 0)
        self.assertEqual(self.replaced("kexat", script, script.replace("`", "`CC=x "))[0], 2)

    def test_a_path_that_goes_up_is_refused(self):
        cases = (("crates/kexat/src/main.rs", "crates/../outside/main.rs"), ("/zeroize-1.9.2/src/", "/zeroize-1.9.2/../evil-1.0.0/src/"), ("--extern zeroize=", "--extern zeroize=../"), ("-L native=", "-L native=.. -L native="))
        for old, new in cases:
            with self.subTest(new):
                code, output = self.replaced("kexat", old, new)
                self.assertEqual(code, 2, output)
                self.assertIn("a command names a folder by `..`", output)

    def test_a_carriage_return_makes_no_command(self):
        before = self.logs["kexat"]
        code, output = self.replaced("kexat", before, before + "[evil 1.0.0] x\r     Running `rustc --crate-name evil`\n")
        self.assertEqual(code, 2, output)
        self.assertIn("carriage return", output)

    def test_a_program_without_a_name_is_refused(self):
        code, output = self.replaced("kexat", "--crate-name kexat ", "")
        self.assertEqual(code, 1, output)
        self.assertIn("kexat: the output of Cargo does not hold the command of the program", output)

    def test_an_output_that_is_not_complete_or_starts_another_program_stops_the_check(self):
        for old, new in (
            ("   Compiling kexat v0.1.0", "       Fresh kexat v0.1.0"),
            ("`rustc --crate-name zeroize", "`/x/rustc --crate-name zeroize"),
            ("`rustc --crate-name zeroize", "`wrapper rustc --crate-name zeroize"),
            (f"{self.top}/kexat/release/build/b/0b/build-script-build", "/x/build-script-build"),
            ("Running", "Started"),
        ):
            with self.subTest(new):
                code, output = self.replaced("kexat", old, new)
                self.assertEqual(code, 2, output)

    def test_a_record_that_is_missing_or_has_another_form_stops_the_check(self):
        (self.top / check.RECORD).unlink()
        self.assertEqual(self.run_check()[0], 2)
        for record in ("", self.record + "\n", self.record.replace("[kexatd]", "[other]"), self.record.split("\n[kexatd]")[0], self.record.replace(COMMIT, "ab")):
            with self.subTest(record[-60:]):
                self.assertEqual(self.run_check(record)[0], 2)

    def test_the_toolchain_is_the_pinned_one_and_the_one_of_the_record(self):
        for text, code in ((versions(commit=OTHER_COMMIT), 1), (versions(release="1.100.2"), 1), (versions(cargo="1.100.2"), 1), (versions().replace("rustc 1", "other 1"), 2), ("", 2)):
            with self.subTest(text):
                self.versions = text
                self.assertEqual(self.run_check(self.record)[0], code)
        self.versions = versions()
        code, output = self.run_check(self.record.replace("rustc 1.100.1", "rustc 1.100.0"))
        self.assertEqual(code, 3)
        self.assertIn("the record is of the compiler 1.100.0", output)

    def test_no_line_of_the_output_is_a_command_for_the_runner(self):
        code, output = self.replaced("kexat", "'cfg(feature, values(\"alloc\"))'", "'cfg(feature, values(\"##[add-path]x\"))'")
        self.assertEqual(code, 3)
        self.assertNotIn("##[", output)

    def test_the_builds_are_the_three_that_the_job_makes(self):
        self.logs.pop("vectors")
        self.assertEqual(self.run_check(self.record)[0], 2)


class TheRecord(unittest.TestCase):
    """Looks at the record of the repository."""

    def test_the_record_has_the_form_that_the_check_reads(self):
        root = Path(__file__).resolve().parents[2]
        release, _, builds = check.read((root / check.RECORD).read_text(encoding="utf-8"))
        self.assertIn(f'channel = "{release}"', (root / "rust-toolchain.toml").read_text(encoding="utf-8"))
        for name, lines in builds.items():
            self.assertTrue(any(f"--crate-name {name} " in line for line in lines))


if __name__ == "__main__":
    unittest.main()
