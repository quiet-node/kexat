#!/usr/bin/env python3
"""Find the tests of the code under `experiments/` and run them on the Linux runner.

Usage: run_experiment_tests.py scripts|crates BASE

- `scripts`: every file named `test-*.sh`, at any depth, is a test. It is started from the
  repository root with the shell that its first line names, `sh` or `bash`, and must end
  with status 0 and print at least one line that starts with `ok: `. Finding none to run is
  a failure.
- `crates`: every folder directly in `experiments/` that holds a `Cargo.toml` is tested
  with `cargo test --workspace --locked`. It must hold a `Cargo.lock`, and at least one
  test must pass. Finding none to run is printed and is no failure.

A new test is found by its name alone. The tests that do not run here are named in NOT_RUN
with the reason, and each run prints them. A test or a crate folder that the commit BASE has
and the checked-out commit lacks is a failure, so an intended removal needs a change of this
file. One failed test does not stop the others.

This file runs only on a GitHub-hosted runner, because nothing under `experiments/` may be
executed on a development machine (ADR 0042, amendment of 2026-12-25). That amendment and
ADR 0054 say what a test may do and call. A green run is never the result of a spike.

Exit codes: 0 when every test passed; 1 when one failed or is gone, or when no script test
ran; 2 on a wrong call, another machine or a commit that git cannot read.
"""

import os
import re
import subprocess
import sys
from fnmatch import fnmatchcase
from pathlib import Path

# In these patterns `*` also matches `/`.
NOT_RUN = {
    "scripts": (
        ("experiments/*/test-scripts.sh", "it tests scripts written for macOS and calls macOS programs"),
        ("experiments/*/test_*.py", "ADR 0054 does not admit python3 for the tests of an experiment"),
    ),
    "crates": (
        ("experiments/F2-S-5/Cargo.toml", "its crates are empty and hold no test"),
        ("experiments/F5-SP-1/Cargo.toml", "it holds no test"),
        ("experiments/F5-SP-6/Cargo.toml", "no record says what the build scripts of its outside crates do"),
    ),
}
FOUND_BY = {
    "scripts": re.compile(r"experiments/(?:.*/)?(?:test-[^/]*\.sh|test_[^/]*\.py)", re.DOTALL),
    "crates": re.compile(r"experiments/[^/]+/Cargo\.toml"),
}
CHECK_PASSED = {
    "scripts": re.compile(r"ok: "),
    "crates": re.compile(r"test result: ok\. [1-9][0-9]* passed"),
}
SHELLS = {b"#!/bin/sh": "sh", b"#!/bin/bash": "bash"}


def find(mode, commit):
    """Return the sorted paths of the tests that a commit holds."""
    names = subprocess.run(
        ["git", "ls-tree", "-r", "-z", "--name-only", commit, "--", "experiments"],
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
    paths = (os.fsdecode(name) for name in names.split(b"\0"))
    return sorted(path for path in paths if FOUND_BY[mode].fullmatch(path))


def command_for(mode, path):
    """Return the command and the folder of a test, or raise ValueError with what is wrong."""
    if mode == "crates":
        if not path.with_name("Cargo.lock").is_file():
            raise ValueError("has no Cargo.lock beside it.")
        return ["cargo", "test", "--workspace", "--locked"], path.parent
    with path.open("rb") as file:
        shell = SHELLS.get(file.readline(80).rstrip(b"\n"))
    if shell is None:
        raise ValueError("does not start with #!/bin/sh or #!/bin/bash.")
    return [shell, str(path)], Path()


def run(mode, path):
    """Run one test, pass its output on, and raise ValueError when it did not pass."""
    command, folder = command_for(mode, path)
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
            passed = passed or CHECK_PASSED[mode].match(line) is not None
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
        gone = sorted(set(find(mode, base)) - set(found))
    except subprocess.CalledProcessError:
        print("::error::git cannot list the files of the two commits.")
        return 2
    for path in gone:
        print(f"::error::{path} exists at the base commit but not at the checked-out commit.", flush=True)
    passed = failed = not_run = 0
    for path in found:
        reason = next((why for rule, why in NOT_RUN[mode] if fnmatchcase(path, rule)), None)
        if reason is not None:
            print(f"not run: {path}: {reason}", flush=True)
            not_run += 1
            continue
        print(f"running: {path}", flush=True)
        try:
            run(mode, Path(path))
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
