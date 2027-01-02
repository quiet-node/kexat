"""Tests of start_cargo.sh."""

import itertools
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "start_cargo.sh"
ADR_0013 = Path(__file__).resolve().parents[2] / "docs/adr/0013-storage-sqlcipher-value-seal.md"
SQLITE_FLAGS = (
    "-USQLITE_TEMP_STORE -DSQLITE_TEMP_STORE=3 -DSQLITE_EXTRA_INIT_MUTEXED=sqlcipher_extra_init"
    " -USQLITE_ENABLE_LOAD_EXTENSION -DSQLITE_OMIT_LOAD_EXTENSION -USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS"
    " -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -USQLITE_ENABLE_DBSTAT_VTAB"
    " -DSQLCIPHER_OMIT_DEFAULT_LOGGING -DSQLITE_MAX_COLUMN=16 -DSQLITE_MAX_EXPR_DEPTH=16"
)
# Each of these variables could change what is built or with what, and each stops the script. Names for one target are here for two targets, and with hyphens where the crate `cc` also reads that spelling.
PLANTED = (
    # Programs that Cargo, rustc or `cc` would start.
    *("RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_RUSTC", "CARGO_BUILD_RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER"),
    *("CC_aarch64_apple_darwin", "CC_aarch64-apple-darwin", "CC_x86_64-unknown-linux-gnu", "HOST_CC", "TARGET_CC", "CC_KNOWN_WRAPPER_CUSTOM", "CRATE_CC_NO_DEFAULTS"),
    *("AR", "AR_aarch64_apple_darwin", "AR_aarch64-apple-darwin", "HOST_AR", "TARGET_AR", "ARFLAGS", "RANLIB", "RANLIB_aarch64-apple-darwin", "RANLIBFLAGS", "CROSS_COMPILE"),
    *("CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER", "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER", "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"),
    *("DEVELOPER_DIR", "TOOLCHAINS", "COMPILER_PATH", "GCC_EXEC_PREFIX"),
    # Another library than the SQLCipher of the crate, or another provider. The long names are those for one target.
    *("OPENSSL_DIR", "OPENSSL_LIB_DIR", "OPENSSL_INCLUDE_DIR", "LIBSQLITE3_SYS_USE_PKG_CONFIG"),
    *("AARCH64_APPLE_DARWIN_OPENSSL_DIR", "AARCH64_APPLE_DARWIN_OPENSSL_LIB_DIR", "AARCH64_APPLE_DARWIN_OPENSSL_INCLUDE_DIR", "X86_64_UNKNOWN_LINUX_GNU_OPENSSL_DIR"),
    *("LIBRARY_PATH", "LD_LIBRARY_PATH", "LD_DYLD_PATH", "SYSROOT", "DEP_OPENSSL_INCLUDE", "LIBSQLITE3_SYS_BUNDLING"),
    *("SQLCIPHER_LIB_DIR", "SQLCIPHER_INCLUDE_DIR", "SQLCIPHER_STATIC", "SQLCIPHER_NO_PKG_CONFIG"),
    *("SQLITE3_LIB_DIR", "SQLITE3_INCLUDE_DIR", "SQLITE3_STATIC", "SQLITE3_NO_PKG_CONFIG"),
    *("PKG_CONFIG", "PKG_CONFIG_PATH", "PKG_CONFIG_PATH_aarch64_apple_darwin", "PKG_CONFIG_PATH_aarch64-apple-darwin", "HOST_PKG_CONFIG_PATH", "TARGET_PKG_CONFIG_PATH"),
    # Flags, macros and folders for the C compiler.
    *("CFLAGS", "CFLAGS_aarch64_apple_darwin", "CFLAGS_aarch64-apple-darwin", "CFLAGS_x86_64-unknown-linux-gnu", "HOST_CFLAGS", "TARGET_CFLAGS"),
    *("CPPFLAGS", "CPPFLAGS_aarch64_apple_darwin", "CPPFLAGS_aarch64-apple-darwin", "HOST_CPPFLAGS", "TARGET_CPPFLAGS"),
    *("CXX", "CXX_aarch64-apple-darwin", "CXXFLAGS", "CXXSTDLIB", "CXXSTDLIB_STATIC"),
    *("SQLITE_MAX_VARIABLE_NUMBER", "SQLITE_MAX_EXPR_DEPTH", "SQLITE_MAX_COLUMN"),
    *("CPATH", "C_INCLUDE_PATH", "CCC_OVERRIDE_OPTIONS", "SDKROOT", "MACOSX_DEPLOYMENT_TARGET"),
    *("CPLUS_INCLUDE_PATH", "OBJC_INCLUDE_PATH", "OBJCPLUS_INCLUDE_PATH", "IPHONEOS_DEPLOYMENT_TARGET", "RC_DEBUG_OPTIONS", "SOURCE_DATE_EPOCH"),
    # Flags for rustc, and a folder with descriptions of targets.
    *("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS", "RUST_TARGET_PATH"),
    # Another form of the crate `libc`.
    *("LIBC_CI", "RUST_LIBC_UNSTABLE_MUSL_V1_2_3", "RUST_LIBC_UNSTABLE_GNU_TIME_BITS"),
    # Settings of Cargo that have a variable: where the packages come from, and folders with old files.
    *("CARGO_SOURCE_CRATES_IO_REPLACE_WITH", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"),
    # Variables that the script sets itself.
    *("CC", "CLANG_NO_DEFAULT_CONFIG", "CC_ENABLE_DEBUG_OUTPUT", "LIBSQLITE3_FLAGS", "CARGO", "CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN"),
)


class StartCargo(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.checkout = self.top / "work" / "checkout"
        self.checkout.mkdir(parents=True)
        (self.checkout / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.100.1"\n')
        (self.top / "temp").mkdir()
        self.programs = self.toolchain("1.100.1-a-machine")

    def toolchain(self, name):
        """Make an installed toolchain with a stand-in for Cargo, which starts its arguments, and return its folder of programs."""
        programs = self.top / ".rustup" / "toolchains" / name / "bin"
        programs.mkdir(parents=True)
        (programs / "cargo").write_text("#!/bin/sh\necho pinned\n[ -z \"$1\" ] || exec \"$@\"\n")
        (programs / "cargo").chmod(0o755)
        return programs

    def start(self, *command, folder=None, without=None, **variables):
        env = {"PATH": os.environ["PATH"], "HOME": str(self.top), "RUNNER_TEMP": str(self.top / "temp"), "GITHUB_WORKSPACE": str(self.checkout)}
        env = {name: value for name, value in (env | variables).items() if name != without}
        return subprocess.run(["bash", str(SCRIPT), *command], cwd=folder or self.checkout, env=env, capture_output=True, text=True, timeout=60)

    def test_only_the_listed_variables_reach_the_command(self):
        """This is the recorded list of variables for every build in CI, since both jobs that build start Cargo through this script (ADR 0013, amendment of 2026-12-24, item 3, closed inputs)."""
        listed = {
            "PATH": f"{self.programs}:/usr/bin:/bin", "HOME": str(self.top), "RUSTUP_HOME": f"{self.top}/.rustup",
            "RUSTUP_TOOLCHAIN": "1.100.1", "CARGO_HOME": f"{self.top}/temp/cargo-home", "CARGO_NET_OFFLINE": "true",
            "CARGO": f"{self.programs}/cargo", "LIBSQLITE3_FLAGS": SQLITE_FLAGS, "CC_ENABLE_DEBUG_OUTPUT": "1",
            "CC": "/usr/bin/cc", "CLANG_NO_DEFAULT_CONFIG": "1", "SOURCE_DATE_EPOCH": "1798761600",
        }
        # Without the script the unknown variable arrives, so its absence below is the work of the script.
        direct = subprocess.run([self.programs / "cargo", "/usr/bin/env"], env={"UNKNOWN": "/planted"}, capture_output=True, text=True, timeout=60)
        self.assertIn("UNKNOWN=/planted", direct.stdout.splitlines())
        result = self.start("cargo", "/usr/bin/env", CARGO_NET_OFFLINE="true", UNKNOWN="/planted")
        reached = dict(line.split("=", 1) for line in result.stdout.splitlines()[1:])
        self.assertEqual(reached.pop("PWD"), str(self.checkout))  # The shell of the stand-in sets this one.
        self.assertEqual(reached, listed, result.stderr)
        self.assertIn("CARGO_NET_OFFLINE=false\n", self.start("cargo", "/usr/bin/env").stdout)

    def test_a_variable_that_could_change_the_build_stops_it(self):
        """The message holds the name alone, since a value could be private. An empty value counts too: `cc` takes an empty CC as set."""
        for name, value in itertools.product(PLANTED, ("/planted", "")):
            with self.subTest(name, value=value):
                self.refused(f"Cargo does not start, because these variables could change the build: {name}", "cargo", **{name: value})

    def test_all_such_variables_are_named_at_once(self):
        result = self.start("cargo", CFLAGS="/planted", RUSTFLAGS="/planted")
        self.assertEqual((result.returncode, result.stdout), (1, ""))
        self.assertEqual(sorted(result.stderr.split(": ")[1].split()), ["CFLAGS", "RUSTFLAGS"])

    def test_a_line_break_neither_fakes_nor_hides_a_name(self):
        self.assertEqual(self.start("cargo", UNKNOWN="x\nCFLAGS=1\nCC=2").stdout, "pinned\n")
        stopped = "Cargo does not start, because these variables could change the build: "
        self.refused(stopped + "CFLAGS", "cargo", CFLAGS="x\nUNKNOWN=1")
        self.refused(stopped + "CC_x???notice??y", "cargo", **{"CC_x\n::notice::y": "1"})

    def test_the_sqlite_flags_are_those_of_the_record(self):
        """ADR 0013 records the value in one sentence of its item 5, and each amendment that adds to it says what the value "also holds". The setting of SQLITE_TEMP_STORE takes back the one of the build script first, hence its two words."""
        text = ADR_0013.read_text()
        words = r"(`-[^`]*`(?: and `-[^`]*`)*)"
        first = re.findall(rf"The recorded value holds {words}, next to the setting for `(SQLITE_TEMP_STORE)=(3)`\.", text)
        self.assertEqual(len(first), 1)
        later = re.findall(rf"[Tt]he (?:recorded )?value of `LIBSQLITE3_FLAGS`[^.`]* also holds {words}", text)
        held, name, value = first[0]
        recorded = [f"-U{name}", f"-D{name}={value}", *" ".join((held, *later)).replace("`", "").replace(" and ", " ").split()]

        def name_of(word):
            return word[2:].split("=")[0]

        # The compiler goes by the last word about a name, so the order counts for the words of one name only. Sorting by name keeps that order.
        self.assertEqual(sorted(SQLITE_FLAGS.split(), key=name_of), sorted(recorded, key=name_of))

    def refused(self, message, *command, **variables):
        """The script stops with the message on the error output. Standard output belongs to the command."""
        result = self.start(*command, **variables)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (1, "", f"::error::{message}\n"))

    def test_it_starts_the_three_programs_and_nothing_else(self):
        tools = self.top / "temp" / "tools"
        tools.mkdir()
        for name in ("cargo-deny", "cargo-vet", "other"):
            (tools / name).write_text("#!/bin/sh\necho started\n")
            (tools / name).chmod(0o755)
        for name in ("cargo-deny", "cargo-vet"):
            self.assertEqual(self.start(f"{tools}/{name}").stdout, "started\n")
        for command in ((), ("",), ("CARGO_HOME=/x", "cargo"), ("-u", "CARGO_HOME", "cargo"), ("env", "CARGO_HOME=/x", "cargo"), ("/usr/bin/env", "cargo"), ("bash", "-c", "cargo"), (f"{self.programs}/cargo",), ("cargo-deny",), (f"{tools}/other",), (f"{tools}/../tools/cargo-deny",)):
            with self.subTest(command):
                self.refused("This script starts Cargo, cargo-deny and cargo-vet and nothing else.", *command)

    def test_a_settings_file_above_the_checkout_or_in_the_cargo_home_stops_it(self):
        own = self.checkout / ".cargo" / "config.toml"
        own.parent.mkdir()
        own.write_text("")
        self.assertEqual(self.start("cargo").returncode, 0)
        for folder, name, link in itertools.product(("work/.cargo/", ".cargo/", "temp/cargo-home/"), ("config", "config.toml"), (True, False)):
            path = folder + name
            with self.subTest(path, link=link):
                file = self.top / path
                file.parent.mkdir(parents=True, exist_ok=True)
                if link:
                    file.symlink_to("nowhere")
                else:
                    file.write_text("")
                self.refused(f"Cargo would read a settings file: {file}", "cargo")
                file.unlink()

    def test_the_current_folder_counts_unless_it_is_the_checkout(self):
        """Cargo reads the settings of the real folder, also where the shell came through a link."""
        (self.checkout / ".cargo").mkdir()
        (self.checkout / ".cargo" / "config.toml").write_text("")
        empty = self.top / "temp" / "empty"
        empty.mkdir()
        (self.top / "links").mkdir()
        links = {}
        for folder in (empty, self.checkout):
            links[folder] = self.top / "links" / folder.name
            links[folder].symlink_to(folder)
        for folder in (empty, links[empty], self.checkout, links[self.checkout]):
            self.assertEqual(self.start("cargo", folder=folder, PWD=str(folder)).stdout, "pinned\n")
        self.assertEqual(self.start("cargo", GITHUB_WORKSPACE=str(links[self.checkout])).stdout, "pinned\n")
        for place in (empty, empty.parent):
            file = place / ".cargo" / "config.toml"
            file.parent.mkdir()
            file.write_text("")
            for folder in (empty, links[empty]):
                with self.subTest(place=place, folder=folder):
                    self.refused(f"Cargo would read a settings file: {file}", "cargo", folder=folder, PWD=str(folder))
            file.unlink()

    def test_a_settings_file_above_the_home_folder_stops_it(self):
        home = self.top / "home"
        home.mkdir()
        (self.top / ".rustup").rename(home / ".rustup")
        inside = home / "checkout"
        self.checkout.rename(inside)
        (self.top / ".cargo").mkdir()
        (self.top / ".cargo" / "config.toml").write_text("")
        self.refused(f"Cargo would read a settings file: {self.top}/.cargo/config.toml", "cargo", folder=inside, HOME=str(home), GITHUB_WORKSPACE=str(inside))

    def test_a_toolchain_that_is_no_version_stops_it(self):
        (self.checkout / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "stable"\n')
        self.refused("rust-toolchain.toml names no version", "cargo")

    def test_cargo_is_the_one_of_the_pinned_toolchain(self):
        """A Cargo elsewhere, that of rustup included, is not the one that starts."""
        other = self.top / ".cargo" / "bin" / "cargo"
        other.parent.mkdir(parents=True)
        other.write_text("#!/bin/sh\necho other\n")
        other.chmod(0o755)
        self.toolchain("1.100.10-a-machine")
        self.assertEqual(self.start("cargo", PATH=f"{other.parent}:{os.environ['PATH']}").stdout, "pinned\n")

    def test_a_toolchain_that_is_missing_or_there_twice_stops_it(self):
        stopped = "The pinned toolchain is not installed, or for more than one kind of machine."
        self.toolchain("1.100.1-another-machine")
        self.refused(stopped, "cargo")
        for name in ("1.100.1-a-machine", "1.100.1-another-machine"):
            (self.top / ".rustup" / "toolchains" / name / "bin" / "cargo").unlink()
        (self.top / ".rustup" / "toolchains" / "1.100.1-another-machine" / "bin").rmdir()
        self.refused(stopped, "cargo")

    def test_a_missing_variable_of_the_job_stops_it(self):
        for name in ("RUNNER_TEMP", "GITHUB_WORKSPACE", "HOME"):
            with self.subTest(name):
                result = self.start("cargo", without=name)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")

    def test_the_exit_code_of_the_command_is_kept(self):
        self.assertEqual(self.start("cargo", "bash", "-c", "exit 7").returncode, 7)


if __name__ == "__main__":
    unittest.main()
