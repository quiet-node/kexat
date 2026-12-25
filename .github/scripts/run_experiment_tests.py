#!/usr/bin/env python3
"""Find the tests of the code under `experiments/` and run them on the Linux runner.

Usage: run_experiment_tests.py BASE

Every file under `experiments/` named `test-*.sh` or `test_*.py`, at any depth, is a test. A
shell test is started from the repository root with the shell that its first line names, `sh`
or `bash`, and must print at least one line that starts with `ok: `. A Python test is started
as a program, in a process of its own that sees the standard library and the folder of the
file and nothing else, and at least one of its tests must pass. Finding none to run is a
failure.

No Rust test runs: every folder that holds a Cargo workspace is printed by name with the
reason, so that a green run is not read as tested Rust code. This is no failure.

A new test is found by its name alone. The tests that do not run here are named in NOT_RUN
with the reason, and each run prints them. A test that the base commit has and the checked-out
commit lacks is a failure, so an intended removal needs a change of this file. The base commit
is the newest one that BASE and the checked-out commit share, so a test that has just landed
on the base branch is not taken for a removed one. One failed test does not stop the others.

This file runs only on a GitHub-hosted runner, because nothing under `experiments/` may be
executed on a development machine (ADR 0042, amendment of 2026-12-25). That amendment and
ADR 0054 say what a test may do and call. A green run is no spike result, no checked test
vector and no evidence for the cryptography gate, and each run prints that.

Exit codes: 0 when every test passed; 1 when one failed or is gone, or when none ran; 2 on a
wrong call, another machine or a commit that git cannot read.
"""

import os
import re
import subprocess
import sys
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
TEST = re.compile(r"experiments/(?:.*/)?(?:test-[^/]*\.sh|test_[^/]*\.py)", re.DOTALL)
# The top folder of a spike, or a deeper folder with a lock file of its own.
WORKSPACE = re.compile(r"(experiments/[^/]+)/Cargo\.toml|(experiments/.+)/Cargo\.lock", re.DOTALL)
NO_CARGO = "no accepted record admits cargo and outside packages for this job (ADR 0054)"
NO_RESULT = "A green run is no spike result, no checked test vector and no evidence for the cryptography gate (ADR 0042)."
SHELLS = {b"#!/bin/sh": "sh", b"#!/bin/bash": "bash"}
# No outside package, no PYTHON* variable, no __pycache__ in the checkout. -I would also hide
# the file that a test imports from its own folder.
PYTHON = ("python3", "-E", "-S", "-B")
SHELL_PASSED = re.compile(r"ok: ")
PYTHON_PASSED = re.compile(r"(?:.*\.\.\. )?ok$")


class NotRun(Exception):
    """A test that must not start here, with the reason."""


def files(commit):
    """Return the paths of all files that a commit holds under `experiments/`."""
    names = subprocess.run(
        ["git", "ls-tree", "-r", "-z", "--name-only", commit, "--", "experiments"],
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
    return [os.fsdecode(name) for name in names.split(b"\0")]


def tests_in(paths):
    """Return the sorted paths of the tests."""
    return sorted(path for path in paths if TEST.fullmatch(path))


def workspaces_in(paths):
    """Return the sorted folders that hold a Cargo workspace."""
    found = (WORKSPACE.fullmatch(path) for path in paths)
    return sorted({match[1] or match[2] for match in found if match})


def command_for(path):
    """Return the command of a test and the pattern of a passed check, or raise NotRun or ValueError."""
    if str(path) in NOT_RUN:
        raise NotRun(NOT_RUN[str(path)])
    if path.suffix == ".py":
        return [*PYTHON, str(path), "-v"], PYTHON_PASSED
    with path.open("rb") as file:
        shell = SHELLS.get(file.readline(80).rstrip(b"\n"))
    if shell is None:
        raise ValueError("does not start with #!/bin/sh or #!/bin/bash.")
    return [shell, str(path)], SHELL_PASSED


def run(command, check_passed):
    """Run the command of a test, pass its output on, and raise ValueError when it did not pass."""
    passed = False
    with subprocess.Popen(
        command,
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
    """Run the tests and return the exit code."""
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        print("usage: run_experiment_tests.py BASE", file=sys.stderr)
        return 2
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        print("::error::The tests of experiments/ run only on a GitHub-hosted runner (ADR 0042).")
        return 2
    try:
        head = files("HEAD")
        shared = subprocess.run(["git", "merge-base", sys.argv[1], "HEAD"], stdout=subprocess.PIPE, check=True, text=True).stdout.strip()
        gone = sorted(set(tests_in(files(shared))) - set(head))
    except subprocess.CalledProcessError:
        print("::error::git cannot compare the two commits.")
        return 2
    for path in gone:
        print(f"::error::{path} exists at the base commit but not at the checked-out commit.", flush=True)
    passed = failed = not_run = 0
    for path in tests_in(head):
        try:
            command, check_passed = command_for(Path(path))
            print(f"running: {path}", flush=True)
            run(command, check_passed)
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
    for folder in workspaces_in(head):
        print(f"Rust tests not run: {folder}: {NO_CARGO}")
    print(NO_RESULT)
    if passed + failed == 0:
        print("::error::No test ran.")
        return 1
    return 1 if gone or failed else 0


if __name__ == "__main__":
    sys.exit(main())
