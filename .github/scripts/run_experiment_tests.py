#!/usr/bin/env python3
"""Find the tests of the code under `experiments/` and run them on a GitHub-hosted runner.

Usage: run_experiment_tests.py [--macos | --macos-no-test] BASE

The CI job starts this file in the root of the repository. A start in another folder proves
nothing and is not always noticed.

Every file under `experiments/` must be a regular file of UTF-8 text that holds only the
characters of PLAIN. Its path must hold only ASCII letters, digits, `.`, `_`, `-` and `/`, and
the commit must hold no file and no folder there twice. A folder whose name differs in one
byte, such as `Experiments/`, is another one. No path of the commit, anywhere, may hold a
character outside ASCII, because macOS could take it for another path, also for that of this file. When the first or the second line names an
encoding, in the form that Python looks for there, the name must be `utf-8`, alone or with an
ending such as `-unix`, where the letter case does not count and `_` is the same as `-`. Every
other name is refused, also `utf8` and a name that Python does not know. Each of the two lines
counts, since `python3 -x` skips the first one. No `.gitattributes`, in any letter case, may
stand under `experiments/` or in the root of the repository, where it can make the checkout differ from the
commit. While one of these rules is broken, no test starts and the run fails. The rules do not
promise that a review sees everything, and they do not judge what a file does. The files are
checked once, before the first test starts: what one test changes, adds or leaves running for
another one is not always noticed.

Every file there named `test-*.sh` or `test_*.py`, at any depth, is a test. Another `.sh`,
`.bash` or `.py` file is a failure when its name, in any letter case, is `test` or `tests`,
starts with one of them and `-`, `_` or `.`, or ends with `-` or `_` and one of them.

The first line of a shell test must be `#!/bin/sh` or `#!/bin/bash` and nothing more, and that
shell starts it from the repository root. It must end with status 0, print at least one line
that starts with `ok: ` and print none that starts with `FAILED: `. The `unittest` tests of a
Python file run in a process of their own that can import the standard library and the files of
its own folder; a file with the name of a module that this library has on the runner is not
found. At least one test must run and all must pass. A skipped test, one that is expected to
fail and a test method that returns a value are failures. So is a function defined with `def`,
or another object that can be called, is no class and is there once the file is loaded, whose
name starts with `test` and stands outside every class and function. It is no failure when an
import names it and the source has no definition, assignment, deletion, annotation or `global`
statement for that name; a change of it in another way, for example through `globals()`, is not
noticed. Other code that `unittest` leaves out, such as a function that gets its name only while
the tests run, is not looked for. A returned value is not noticed in the function of a
`FunctionTestCase`, nor when the file turns off the warning of Python for it while its tests
run. Finding no shell test to run is a failure. A test has no time limit of its own, only that
of the job, except with --macos. Of the environment of the caller a test gets HOME, LANG,
LC_ALL, PATH and TMPDIR and nothing else, so that no other variable changes what its commands are
before its own checks.

With --macos the run is that of the macOS job (ADR 0054, amendment of 2026-12-27 on the
script tests of F3-S3 and of the host scripts). It runs the tests of ON_MACOS and no other, and
NOT_RUN does not count. A test of the list that is missing
fails the run. So does a commit that holds two files or folders, anywhere in it, that differ only
in letter case: no test starts, because on macOS one of them could take the place of a listed test.
The tests start together. The output of each is printed whole when it has ended, so the log shows
nothing of a test before that. A test that still runs after 14 minutes is killed and fails. The
process group of each test is killed when the test has ended or its time is up. The other rules
hold.

With --macos-no-test the macOS job runs on Linux, because no file that it tests differs from the
main branch (ADR 0054, amendment of 2026-12-28). Every check that the run with --macos makes of the
names and the files is made, no test starts, each listed test is named as not run, the workspaces of
Cargo are printed as on a Mac, and the output says that no macOS test ran.

No Rust test runs here. A folder is printed by name with the reason when it holds a lock file of
Cargo, a manifest with a workspace table or a manifest that lies in no other folder with one, so
that a green run is not read as tested Rust code. This is no failure.
run_experiment_crates.py runs the Rust tests of the admitted workspaces.

A new test is found by its name alone. The tests that do not run here are named in NOT_RUN
with the reason. A test that the base commit has and the checked-out commit lacks is a failure,
so an intended removal needs a change of this file. The base commit is the newest one that BASE
and the checked-out commit share, so a test that has just landed on the base branch is not taken
for a removed one. One failed test does not stop the others. Each run without --macos that can compare
the two commits prints every test that it does not run, with the reason.

This file runs only on a GitHub-hosted runner, because nothing under `experiments/` may be
executed on a development machine (ADR 0042, amendment of 2026-12-25). That amendment and
ADR 0054 say what a test may do and call. A green run is no spike result, no checked test
vector and no evidence for the cryptography gate, and each run that ends with 0 or 1 prints that.

Exit codes: 0 when every test passed; 1 when one failed, is gone or has a wrong name, when there
is no shell test to run or when a file is refused; 2 on a wrong call, another machine or commits
that git cannot compare.
"""

