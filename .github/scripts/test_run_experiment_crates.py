"""Tests for run_experiment_crates.py in temporary git repositories, with stand-ins for rustup, rustc and cargo: no toolchain is installed and no crate is fetched or built."""

import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().with_name("run_experiment_crates.py")
ENTRIES, FOLDER, OTHER = ".github/experiment-crates.toml", "experiments/F2-S-6", "experiments/SA-S-12"
WORKSPACE = {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": "version = 4\n", f"{FOLDER}/READING.md": "record\n"}
ENTRY = f"""[[admitted]]
lock = "{FOLDER}/Cargo.lock"
lock_sha256 = "{hashlib.sha256(b"version = 4" + bytes([10])).hexdigest()}"
record = "{FOLDER}/READING.md"
record_sha256 = "{hashlib.sha256(b"record" + bytes([10])).hexdigest()}"
"""
NO_ENTRY = "no entry on main admits this lock file with this record"
STAND_IN = f"""#!{sys.executable} -I
import json, os, pathlib, sys
name = pathlib.Path(sys.argv[0]).name
with open({{log!r}}, "a") as log:
    log.write(json.dumps([[name, *sys.argv[1:]], dict(os.environ), os.getcwd()]) + chr(10))
if sys.argv[1:2] == ["generate-lockfile"]:
    pathlib.Path(sys.argv[3]).with_name("Cargo.lock").write_text("generated" + chr(10))
if sys.argv[1:2] == ["update"]:
    if sys.argv[4].startswith("broken@"):
        sys.exit(101)
    with pathlib.Path(sys.argv[3]).with_name("Cargo.lock").open("a") as lock:
        lock.write(" ".join(sys.argv[4:]) + chr(10))
"""


class Jobs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.root, self.log = self.top / "checkout", self.top / "log"
        programs = self.top / "home" / ".cargo" / "bin"
        for path in (self.root, programs, self.top / "temp"):
            path.mkdir(parents=True)
        for name in ("rustup", "rustc", "cargo"):
            (programs / name).write_text(STAND_IN.replace("{log!r}", repr(str(self.log))))
            (programs / name).chmod(0o755)
        self.git("init", "-q", "-b", "main")
        self.main = self.commit({"rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\n', ENTRIES: "# none\n"})
        self.git("update-ref", "refs/remotes/origin/main", self.main)

    def git(self, *arguments):
        environment = {"PATH": os.environ["PATH"], "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_AUTHOR_NAME": "Test Author", "GIT_COMMITTER_NAME": "Test Author",
                       "GIT_AUTHOR_EMAIL": "author@example.invalid", "GIT_COMMITTER_EMAIL": "author@example.invalid"}
        return subprocess.run(["git", "-c", "commit.gpgsign=false", *arguments], cwd=self.root, env=environment, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, files):
        """Commit the files on the checked-out branch; None deletes one and a Path makes a symbolic link."""
        for name, text in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.unlink(missing_ok=True)
            if isinstance(text, Path):
                path.symlink_to(text)
            elif text is not None:
                path.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "change")
        return self.git("rev-parse", "HEAD")

    def run_job(self, *arguments, **variables):
        environment = {"PATH": os.environ["PATH"], "HOME": str(self.top / "home"), "RUNNER_TEMP": str(self.top / "temp"), "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted", "CC": "/evil"}
        result = subprocess.run([sys.executable, "-IB", str(SCRIPT), *arguments], cwd=self.root, env=environment | variables, capture_output=True, text=True)
        return result.returncode, result.stdout + result.stderr

    def commands(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []

    def check(self, code, *expected, arguments=None, **variables):
        """Run the build job for main and the checked-out commit and compare the result; no command may have started."""
        status, output = self.run_job("build", *(arguments or (self.git("rev-parse", "origin/main"), "HEAD")), **variables)
        self.assertEqual(status, code, output)
        for line in expected:
            self.assertIn(line + "\n", output)
        self.assertEqual(self.commands(), [])

    def test_no_lock_file(self):
        self.check(0, f"{FOLDER}: not tested: there is no lock file", f"{OTHER}: not tested: there is no lock file")

    def test_without_entry(self):
        self.commit(WORKSPACE)
        self.check(1, f"{FOLDER}: not tested: {NO_ENTRY}", f"{OTHER}: not tested: there is no lock file", f"::error::{FOLDER}: the change touches the folder")
        base = self.git("rev-parse", "HEAD")
        self.commit({"docs/other.md": "text"})
        self.check(0, f"{FOLDER}: not tested: {NO_ENTRY}", arguments=(base, "HEAD"))

    def test_entry_of_the_change_has_no_effect(self):
        self.commit(WORKSPACE | {ENTRIES: ENTRY})
        self.check(1, f"{FOLDER}: not tested: {NO_ENTRY}")

    def test_entry_on_main_does_not_build_yet(self):
        self.git("update-ref", "refs/remotes/origin/main", self.commit({ENTRIES: ENTRY}))
        self.git("checkout", "-q", "-b", "change", self.main)
        self.commit(WORKSPACE)
        self.check(1, f"{FOLDER}: an entry on main admits the lock file", f"::error::{FOLDER}: this script does not build yet")

    def test_change_removes_the_entry(self):
        self.git("update-ref", "refs/remotes/origin/main", self.commit(WORKSPACE | {ENTRIES: ENTRY}))
        self.commit({ENTRIES: "# none\n"})
        self.check(0, f"{FOLDER}: not tested: the tested change removes the entry")

    def test_change_breaks_the_entries(self):
        for text in ("other = 1\n", None):
            self.commit({ENTRIES: text})
            self.check(1, f"::error::the change leaves {ENTRIES} missing or in another form")

    def test_symbolic_links(self):
        self.commit({f"{FOLDER}/Cargo.lock": Path("../../rust-toolchain.toml")})
        self.check(1, f"::error::{FOLDER}/Cargo.lock is not a regular file")
        self.commit({f"{FOLDER}/Cargo.lock": None, "elsewhere/Cargo.lock": "version = 4\n", OTHER: Path("../elsewhere")})
        self.check(1, f"::error::{OTHER}/Cargo.lock is not a regular file")

    def test_place_and_configuration(self):
        for variables in ({"GITHUB_ACTIONS": ""}, {"RUNNER_ENVIRONMENT": "self-hosted"}):
            self.check(1, "::error::this is not a GitHub-hosted runner", **variables)
        (self.root / ".cargo").mkdir()
        (self.root / ".cargo" / "config").touch()
        self.check(1, f"::error::Cargo configuration file: {self.root}/.cargo/config")
        (self.root / ".cargo" / "config").unlink()
        self.commit({"rust-toolchain.toml": '[toolchain]\nchannel = "stable"\n'})
        self.check(1, "::error::rust-toolchain.toml names no version number")

    def test_lock_file_job(self):
        self.commit(WORKSPACE)
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="cc@1.2.60=1.2.50 ring@0.17.15=0.17.14")
        self.assertEqual(status, 0, output)
        manifest = ["--manifest-path", f"{FOLDER}/Cargo.toml"]
        commands = self.commands()
        self.assertEqual([command for command, _, _ in commands], [
            ["rustup", "toolchain", "install", "1.100.1", "--profile", "minimal", "--no-self-update"],
            ["rustc", "-vV"],
            ["cargo", "generate-lockfile", *manifest],
            ["cargo", "update", *manifest, "cc@1.2.60", "--precise", "1.2.50"],
            ["cargo", "update", *manifest, "ring@0.17.15", "--precise", "0.17.14"],
        ])
        temporary, = (self.top / "temp").iterdir()
        home = str(self.top / "home")
        for _, environment, folder in commands:
            environment.pop("LC_CTYPE", None)  # Python itself sets it in the stand-in when no locale is given.
            self.assertEqual(environment, {"PATH": f"{home}/.cargo/bin:/usr/bin:/bin", "HOME": home, "CARGO_HOME": f"{temporary}/cargo-home", "RUSTUP_TOOLCHAIN": "1.100.1"})
            self.assertEqual(folder, str(self.root))
        written = "generated\ncc@1.2.60 --precise 1.2.50\nring@0.17.15 --precise 0.17.14\n"
        self.assertIn(f"{FOLDER}/Cargo.lock, SHA-256 {hashlib.sha256(written.encode()).hexdigest()}:\n{written}", output)

    def test_lock_file_job_stops(self):
        self.commit(WORKSPACE | {f"{OTHER}/Cargo.toml": '[package]\nname = "member"\n'})
        for variables, reason in (
            ({"WORKSPACE": "experiments", "UPDATES": ""}, "the typed workspace is not one of the two"),
            ({"WORKSPACE": FOLDER, "UPDATES": "--quiet"}, "'--quiet': not a package name"),
            ({"WORKSPACE": OTHER, "UPDATES": ""}, "the manifest has no [workspace] table of its own"),
            ({"WORKSPACE": FOLDER, "UPDATES": "", "RUNNER_ENVIRONMENT": "self-hosted"}, "this is not a GitHub-hosted runner"),
        ):
            status, output = self.run_job("lock", **variables)
            self.assertEqual((status, self.commands()), (1, []))
            self.assertIn(f"::error::{reason}\n", output)
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="broken@1.0.0=1.0.1 cc@1.0.0=1.0.1")
        self.assertEqual((status, len(self.commands())), (1, 4), output)
        self.assertNotIn("SHA-256", output)


if __name__ == "__main__":
    unittest.main()
