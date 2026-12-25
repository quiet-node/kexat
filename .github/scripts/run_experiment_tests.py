#!/usr/bin/env python3
"""Find the tests of the code under `experiments/` and run them on the Linux runner.

Usage: run_experiment_tests.py scripts|crates BASE

- `scripts`: every file named `test-*.sh` or `test_*.py`, at any depth, is a test. A shell
  test is started from the repository root with the shell that its first line names, `sh`
  or `bash`, and must print at least one line that starts with `ok: `. A Python test is
  started as a program, in a process of its own that sees the standard library and the
  folder of the file and nothing else, and at least one of its tests must pass. Finding
  none to run is a failure.
- `crates`: every folder directly in `experiments/` that holds a `Cargo.toml`, and every
  deeper one that holds a `Cargo.lock`, is tested with `cargo test --workspace --locked`,
  and once more with `--all-features` when a manifest in it declares features. It must hold
  a `Cargo.lock` that names only packages of this repository and packages of crates.io with
  a checksum, and at least one test must pass each time. Finding none to run is printed and
  is no failure. A workspace with packages of crates.io is built only when the list in
  `.github/experiment-crates.toml` names its `Cargo.lock` with the SHA-256 of that file, as
  the newest commit of `main` holds the list; every other one is printed as not run.

A new test is found by its name alone. The tests that do not run here for another reason are
named in NOT_RUN with it, and each run prints them. A test or a crate folder that the base
commit has and the checked-out commit lacks is a failure, so an intended removal needs a
change of this file. The base commit is the newest one that BASE and the checked-out commit
share, so a test that has just landed on the base branch is not taken for a removed one. One
failed test does not stop the others.

This file runs only on a GitHub-hosted runner, because nothing under `experiments/` may be
executed on a development machine (ADR 0042, amendment of 2026-12-25). That amendment and
ADR 0054 say what a test may do and call. A green run is never the result of a spike.

Exit codes: 0 when every test passed; 1 when one failed or is gone, or when no script test
ran; 2 on a wrong call, another machine, a commit that git cannot read or a damaged list.
"""

import hashlib
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

MACOS = "it tests scripts written for macOS and calls macOS programs"
NOT_RUN = {
    "experiments/F2-S-5/test-scripts.sh": MACOS,
    "experiments/F3-S3/test-scripts.sh": MACOS,
    "experiments/F5-SP-1/test-scripts.sh": MACOS,
    "experiments/F5-SP-6/test-scripts.sh": MACOS,
    "experiments/QA-S-1/test-scripts.sh": MACOS,
    "experiments/QA-S-5/test-scripts.sh": MACOS,
    "experiments/TM-SP-27/test-scripts.sh": MACOS,
}
FOUND_BY = {
    "scripts": re.compile(r"experiments/(?:.*/)?(?:test-[^/]*\.sh|test_[^/]*\.py)", re.DOTALL),
    "crates": re.compile(r"experiments/(?:[^/]+/Cargo\.toml|.+/Cargo\.lock)", re.DOTALL),
}
SHELLS = {b"#!/bin/sh": "sh", b"#!/bin/bash": "bash"}
# No outside package, no PYTHON* variable, no __pycache__ in the checkout. -I would also hide
# the file that a test imports from its own folder.
PYTHON = ("python3", "-E", "-S", "-B")
SHELL_PASSED = re.compile(r"ok: ")
PYTHON_PASSED = re.compile(r"(?:.*\.\.\. )?ok$")
CRATE_PASSED = re.compile(r"test result: ok\. [1-9][0-9]* passed")
FEATURES = re.compile(r"^\[features\]", re.MULTILINE)
AUDITED = ".github/experiment-crates.toml"
# The list counts only as main holds it now, whatever base a pull request names.
MAIN = "refs/remotes/origin/main"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


class NotRun(Exception):
    """A test that must not start here, with the reason."""