import contextlib
import functools
import io
import os
import re
import secrets
import signal
import subprocess
import sys
import tempfile
import time
import tokenize
import tomllib
from collections import Counter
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
ON_MACOS = (
    "experiments/F3-S3/test-guest.sh",
    "experiments/F3-S3/test-scripts.sh",
    "experiments/test-host.sh",
)
TEST = re.compile(r"experiments/(?:.*/)?(?:test-[^/]*\.sh|test_[^/]*\.py)", re.DOTALL)
ALMOST_TEST = re.compile(r"(?:tests?(?:[-_.].*)?|.*[-_]tests?)\.(?:sh|bash|py)", re.IGNORECASE)
NO_CARGO = "no accepted record admits cargo and outside packages for this job (ADR 0054)"
NO_RESULT = "A green run is no spike result, no checked test vector and no evidence for the cryptography gate (ADR 0042)."
SHELLS = {b"#!/bin/sh": "sh", b"#!/bin/bash": "bash"}
REGULAR = (b"100644", b"100755")
# All that a test gets of the environment of the caller. The names are those that pass, because any other, such as
# PERLLIB, CDPATH or a function that bash exports, may change what a command of a script is before the checks of its test.
FOR_A_TEST = ("HOME", "LANG", "LC_ALL", "PATH", "TMPDIR")
# How long a test of the macOS job may run, in seconds. The job ends after 15 minutes, and then nothing more is printed.
TIME_LIMIT = 14 * 60
FOLDER = b"040000"
# The line break, the tab, printable ASCII and the one other letter that the files use.
PLAIN = r"\n\t -~\u00e9"
NOT_PLAIN = re.compile(f"[^{PLAIN}]")
NOT_PLAIN_IN_PATH = re.compile(r"[^A-Za-z0-9._/-]")
REFUSED = "a file is refused"
# No outside package, no PYTHON* variable, no module from the repository root, no __pycache__
# written to the checkout.
PYTHON = ("python3", "-I", "-S", "-B")
# Runs the tests of one file and creates the report file after the last one, so neither a line
# of the output nor an early end with status 0 counts as a pass. The file is loaded by its path,
# since its name can also stand for a folder, and its folder comes after the standard library,
# so that no file in it replaces a module that this library has on the runner. A test method that
# returns a value is an error: it can be a coroutine or a generator, whose checks never start. The
# filter for it is set after the file is loaded, so that a filter of the file does not come first.
# Which names the file defines or imports is read from its source, since a decorator can put a
# function of another file, or no function at all, in the place of a test.
PYTHON_TEST = """
import ast
import importlib.util
import inspect
import symtable
import sys
import unittest
import warnings
from pathlib import Path

test, report = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
sys.argv = [str(test)]
sys.path.append(str(test.parent))
source = test.read_bytes()
functions, nodes = set(), [ast.parse(source)]
for node in nodes:
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        functions.add(node.name)
    elif not isinstance(node, ast.ClassDef):
        nodes.extend(ast.iter_child_nodes(node))
only_imported = {
    name.get_name()
    for name in symtable.symtable(source, str(test), "exec").get_symbols()
    if name.is_imported() and not name.is_assigned() and not name.is_declared_global()
}
spec = importlib.util.spec_from_file_location(test.stem, test)
module = sys.modules[test.stem] = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
warnings.filterwarnings("error", "It is deprecated to return a value", DeprecationWarning)
functions |= {name for name, value in vars(module).items() if callable(value) and not inspect.isclass(value)} - only_imported
for name in sorted(functions):
    if name.startswith("test"):
        sys.exit(f"{name} stands outside a class, where unittest does not run it.")
result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromModule(module))
if result.skipped or result.expectedFailures:
    sys.exit("A test was skipped or is expected to fail.")
if not result.testsRun:
    sys.exit("No test ran.")
if not result.wasSuccessful():
    sys.exit(1)
report.touch()
"""


