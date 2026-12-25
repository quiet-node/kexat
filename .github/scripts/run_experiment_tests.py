#!/usr/bin/env python3
"""Find the tests of the code under `experiments/` and run them on the Linux runner.

Usage: run_experiment_tests.py scripts|crates

- `scripts`: every file named `test-*.sh`, at any depth, is a test. It is started from the
  repository root with the shell that its first line names, `sh` or `bash`, and must end
  with status 0 and print at least one line that starts with `ok: `.
- `crates`: every folder directly in `experiments/` that holds a `Cargo.toml` is tested
  with `cargo test --workspace --locked`. It must hold a `Cargo.lock`, and at least one
  test must pass.

A new test is found by its name alone. The tests that do not run here are named in NOT_RUN
with the reason, and each run prints them. One failed test does not stop the others.

This file runs only on a GitHub-hosted runner, because nothing under `experiments/` may be
executed on a development machine (ADR 0042, amendment of 2026-12-25). That amendment and
ADR 0054 say what a test may do and call. A green run is never the result of a spike.

Exit codes: 0 when at least one test ran and all that ran passed; 1 when one failed or none
ran; 2 on a wrong call or another machine.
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
    ),
}
FOUND_BY = {
    "scripts": ("experiments/**/test-*.sh", "experiments/**/test_*.py"),
    "crates": ("experiments/*/Cargo.toml",),
}
CHECK_PASSED = {
    "scripts": re.compile(r"ok: "),
    "crates": re.compile(r"test result: ok\. [1-9][0-9]* passed"),
}
SHELLS = {b"#!/bin/sh": "sh", b"#!/bin/bash": "bash"}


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
    if len(sys.argv) != 2 or sys.argv[1] not in FOUND_BY:
        print("usage: run_experiment_tests.py scripts|crates", file=sys.stderr)
        return 2
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        print("::error::The tests of experiments/ run only on a GitHub-hosted runner (ADR 0042).")
        return 2
    mode = sys.argv[1]
    passed = failed = not_run = 0
    for path in sorted(path for rule in FOUND_BY[mode] for path in Path().glob(rule)):
        reason = next((why for rule, why in NOT_RUN[mode] if fnmatchcase(str(path), rule)), None)
        if reason is not None:
            print(f"not run: {path}: {reason}", flush=True)
            not_run += 1
            continue
        print(f"running: {path}", flush=True)
        try:
            run(mode, path)
        except (OSError, ValueError) as error:
            print(f"::error::{path} {error}", flush=True)
            failed += 1
        else:
            print(f"passed: {path}", flush=True)
            passed += 1
    print(f"{passed} passed, {failed} failed, {not_run} not run")
    if passed + failed == 0:
        print("::error::No test ran.")
    return 0 if passed and not failed else 1


if __name__ == "__main__":
    sys.exit(main())
