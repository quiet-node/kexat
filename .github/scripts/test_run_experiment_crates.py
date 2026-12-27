"""Tests for run_experiment_crates.py in temporary git repositories, with stand-ins for rustup, rustc and cargo: no toolchain is installed and no crate is fetched or built."""

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS, MAIN = Path(__file__).resolve().parent, "refs/remotes/origin/main"
ENTRIES, FOLDER, OTHER = ".github/experiment-crates.toml", "experiments/F2-S-6", "experiments/SA-S-12"
WORKSPACE = {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": "version = 4\n", f"{FOLDER}/READING.md": "record\n"}
ENTRY = f"""[[admitted]]
lock = "{FOLDER}/Cargo.lock"
lock_sha256 = "{hashlib.sha256(b"version = 4" + bytes([10])).hexdigest()}"
record = "{FOLDER}/READING.md"
record_sha256 = "{hashlib.sha256(b"record" + bytes([10])).hexdigest()}"
"""
NOT_TESTED = "not tested for x86_64-unknown-linux-gnu and aarch64-apple-darwin"
NO_ENTRY = "no entry on main admits this lock file with this record"
LOG = re.compile(r"::stop-commands::([0-9a-f]{32})\n(.*)\n::\1::\n::endgroup::\n((?:::error::[^\n]*\n)?)", re.DOTALL)
STAND_IN = f"""#!{sys.executable} -I
import itertools, json, os, pathlib, sys
name = pathlib.Path(sys.argv[0]).name
with open({{log!r}}, "a") as log:
    log.write(json.dumps([[name, *sys.argv[1:]], dict(os.environ), os.getcwd()]) + chr(10))
print("::add-mask::" + " ".join([name, *sys.argv[1:]]), flush=True)
print("::error::a line without an end", end="", file=sys.stderr)
if sys.argv[1:2] == ["generate-lockfile"]:  # Like Cargo, it keeps the comment lines at the top of an old lock file.
    lock = pathlib.Path(sys.argv[3]).with_name("Cargo.lock")
    old = lock.read_text().splitlines() if lock.exists() else []
    lock.write_text(chr(10).join([*itertools.takewhile(lambda line: line.startswith("#"), old), "generated", ""]))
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
        self.root, self.log, self.tokens = self.top / "checkout", self.top / "log", []
        programs = self.top / "home" / ".cargo" / "bin"
        for path in (self.root, programs, self.top / "temp", self.top / "scripts"):
            path.mkdir(parents=True)
        for name in ("run_experiment_crates.py", "experiment_crates.py"):
            shutil.copy(SCRIPTS / name, self.top / "scripts")
        (self.top / "scripts" / "tomllib.py").write_text("raise SystemExit(0)  # A module beside the script must not replace one of the standard library.\n")
        for name in ("rustup", "rustc", "cargo"):
            (programs / name).write_text(STAND_IN.replace("{log!r}", repr(str(self.log))))
            (programs / name).chmod(0o755)
        self.git("init", "-q", "-b", "main")
        self.main = self.commit({"rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\n', ENTRIES: "# none\n"})
        self.git("update-ref", MAIN, self.main)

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
        """Return the exit code and the output of a job, which the runner may take no command from but the one error at the end."""
        environment = {"PATH": os.environ["PATH"], "HOME": str(self.top / "home"), "RUNNER_TEMP": str(self.top / "temp"), "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted", "CC": "/evil"}
        result = subprocess.run([sys.executable, "-IB", str(self.top / "scripts" / "run_experiment_crates.py"), *arguments], cwd=self.root, env=environment | variables, capture_output=True, text=True)
        found = LOG.fullmatch(result.stdout)
        self.assertTrue(found, result.stdout)
        self.assertEqual((result.stderr, bool(found[3])), ("", result.returncode != 0))
        self.tokens.append(found[1])
        return result.returncode, found[2] + found[3]

    def commands(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []

    def check(self, code, *expected, arguments=None, main=None, **variables):
        """Run the build job for main and the checked-out commit and compare the result; no command may have started."""
        main = self.git("rev-parse", MAIN) if main is None else main
        status, output = self.run_job("build", main, *(arguments or (main, "HEAD")), **variables)
        self.assertEqual(status, code, output)
        for line in expected:
            self.assertIn(line + "\n", output)
        self.assertEqual(self.commands(), [])

    def test_no_lock_file(self):
        self.check(0, f"{FOLDER}: {NOT_TESTED}: there is no lock file", f"{OTHER}: {NOT_TESTED}: there is no lock file")

    def test_without_entry(self):
        self.commit(WORKSPACE)
        self.check(1, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", f"{OTHER}: {NOT_TESTED}: there is no lock file", f"::error::{FOLDER}: the change touches the folder")

    def test_change_touches_the_folder(self):
        base = self.commit(WORKSPACE | {f"{FOLDER}/old.rs": "the text of a file\n", ".gitmodules": f'[submodule "x"]\n\tpath = {FOLDER}/x\n\turl = x\n\tignore = all\n'})
        for code, files in ((0, {"docs/other.md": "text"}), (0, {f"{OTHER}/new.rs": "text"}), (0, {f"{FOLDER}0/new.rs": "text"}), (0, {f"{FOLDER}\udcff/new.rs": "text"}), (1, {f"{FOLDER}/\udcff.rs": "text"}),
                            (1, {f"{FOLDER}/\u00e9.rs": "text"}), (1, {f"{FOLDER}/old.rs": None, "docs/old.rs": "the text of a file\n"})):
            with self.subTest(files):
                self.git("checkout", "-q", "--detach", base)
                self.commit(files)
                self.check(code, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", arguments=(base, "HEAD"))
        self.git("checkout", "-q", "--detach", base)
        self.git("update-index", "--add", "--cacheinfo", f"160000,{base},{FOLDER}/x")
        self.git("commit", "-q", "-m", "change")
        self.check(1, f"::error::{FOLDER}: the change touches the folder", arguments=(base, "HEAD"))

    def test_base_branch_moved_on(self):
        fork = self.commit(WORKSPACE)
        head = self.commit({"docs/other.md": "text"})
        self.git("checkout", "-q", "--detach", fork)
        base = self.commit({f"{FOLDER}/new.rs": "text"})
        self.git("merge", "-q", "--no-edit", head)
        self.check(0, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", arguments=(base, head))

    def test_only_main_itself_holds_entries(self):
        base = self.commit(WORKSPACE | {ENTRIES: ENTRY})
        self.git("tag", "origin/main")
        self.git("branch", "origin/main")
        self.git("update-ref", MAIN, base)  # The state of a push run whose commit is no longer the tip of main.
        self.check(0, f"Tested commit: {base}", f"Entries: {ENTRIES} of main at {self.main}", f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", arguments=(base, "HEAD"), main=self.main)

    def test_entry_of_the_change_has_no_effect(self):
        self.commit(WORKSPACE | {ENTRIES: ENTRY})
        self.check(1, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}")

    def test_change_removes_the_entry(self):
        self.git("update-ref", MAIN, self.commit(WORKSPACE | {ENTRIES: ENTRY}))
        head = self.commit({ENTRIES: "# none\n"})
        self.check(0, f"{FOLDER}: {NOT_TESTED}: the tested change removes the entry")
        self.commit({ENTRIES: ENTRY})
        self.check(0, f"{FOLDER}: {NOT_TESTED}: the tested change removes the entry", arguments=(MAIN, head))

    def test_change_breaks_the_entries(self):
        for text in ("other = 1\n", None, Path("#")):
            self.commit({ENTRIES: text})
            self.check(1, f"::error::the change leaves {ENTRIES} missing or in another form")

    def test_entries_are_broken_on_main(self):
        for files in ({ENTRIES: "other = 1\n"}, {ENTRIES: None, f"{ENTRIES}/folder": "text"}):
            self.git("update-ref", MAIN, self.commit(WORKSPACE | files))
            self.commit({"docs/other.md": "text"})
            self.check(0, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}")

    def test_files_are_those_of_the_commit(self):
        build = ("build", self.main, self.main, "HEAD")
        for name, job in (("rust-toolchain.toml", build), (f"{FOLDER}/Cargo.lock", build), (f"{FOLDER}/READING.md", build), (f"{FOLDER}/Cargo.toml", ("lock",))):
            self.git("checkout", "-q", "--detach", self.main)
            self.commit(WORKSPACE | {".gitattributes": f"{name} ident\n", name: "# $Id$\n"})
            (self.root / name).unlink()
            deleted = self.run_job(*job, WORKSPACE=FOLDER, UPDATES="")
            self.git("checkout", "--", name)
            for status, output in (deleted, self.run_job(*job, WORKSPACE=FOLDER, UPDATES="")):
                with self.subTest(name):
                    self.assertEqual((status, self.commands()), (1, []))
                    self.assertIn(f"::error::{name} is not the file of the tested commit\n", output)

    def test_symbolic_links(self):
        self.commit({f"{FOLDER}/READING.md": Path("nowhere"), OTHER: Path("../elsewhere")})
        self.check(0, f"{FOLDER}: {NOT_TESTED}: there is no lock file", f"{OTHER}: {NOT_TESTED}: there is no lock file")
        self.commit({"elsewhere/Cargo.lock": "version = 4\n"})
        self.check(1, f"::error::{OTHER}/Cargo.lock is reached through a symbolic link")

    def check_order(self, job, files, variables, steps, printed=""):
        """Give the checks their faults at the same time. The job must stop at the first fault, which alone is repaired, and so on until the job passes. The check of what a symbolic link hides, the text of a file or the result for a folder, gets its fault when the link is repaired."""
        self.commit(files | {".cargo/config": "", "rust-toolchain.toml": '[toolchain]\nchannel = "stable"\n'})
        variables |= {"GITHUB_ACTIONS": "", "RUNNER_ENVIRONMENT": "self-hosted"}
        for number, (end, repair) in enumerate((
            ("::error::this is not a GitHub-hosted runner", lambda: variables.update(GITHUB_ACTIONS="true")),
            ("::error::this is not a GitHub-hosted runner", lambda: variables.update(RUNNER_ENVIRONMENT="github-hosted")),
            (f"::error::Cargo configuration file: {self.root}/.cargo/config", lambda: self.commit({".cargo/config": None})),
            ("::error::rust-toolchain.toml names no version number", lambda: self.commit({"rust-toolchain.toml": None})),
            ("::error::rust-toolchain.toml names no version number", lambda: self.commit({"rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\n'})),
            *steps)):
            status, output = self.run_job(*job, **variables)
            self.assertEqual((status, self.commands()), (1, []), output)
            self.assertRegex(output, rf"\A{printed if number > 4 else ''}{re.escape(end)}\n\Z")
            repair()
        self.assertEqual(self.run_job(*job, **variables)[0], 0)

    def test_order_of_the_build_job(self):
        entries, link = self.commit({ENTRIES: ENTRY + ENTRY.replace(FOLDER, OTHER)}), Path("../../rust-toolchain.toml")
        self.git("checkout", "-q", "--detach", self.main)
        self.check_order(("build", "refs/heads/entries", "refs/heads/base", "HEAD"), {ENTRIES: None, f"{FOLDER}/Cargo.lock": link, f"{FOLDER}/READING.md": link, f"{OTHER}/Cargo.lock": link}, {}, (
            ("::error::Command '['git', 'rev-parse', '--verify', 'refs/heads/entries']' returned non-zero exit status 128.", lambda: self.git("branch", "entries", entries)),
            ("::error::Command '['git', 'merge-base', 'refs/heads/base', 'HEAD']' returned non-zero exit status 128.", lambda: self.git("branch", "base", self.main)),
            (f"::error::the change leaves {ENTRIES} missing or in another form", lambda: self.commit({ENTRIES: "# none\n"})),
            (f"::error::{FOLDER}/Cargo.lock is reached through a symbolic link", lambda: self.commit({f"{FOLDER}/Cargo.lock": "version = 4\n"})),
            (f"::error::{FOLDER}/READING.md is reached through a symbolic link", lambda: self.commit({f"{FOLDER}/READING.md": "record\n"})),
            (f"::error::{OTHER}/Cargo.lock is reached through a symbolic link", lambda: self.commit({f"{OTHER}/Cargo.lock": "version = 4\n"})),
            (f"{FOLDER}: {NOT_TESTED}: an entry on main admits the lock file\n{OTHER}: {NOT_TESTED}: {NO_ENTRY}\n::error::{OTHER}: the change touches the folder", lambda: self.commit({f"{OTHER}/READING.md": "record\n"})),
            (f"::error::{FOLDER}: this script does not build yet", lambda: self.commit({f"{FOLDER}/Cargo.lock": "other\n"})),
            (f"::error::{FOLDER}: the change touches the folder", lambda: self.commit({f"{FOLDER}/Cargo.lock": None})),
            (f"::error::{OTHER}: this script does not build yet", lambda: self.commit({f"{OTHER}/Cargo.lock": None})),
        ), printed=r"(?:fatal: .*\n|Tested commit: .*\nEntries: .*\n(?:experiments/.*\n)*?)")

    def test_order_of_the_lock_file_job(self):
        variables, manifest = {"WORKSPACE": f"{FOLDER}/.", "UPDATES": "--quiet"}, f"{FOLDER}/Cargo.toml"
        self.check_order(("lock",), {manifest: Path("nowhere"), f"{FOLDER}/Cargo.lock": Path("nowhere")}, variables, (
            ("::error::the typed workspace is not one of the two", lambda: variables.update(WORKSPACE=FOLDER)),
            ("::error::'--quiet': not a package name", lambda: variables.update(UPDATES="")),
            (f"::error::{manifest} is reached through a symbolic link", lambda: self.commit({manifest: '[package]\nname = "member"\n'})),
            ("::error::the manifest has no [workspace] table of its own", lambda: self.commit({manifest: "[workspace]\n"})),
            (f"::error::{FOLDER}/Cargo.lock is reached through a symbolic link", lambda: self.commit({f"{FOLDER}/Cargo.lock": None})),
        ))

    def test_output_of_git(self):
        (self.top / "git").write_text(f'#!/bin/sh\necho "::add-mask::text" >&2\nexec "{shutil.which("git")}" "$@"\n')
        (self.top / "git").chmod(0o755)
        self.check(0, "::add-mask::text", f"{FOLDER}: {NOT_TESTED}: there is no lock file", PATH=f"{self.top}:{os.environ['PATH']}")

    def test_errors_of_the_system_and_of_git(self):
        self.commit(WORKSPACE | {f"{FOLDER}/READING.md": None, f"{FOLDER}/READING.md/text": "text"})
        self.check(1, f"::error::[Errno 21] Is a directory: '{self.root}/{FOLDER}/READING.md'")
        self.check(1, "::error::Command '['git', 'merge-base', 'nothing', 'HEAD']' returned non-zero exit status 128.", arguments=("nothing", "HEAD"))
        self.check(1, "::error::Command '['git', 'rev-parse', '--verify', '']' returned non-zero exit status 128.", arguments=(self.main, "HEAD"), main="")

    def test_unexpected_exception(self):
        status, output = self.run_job("lock")  # Without the variable WORKSPACE.
        self.assertEqual(status, 1)
        self.assertRegex(output, r"(?s)Traceback .*KeyError: 'WORKSPACE'\n.*::error::the script failed for a reason it does not know; see the lines above\n$")

    def test_wrong_arguments(self):
        for arguments in ((), ("build", "HEAD", "HEAD"), ("lock", "HEAD"), ("other", "HEAD", "HEAD", "HEAD")):
            self.assertEqual(self.run_job(*arguments), (1, "::error::usage: run_experiment_crates.py build MAIN BASE HEAD, or run_experiment_crates.py lock\n"))
        self.assertEqual(len(set(self.tokens)), 4)

    def test_lock_file_job(self):
        self.commit(WORKSPACE | {f"{FOLDER}/Cargo.lock": "##[group]text of the branch\nversion = 4\n"})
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
        lines = [" ".join(command) for command, _, _ in commands]
        self.assertIn("".join(f"+ {line}\n::add-mask::{line}\n::error::a line without an end" for line in lines), output)
        temporary, = (self.top / "temp").iterdir()
        self.assertEqual(list(temporary.iterdir()), [])  # The stand-ins write nothing there, so the Cargo home was new and empty.
        home = str(self.top / "home")
        for _, environment, folder in commands:
            environment.pop("LC_CTYPE", None)  # Python itself sets it in the stand-in when no locale is given.
            self.assertEqual(environment, {"PATH": f"{home}/.cargo/bin:/usr/bin:/bin", "HOME": home, "CARGO_HOME": f"{temporary}/cargo-home", "RUSTUP_TOOLCHAIN": "1.100.1"})
            self.assertEqual(folder, str(self.root))
            self.assertIn("".join(f"  {name}={value}\n" for name, value in environment.items()), output)
        written = "generated\ncc@1.2.60 --precise 1.2.50\nring@0.17.15 --precise 0.17.14\n"
        self.assertIn(f"{FOLDER}/Cargo.lock, SHA-256 {hashlib.sha256(written.encode()).hexdigest()}:\n{written}", output)
        self.commit({f"{FOLDER}/Cargo.lock": None})
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="")
        self.assertEqual(status, 0, output)
        self.assertEqual(len({environment["CARGO_HOME"] for _, environment, _ in self.commands()}), 2)

    def test_lock_file_job_and_symbolic_links(self):
        manifest = {"elsewhere/Cargo.toml": "[workspace]\n"}
        for name, files in ((f"{FOLDER}/Cargo.lock", {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": Path("../../../outside")}),
                            (f"{FOLDER}/Cargo.lock", {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": Path("Cargo.lock/##[error]text of the branch")}),
                            (f"{FOLDER}/Cargo.toml", manifest | {f"{FOLDER}/Cargo.toml": Path("../../elsewhere/Cargo.toml")}),
                            (f"{FOLDER}/Cargo.toml", manifest | {FOLDER: Path("../elsewhere")})):
            with self.subTest(files):
                self.git("checkout", "-q", "--detach", self.main)
                self.commit(files)
                self.assertEqual(self.run_job("lock", WORKSPACE=FOLDER, UPDATES=""), (1, f"::error::{name} is reached through a symbolic link\n"))
                self.assertEqual((self.commands(), os.path.lexists(self.top / "outside")), ([], False))

    def test_lock_file_job_stops(self):
        self.assertEqual(self.run_job("lock", WORKSPACE=OTHER, UPDATES=""), (1, "::error::the manifest has no [workspace] table of its own\n"))  # There is no manifest.
        self.commit(WORKSPACE)
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="broken@1.0.0=1.0.1 cc@1.0.0=1.0.1")
        self.assertEqual((status, len(self.commands())), (1, 4), output)
        self.assertIn(f"::error::Command '['cargo', 'update', '--manifest-path', '{FOLDER}/Cargo.toml', 'broken@1.0.0', '--precise', '1.0.1']' returned non-zero exit status 101.\n", output)
        self.assertNotIn("SHA-256", output)


if __name__ == "__main__":
    unittest.main()