class NotRun(Exception):
    """A test that must not start here, with the reason."""


def files(commit):
    """Return the path and the git mode of each file that a commit holds under `experiments/`.

    A `.gitattributes` in the root is one of them, since it can change what the others hold. The
    mode is None for a file or a folder that the commit holds twice. The whole commit is listed
    and the paths are picked here: when git looks for a path, it can miss an entry that stands
    out of order or that has a path of several folders as its name, and a checkout writes both.
    """
    entries = subprocess.run(["git", "ls-tree", "-r", "-t", "-z", "--full-tree", commit], stdout=subprocess.PIPE, check=True).stdout
    modes = {}
    for entry in entries.split(b"\0")[:-1]:
        details, path = entry.split(b"\t", 1)
        top = path.split(b"/", 1)[0]
        if top == b"experiments" or top.lower() == b".gitattributes":
            modes[path] = None if path in modes else details.split()[0]
    return {os.fsdecode(path): mode for path, mode in modes.items() if mode != FOLDER}


def check_file(path, mode):
    """Raise OSError or ValueError unless a file is a regular file of plain text with a plain path."""
    if mode is None:
        raise ValueError("stands twice in the commit.")
    if ".gitattributes" in path.lower().split("/"):
        raise ValueError("can make the checkout differ from the commit.")
    if mode not in REGULAR:
        raise ValueError("is not a regular file.")
    # Before the file is read, since the text of an OSError holds the path as it is.
    if NOT_PLAIN_IN_PATH.search(path):
        raise ValueError("has another character than ASCII letters, digits, '.', '_', '-' and '/' in its path.")
    data = Path(path).read_bytes()
    try:
        text = data.decode()
    except UnicodeDecodeError:
        raise ValueError("is not UTF-8 text.") from None
    if other := NOT_PLAIN.search(text):
        raise ValueError(f"holds the character U+{ord(other[0]):04X}, which is not in the list PLAIN.")
    for line in data.split(b"\n", 2)[:2]:
        try:
            encoding = tokenize.detect_encoding(io.BytesIO(line).readline)[0]
        except (LookupError, SyntaxError, ValueError):
            encoding = None  # Python does not know the name or cannot read this line with it.
        # With another name Python reads a file through the decoder of that name, which can give
        # another text for a script that Python starts than for all its bytes at once.
        if encoding != "utf-8":
            raise ValueError("names an encoding other than utf-8 in its first two lines.")


def tests_in(paths):
    """Return the sorted paths of the tests."""
    return sorted(path for path in paths if TEST.fullmatch(path))


def is_workspace(manifest):
    """Tell whether a `Cargo.toml` has a workspace table; one that cannot be read counts as one."""
    try:
        return Path(manifest).is_symlink() or "workspace" in tomllib.loads(Path(manifest).read_text(encoding="utf-8"))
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
    """Return a path for the log, where a code stands for every character that a path must not hold.

    So the path cannot start a line of its own and holds no command of the GitHub runner.
    """
    return NOT_PLAIN_IN_PATH.sub(lambda other: f"{{U+{ord(other[0]):04X}}}", path)


def unclear_names(commit, macos):
    """Return each path of a commit, folders too, that macOS could take for another one, with the reason.

    A path with a character outside ASCII is one of them, and in the run of macOS each path that
    differs only in case from another one. A folder counts also when it stands only inside the name
    of an entry, since a checkout makes it.
    """
    command = ["git", "ls-tree", "-r", "-t", "-z", "--name-only", "--full-tree", commit]
    paths = [os.fsdecode(path) for path in subprocess.run(command, stdout=subprocess.PIPE, check=True).stdout.split(b"\0")[:-1]]
    held = set()
    for path in paths:
        parts = path.split("/")
        held.update("/".join(parts[:end]) for end in range(1, len(parts) + 1))
    count = Counter(path.casefold() for path in held)
    found = {}
    for path in held:
        if not path.isascii():
            found[path] = "has a character outside ASCII in its path"
        elif macos and count[path.casefold()] > 1:
            found[path] = "differs only in case from another path"
    return sorted(found.items())