def find(mode, commit):
    """Return the sorted paths of the tests that a commit holds."""
    names = subprocess.run(
        ["git", "ls-tree", "-r", "-z", "--name-only", commit, "--", "experiments"],
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
    paths = (os.fsdecode(name) for name in names.split(b"\0"))
    found = (path for path in paths if FOUND_BY[mode].fullmatch(path))
    return sorted({re.sub(r"/Cargo\.lock$", "/Cargo.toml", path) for path in found})


def audited_locks():
    """Return the list of audited lock files that main holds, or raise ValueError when it is damaged."""
    listing = ["git", "ls-tree", "--name-only", MAIN, "--", AUDITED]
    if not subprocess.run(listing, stdout=subprocess.PIPE, check=True).stdout:
        return {}
    text = subprocess.run(["git", "show", f"{MAIN}:{AUDITED}"], stdout=subprocess.PIPE, check=True).stdout
    audited = tomllib.loads(text.decode("utf-8"))
    for lock, entry in audited.items():
        if not isinstance(entry, dict) or set(entry) != {"record", "sha256"}:
            raise ValueError(f"the entry {lock} does not hold a record and a sha256 and nothing else")
    return audited


def check_outside_crates(lock, audited):
    """Raise ValueError when an outside package has no crates.io checksum, NotRun when the lock file is not audited."""
    content = lock.read_bytes()
    # A package without a source is one of this repository.
    outside = [package for package in tomllib.loads(content.decode("utf-8")).get("package", []) if "source" in package]
    for package in outside:
        if package["source"] != CRATES_IO or "checksum" not in package:
            raise ValueError(f"uses {package['name']}, which is no package of crates.io with a checksum.")
    if outside:
        entry = audited.get(str(lock))
        if entry is None or entry["sha256"] != hashlib.sha256(content).hexdigest():
            raise NotRun(f"{AUDITED} names no audit of the build code of its outside crates for this Cargo.lock")
        print(f"audited: {lock}: {entry['record']}", flush=True)


def commands_for(path, audited):
    """Return the commands of a test, their folder and the pattern of a passed check.

    Raise ValueError with what is wrong, or NotRun when the test must not start here.
    """
    if str(path) in NOT_RUN:
        raise NotRun(NOT_RUN[str(path)])
    if path.name == "Cargo.toml":
        if not path.with_name("Cargo.lock").is_file():
            raise ValueError("has no Cargo.lock beside it.")
        check_outside_crates(path.with_name("Cargo.lock"), audited)
        commands = [["cargo", "test", "--workspace", "--locked"]]
        if any(FEATURES.search(file.read_text(encoding="utf-8")) for file in path.parent.rglob("Cargo.toml")):
            commands.append([*commands[0], "--all-features"])
        return commands, path.parent, CRATE_PASSED
    if path.suffix == ".py":
        return [[*PYTHON, str(path), "-v"]], Path(), PYTHON_PASSED
    with path.open("rb") as file:
        shell = SHELLS.get(file.readline(80).rstrip(b"\n"))
    if shell is None:
        raise ValueError("does not start with #!/bin/sh or #!/bin/bash.")
    return [[shell, str(path)]], Path(), SHELL_PASSED


def run(command, folder, check_passed):
    """Run one command of a test, pass its output on, and raise ValueError when it did not pass."""
    passed = False
    with subprocess.Popen(
        command,
        cwd=folder,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        encoding="utf-8",
        errors="replace",
    ) as test:
        for line in test.stdout:
            print(line, end="", flush=True)
            passed = passed or check_passed.match(line) is not None
    if test.returncode != 0:
        raise ValueError(f"ended with status {test.returncode}.")
    if not passed:
        raise ValueError("reports no check that passed.")


def main():
    """Run the tests of one mode and return the exit code."""
    if len(sys.argv) != 3 or sys.argv[1] not in FOUND_BY or sys.argv[2].startswith("-"):
        print("usage: run_experiment_tests.py scripts|crates BASE", file=sys.stderr)
        return 2
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        print("::error::The tests of experiments/ run only on a GitHub-hosted runner (ADR 0042).")
        return 2
    mode, base = sys.argv[1:]
    try:
        found = find(mode, "HEAD")
        shared = subprocess.run(["git", "merge-base", base, "HEAD"], stdout=subprocess.PIPE, check=True, text=True).stdout.strip()
        gone = sorted(set(find(mode, shared)) - set(found))
        audited = audited_locks() if mode == "crates" else {}
    except subprocess.CalledProcessError:
        print("::error::git cannot compare the two commits or cannot read main.")
        return 2
    except ValueError as error:
        print(f"::error::{AUDITED} on main is damaged: {error}")
        return 2
    for path in gone:
        print(f"::error::{path} exists at the base commit but not at the checked-out commit.", flush=True)
    passed = failed = not_run = 0
    for path in found:
        try:
            commands, folder, check_passed = commands_for(Path(path), audited)
            print(f"running: {path}", flush=True)
            for command in commands:
                run(command, folder, check_passed)
        except NotRun as reason:
            print(f"not run: {path}: {reason}", flush=True)
            not_run += 1
        except (OSError, ValueError) as error:
            print(f"::error::{path} {error}", flush=True)
            failed += 1
        else:
            print(f"passed: {path}", flush=True)
            passed += 1
    print(f"{passed} passed, {failed} failed, {not_run} not run")
    nothing_ran = passed + failed == 0
    if nothing_ran:
        print("No crate to test." if mode == "crates" else "::error::No test ran.")
    return 1 if gone or failed or (nothing_ran and mode == "scripts") else 0


if __name__ == "__main__":
    sys.exit(main())
