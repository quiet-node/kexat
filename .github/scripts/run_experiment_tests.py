#!/usr/bin/env python3
"""Find the tests of the code under `experiments/` and run them on the Linux runner.

Usage: run_experiment_tests.py BASE

Every file under `experiments/` named `test-*.sh` or `test_*.py`, at any depth, is a test. A
shell test is started from the repository root with the shell that its first line names, `sh`
or `bash`, and must print at least one line that starts with `ok: `. The `unittest` tests of a
Python file run in a process of their own that sees the standard library and the folder of the
file and nothing else. That process reports how many of them passed after the last one has
ended; no report, or none that passed, is a failure. Finding no shell test to run is a failure,
and so is a compiled Python file, because nobody can review what it does.

No Rust test runs: every folder that holds a Cargo workspace is printed by name with the
reason, so that a green run is not read as tested Rust code. This is no failure.

A new test is found by its name alone. The tests that do not run here are named in NOT_RUN
with the reason, and each run that gets to the tests prints them. A test that the base commit has and the checked-out
commit lacks is a failure, so an intended removal needs a change of this file. The base commit
is the newest one that BASE and the checked-out commit share, so a test that has just landed
on the base branch is not taken for a removed one. One failed test does not stop the others.

This file runs only on a GitHub-hosted runner, because nothing under `experiments/` may be
executed on a development machine (ADR 0042, amendment of 2026-12-25). That amendment and
ADR 0054 say what a test may do and call. A green run is no spike result, no checked test
vector and no evidence for the cryptography gate, and each run that gets to the tests prints that.

Exit codes: 0 when every test passed; 1 when one failed or is gone, when there is no shell
test to run or when a compiled Python file exists; 2 on a wrong call, another machine or commits that git cannot compare.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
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
TEST = re.compile(r"experiments/(?:.*/)?(?:test-[^/]*\.sh|test_[^/]*\.py)", re.DOTALL)
NO_CARGO = "no accepted record admits cargo and outside packages for this job (ADR 0054)"
NO_RESULT = "A green run is no spike result, no checked test vector and no evidence for the cryptography gate (ADR 0042)."
SHELLS = {b"#!/bin/sh": "sh", b"#!/bin/bash": "bash"}
COMPILED = (".pyc", ".so")
# No outside package, no PYTHON* variable, no module from the repository root, no __pycache__
# written to the checkout.
PYTHON = ("python3", "-I", "-S", "-B")
# Runs the tests of one file and then writes the number that passed to the report file, so
# neither a line of the output nor an early end with status 0 counts as a pass. The file is
# loaded by its path, since its name can also stand for a folder, and its folder comes after
# the standard library, so that no file in it replaces a part of that library.
PYTHON_TEST = """
import importlib.util
import sys
import unittest
from pathlib import Path


class Result(unittest.TextTestResult):
    passed = 0

    def addSuccess(self, test):
        super().addSuccess(test)
        self.passed += 1

    def addSubTest(self, test, subtest, err):
        super().addSubTest(test, subtest, err)
        self.passed += err is None


test, report = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
sys.argv = [str(test)]
sys.path.append(str(test.parent))
spec = importlib.util.spec_from_file_location(test.stem, test)
module = sys.modules[test.stem] = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
suite = unittest.defaultTestLoader.loadTestsFromModule(module)
result = unittest.TextTestRunner(verbosity=2, resultclass=Result).run(suite)
if not result.wasSuccessful():
    sys.exit(1)
report.write_text(str(result.passed))
"""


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


def is_workspace(manifest):
    """Tell whether a `Cargo.toml` has a workspace table; one that cannot be read counts as one."""
    try:
        return "workspace" in tomllib.loads(Path(manifest).read_text(encoding="utf-8"))
    except (OSError, ValueError, RecursionError):
        return True


def workspaces_in(paths):
    """Return the sorted folders that hold a Cargo workspace.

    These are the folders with a lock file, those whose manifest has a workspace table, and
    those with a manifest that lie in no other folder with one.
    """
    manifests = {os.path.dirname(path) for path in paths if os.path.basename(path) == "Cargo.toml"}
    found = {os.path.dirname(path) for path in paths if os.path.basename(path) == "Cargo.lock"}
    for folder in manifests:
        inside = any(str(parent) in manifests for parent in Path(folder).parents)
        if not inside or is_workspace(f"{folder}/Cargo.toml"):
            found.add(folder)
    return sorted(found)


def shown(path):
    """Return a path for the log, where a line break in it cannot start a line of its own."""
    return json.dumps(path)[1:-1]


def shell_of(path):
    """Return the shell that the first line of a script names, or raise ValueError."""
    with open(path, "rb") as file:
        shell = SHELLS.get(file.readline(80).rstrip(b"\n"))
    if shell is None:
        raise ValueError("does not start with #!/bin/sh or #!/bin/bash.")
    return shell


def run(command):
    """Run a command, pass its output on and return its lines; raise ValueError on another status than 0."""
    lines = []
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
            lines.append(line)
    if lines and not lines[-1].endswith("\n"):
        print()
    if test.returncode != 0:
        raise ValueError(f"ended with status {test.returncode}.")
    return lines


def run_test(path):
    """Run one test and raise NotRun, OSError or ValueError when it did not pass."""
    if path in NOT_RUN:
        raise NotRun(NOT_RUN[path])
    if shown(path) != path:
        raise ValueError("has a quote, a backslash, a control character or a non-ASCII character in its path.")
    print(f"running: {shown(path)}", flush=True)
    if path.endswith(".sh"):
        passed = any(line.startswith("ok: ") for line in run([shell_of(path), path]))
    else:
        with tempfile.TemporaryDirectory() as folder:
            report = Path(folder, "passed")
            # The prefix makes Python look for cached code there and not in the checkout.
            run([*PYTHON, "-X", f"pycache_prefix={folder}", "-c", PYTHON_TEST, path, str(report)])
            if not report.exists():
                raise ValueError("ended before all of its tests had run.")
            passed = report.read_text() != "0"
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
    except (OSError, subprocess.CalledProcessError):
        print("::error::git cannot compare the two commits.")
        return 2
    for path in gone:
        print(f"::error::{shown(path)} exists at the base commit but not at the checked-out commit.", flush=True)
    compiled = [path for path in head if path.lower().endswith(COMPILED)]
    for path in compiled:
        print(f"::error::{shown(path)} is a compiled file, which nobody can review.", flush=True)
    passed = failed = not_run = 0
    tests = tests_in(head)
    for path in tests:
        try:
            run_test(path)
        except NotRun as reason:
            print(f"not run: {shown(path)}: {reason}", flush=True)
            not_run += 1
        except (OSError, ValueError) as error:
            print(f"::error::{shown(path)} {error}", flush=True)
            failed += 1
        else:
            print(f"passed: {shown(path)}", flush=True)
            passed += 1
    print(f"{passed} passed, {failed} failed, {not_run} not run")
    for folder in workspaces_in(head):
        print(f"Rust tests not run: {shown(folder)}: {NO_CARGO}")
    print(NO_RESULT)
    if not any(path.endswith(".sh") and path not in NOT_RUN for path in tests):
        print("::error::No script test was found.")
        return 1
    return 1 if gone or compiled or failed else 0


if __name__ == "__main__":
    sys.exit(main())