def shell_of(path):
    """Return the shell that the first line of a script names, or raise ValueError."""
    with open(path, "rb") as file:
        shell = SHELLS.get(file.readline(80).rstrip(b"\n"))
    if shell is None:
        raise ValueError("has another first line than #!/bin/sh or #!/bin/bash.")
    return shell


def environment():
    """Return what a test gets of the environment of the caller."""
    return {name: os.environ[name] for name in FOR_A_TEST if name in os.environ}


@contextlib.contextmanager
def no_commands():
    """Have the GitHub runner take no line of what is printed inside as a command.

    The runner takes some lines of a log as commands, so it is told to take none until a line with a
    new random token. That holds for what a test prints, not for a program that writes to the log or
    to this process in another way. The page that shows the log can still take `##[group]` in the
    output and fold what follows, so a group is ended afterwards. Lines of the output itself can
    still look folded or coloured there.
    """
    token = secrets.token_hex(16)
    print(f"::stop-commands::{token}", flush=True)
    try:
        yield
    finally:
        print(f"::{token}::\n::endgroup::", flush=True)


def show(lines):
    """Print the lines of a test as they come and return them."""
    shown_lines = []
    try:
        for line in lines:
            print(line, end="", flush=True)
            shown_lines.append(line)
    finally:
        if shown_lines and not shown_lines[-1].endswith("\n"):
            print()
    return shown_lines


def check_status(status):
    """Raise ValueError on another status of a test than 0."""
    if status != 0:
        raise ValueError(f"ended with status {status}.")


def run(command):
    """Run a command, pass its output on and return its lines; raise ValueError on another status than 0.

    A carriage return ends a line too.
    """
    with no_commands(), subprocess.Popen(
        command,
        env=environment(),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        encoding="utf-8",
        errors="replace",
    ) as test:
        lines = show(test.stdout)
    check_status(test.returncode)
    return lines


def judge(lines):
    """Raise ValueError unless a shell test reports a check that passed and none that failed."""
    if any(line.startswith("FAILED: ") for line in lines):
        raise ValueError("reports a check that failed.")
    if not any(line.startswith("ok: ") for line in lines):
        raise ValueError("reports no check that passed.")


def run_test(path, not_here):
    """Run one test; it did not pass when this raises NotRun or another exception."""
    if path in not_here:
        raise NotRun(not_here[path])
    print(f"running: {path}", flush=True)
    if path.endswith(".sh"):
        judge(run([shell_of(path), path]))
    else:
        with tempfile.TemporaryDirectory() as folder:
            report = Path(folder, "passed")
            run([*PYTHON, "-X", f"pycache_prefix={folder}", "-c", PYTHON_TEST, path, str(report)])
            if not report.exists():
                raise ValueError("ended before all of its tests had run.")


def ended(report, status, late):
    """Print what a test of at_once() wrote to the file `report` and judge it as run_test() does."""
    with no_commands(), report.open(encoding="utf-8", errors="replace") as file:
        lines = show(file)
    if late:
        raise ValueError(f"did not end within {TIME_LIMIT} seconds.")
    check_status(status)
    judge(lines)


def not_started(error):
    """Raise the error that kept a test of at_once() from its start."""
    raise error


def at_once(paths, held):
    """Start the shell tests together and yield each path with the call that shows and judges its test.

    A test starts only when the commit holds its path, among those of `held`, as it is written.

    The paths come in the order in which the tests end. The output of a test goes to a file of its
    own. The process group of a test is killed when the test has ended or has run TIME_LIMIT seconds,
    so that nothing left in its group runs on.
    """
    with tempfile.TemporaryDirectory() as folder:
        running = {}
        for number, path in enumerate(paths):
            print(f"running: {path}", flush=True)
            report = Path(folder, str(number))
            try:
                if path not in held:
                    raise ValueError("is not a file of the commit.")
                command = [shell_of(path), path]
                with report.open("wb") as file:
                    test = subprocess.Popen(command, env=environment(), stdin=subprocess.DEVNULL, stdout=file, stderr=subprocess.STDOUT, start_new_session=True)
            except (OSError, ValueError) as error:
                yield path, functools.partial(not_started, error)
            else:
                running[path] = report, test
        deadline = time.monotonic() + TIME_LIMIT
        while running:
            for path, (report, test) in list(running.items()):
                late = test.poll() is None
                if late and time.monotonic() < deadline:
                    continue
                with contextlib.suppress(ProcessLookupError, PermissionError):  # The group may be empty.
                    os.killpg(test.pid, signal.SIGKILL)
                del running[path]
                yield path, functools.partial(ended, report, test.wait(), late)
            time.sleep(0.1)


