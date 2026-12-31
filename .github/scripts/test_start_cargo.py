"""Tests of start_cargo.sh."""

import itertools
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "start_cargo.sh"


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
        """Make an installed toolchain with a stand-in for Cargo, and return its folder of programs."""
        programs = self.top / ".rustup" / "toolchains" / name / "bin"
        programs.mkdir(parents=True)
        (programs / "cargo").write_text("#!/bin/sh\necho pinned\n")
        (programs / "cargo").chmod(0o755)
        return programs

    def start(self, *command, **variables):
        env = {"PATH": os.environ["PATH"], "HOME": str(self.top), "RUNNER_TEMP": str(self.top / "temp"), "GITHUB_WORKSPACE": str(self.checkout)}
        return subprocess.run(["bash", str(SCRIPT), *command], cwd=self.checkout, env=env | variables, capture_output=True, text=True, timeout=60)

    def test_only_the_listed_variables_reach_the_command(self):
        result = self.start("/usr/bin/env", RUSTFLAGS="-C x", CARGO_BUILD_RUSTC="x", RUSTC_WRAPPER="x", RUSTUP_TOOLCHAIN="nightly", CARGO_HOME="/x", CARGO_NET_OFFLINE="true")
        self.assertEqual(dict(line.split("=", 1) for line in result.stdout.splitlines()), {
            "PATH": f"{self.programs}:/usr/bin:/bin", "HOME": str(self.top), "RUSTUP_HOME": f"{self.top}/.rustup",
            "RUSTUP_TOOLCHAIN": "1.100.1", "CARGO_HOME": f"{self.top}/temp/cargo-home", "CARGO_NET_OFFLINE": "true",
            "CARGO": f"{self.programs}/cargo",
        }, result.stderr)
        self.assertIn("CARGO_NET_OFFLINE=false\n", self.start("/usr/bin/env").stdout)
        self.assertIn(f"CARGO_HOME={self.top}/temp/other\n", self.start("/usr/bin/env", KEXAT_CARGO_HOME="other").stdout)

    def test_a_command_that_sets_a_variable_stops_it(self):
        result = self.start("env", "CARGO_HOME=/x", "cargo")
        self.assertEqual((result.returncode, result.stdout), (1, "::error::A command sets no variable of its own.\n"))

    def test_a_settings_file_above_the_checkout_or_in_the_cargo_home_stops_it(self):
        own = self.checkout / ".cargo" / "config.toml"
        own.parent.mkdir()
        own.write_text("")
        self.assertEqual(self.start("true").returncode, 0)
        homes = {"temp/cargo-home/": {}, "temp/other/": {"KEXAT_CARGO_HOME": "other"}}
        cases = [(folder + name, variables) for folder, variables in ({"work/.cargo/": {}, ".cargo/": {}} | homes).items() for name in ("config", "config.toml")]
        for (path, variables), link in itertools.product(cases, (True, False)):
            with self.subTest(path, link=link):
                file = self.top / path
                file.parent.mkdir(parents=True, exist_ok=True)
                if link:
                    file.symlink_to("nowhere")
                else:
                    file.write_text("")
                result = self.start("echo", "started", **variables)
                self.assertEqual((result.returncode, result.stdout), (1, f"::error::Cargo settings file outside the checkout: {file}\n"))
                file.unlink()

    def test_a_toolchain_that_is_no_version_stops_it(self):
        (self.checkout / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "stable"\n')
        result = self.start("echo", "started")
        self.assertEqual((result.returncode, result.stdout), (1, "::error::rust-toolchain.toml names no version\n"))

    def test_cargo_is_the_one_of_the_pinned_toolchain(self):
        """A Cargo elsewhere, that of rustup included, is not the one that starts."""
        other = self.top / ".cargo" / "bin" / "cargo"
        other.parent.mkdir(parents=True)
        other.write_text("#!/bin/sh\necho other\n")
        other.chmod(0o755)
        self.toolchain("1.100.10-a-machine")
        self.assertEqual(self.start("cargo", PATH=f"{other.parent}:{os.environ['PATH']}").stdout, "pinned\n")

    def test_a_toolchain_that_is_missing_or_there_twice_stops_it(self):
        stopped = (1, "::error::The pinned toolchain is not installed, or for more than one kind of machine.\n")
        self.toolchain("1.100.1-another-machine")
        result = self.start("echo", "started")
        self.assertEqual((result.returncode, result.stdout), stopped)
        for name in ("1.100.1-a-machine", "1.100.1-another-machine"):
            (self.top / ".rustup" / "toolchains" / name / "bin" / "cargo").unlink()
        (self.top / ".rustup" / "toolchains" / "1.100.1-another-machine" / "bin").rmdir()
        result = self.start("echo", "started")
        self.assertEqual((result.returncode, result.stdout), stopped)

    def test_the_exit_code_of_the_command_is_kept(self):
        self.assertEqual(self.start("bash", "-c", "exit 7").returncode, 7)


if __name__ == "__main__":
    unittest.main()