def main():
    """Run the tests and return the exit code."""
    arguments = sys.argv[1:]
    option = arguments.pop(0) if arguments[:1] in (["--macos"], ["--macos-no-test"]) else None
    macos = option is not None
    if len(arguments) != 1 or arguments[0].startswith("-"):
        print("usage: run_experiment_tests.py [--macos | --macos-no-test] BASE", file=sys.stderr)
        return 2
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        print("::error::The tests of experiments/ run only on a GitHub-hosted runner (ADR 0042).")
        return 2
    try:
        head = files("HEAD")
        # On the disk of macOS one such path could take the place of another, also that of this file. So the job of Linux
        # refuses a character outside ASCII too, and the job of macOS starts only when that one has passed.
        unclear = unclear_names("HEAD", macos)
        shared = subprocess.run(["git", "merge-base", arguments[0], "HEAD"], stdout=subprocess.PIPE, check=True, text=True).stdout.strip()
        gone = sorted(set(tests_in(files(shared))) - set(head))
    except (OSError, subprocess.CalledProcessError):
        print("::error::git cannot compare the two commits.")
        return 2
    for path in gone:
        print(f"::error::{shown(path)} exists at the base commit but not at the checked-out commit.", flush=True)
    tests = tests_in(head)
    misnamed = sorted(path for path in set(head) - set(tests) if ALMOST_TEST.fullmatch(os.path.basename(path)))
    for path in misnamed:
        print(f"::error::{shown(path)} is named almost like a test: a test is named test-*.sh or test_*.py.", flush=True)
    refused = 0
    for path, mode in head.items():
        try:
            check_file(path, mode)
        except (OSError, ValueError) as error:
            print(f"::error::{shown(path)} {error}")
            refused += 1
    for path, reason in unclear:
        print(f"::error::{shown(path)} {reason}, so macOS could take it for another one.")
        refused += 1
    if refused:
        print(f"No test was started, because {REFUSED}.")
    if option == "--macos-no-test":
        missing = sorted(set(ON_MACOS) - set(head))
        for path in missing:
            print(f"::error::{shown(path)} is not a file of the commit.")
        for path in ON_MACOS:
            print(f"not run: {shown(path)}: no file that the macOS job tests differs from the main branch")
        for folder in workspaces_in(head):
            print(f"Rust tests not run: {shown(folder)}: {NO_CARGO}")
        print("no macOS test run: no file that the macOS job tests differs from the main branch.")
        return 1 if gone or misnamed or refused or missing else 0
    workspaces = workspaces_in(head)  # Read before a test can change them.
    not_here = NOT_RUN
    if macos:
        tests, not_here = ON_MACOS, {}
    passed = failed = not_run = 0
    # On macOS the listed tests run at the same time, so that the job ends within its time limit.
    calls = at_once(tests, head) if macos and not refused else ((path, functools.partial(run_test, path, not_here)) for path in tests)
    for path, call in calls:
        try:
            if refused and path not in not_here:
                raise NotRun(REFUSED)
            call()
        except NotRun as reason:
            print(f"not run: {shown(path)}: {reason}", flush=True)
            not_run += 1
        except Exception as error:
            print(f"::error::{shown(path)} {error}", flush=True)
            failed += 1
        else:
            print(f"passed: {shown(path)}", flush=True)
            passed += 1
    print(f"{passed} passed, {failed} failed, {not_run} not run")
    for folder in workspaces:
        print(f"Rust tests not run: {shown(folder)}: {NO_CARGO}")
    print(NO_RESULT)
    if not any(path.endswith(".sh") and path not in not_here for path in tests):
        print("::error::No shell test to run was found.")
        return 1
    return 1 if gone or misnamed or refused or failed else 0


if __name__ == "__main__":
    sys.exit(main())
