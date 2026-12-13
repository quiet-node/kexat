#!/usr/bin/env python3
"""Fail a change that removes or weakens gate evidence (ADR 0047 item 6, decision 7).

Usage: check_gate_evidence.py BASE HEAD

The change is the diff from the merge base of BASE and HEAD to HEAD. It fails when:

- a file under a `fuzz/`, `Fixtures/compat/`, `Vectors/` or `tests/` directory, at any
  depth and without regard to case, is deleted, shrinks, or changes type (for example to a
  symbolic link). Renames are off, so moving such a file counts as deleting it;
- a source file gains a marker that ignores or disables a test (ADDED_MARKERS below): the
  Rust ignore attribute, `cfg(any())` on an item or module (inner or outer), a `cfg_attr`
  that adds ignore, a new should_panic attribute, the XCTest skip error in Swift, a skip
  method call, pytest skip marks, the unittest skip-if and skip-test helpers, and the
  JavaScript xit, xdescribe and xtest forms;
- a `Cargo.toml` at any depth gains `autotests`, `autobenches`, `test`, `harness` or
  `doctest` set to false;
- a source file loses a Rust test attribute or `cfg(test)` attribute, anywhere in the tree
  and also when the file is deleted, or a file under a directory whose name ends with
  `Tests` loses a `func test...` method.

A marker counts as added or removed when the file holds more or fewer of it than before,
so editing or moving an existing marker does not fail. Only source files (the extensions
below) and `Cargo.toml` files are scanned: Markdown and other prose may name a marker
without disabling anything.

Adding corpus files, fixtures, vectors or tests never fails this check.

What this check cannot see, and leaves to the review panel's gate-weakening lens (ADR 0047
item 4): junk that keeps a gate file the same size, a commented-out or weakened assertion,
swapping which test is ignored (one added, one removed), test attributes from other crates
such as an async runtime's test macro, test functions in languages other than Rust and
Swift, and any marker spelled in a way the patterns below do not match.

ADR 0047 says this check fails the pull request "unless a maintainer approved it". The
maintainer-approval mechanism is not defined yet: it is owed with the agent-identity ticket
that switches the rulesets on. Inventing one here would create an unreviewed bypass of a
guard (AGENTS.md section 3 rule 3), so the check fails unconditionally on any finding, and
such a pull request cannot merge until that mechanism exists.

File contents are read as blobs by hash, never through `git diff`, so `.gitattributes`
cannot hide a change. A source file larger than the cap fails instead of being skipped.

Exit codes: 0 when nothing is removed or weakened, 1 when something is, 2 when the check
cannot decide (fail closed).
"""

import json
import re
import subprocess
import sys

GIT_TIMEOUT_SECONDS = 120
FILE_CAP_BYTES = 8 << 20
ABSENT_MODE = "000000"
REGULAR_MODES = ("100644", "100755")

# Directory sequences whose files are gate evidence, compared case-folded.
GATE_DIRS = (("fuzz",), ("fixtures", "compat"), ("vectors",), ("tests",))

# The patterns are built from parts so this file does not match them itself.
ADDED_MARKERS = (
    ("Rust ignore attribute", re.compile(rb"#\s*\[\s*" + b"ign" + rb"ore\b")),
    ("cfg(any()) attribute", re.compile(rb"#\s*!?\s*\[\s*" + b"cfg" + rb"\s*\(\s*any\s*\(\s*\)\s*\)\s*\]")),
    ("cfg_attr ignore", re.compile(b"cfg" + rb"_attr\s*\((?:[^()]|\([^()]*\))*\b" + b"ign" + rb"ore\b")),
    ("should_panic attribute", re.compile(rb"#\s*\[\s*" + b"should" + rb"_panic\b")),
    ("Swift XCTest skip", re.compile(rb"\b" + b"XCT" + b"Skip")),
    ("skip call", re.compile(rb"\." + b"skip" + rb"\s*\(")),
    ("pytest skip mark", re.compile(b"pytest" + rb"\s*\.\s*mark\s*\.\s*" + b"skip")),
    ("unittest skip helper", re.compile(rb"\b" + b"skip" + rb"(?:If|Unless|Test)\b")),
    ("JavaScript disabled test", re.compile(rb"\bx" + rb"(?:it|describe|test)\s*\(")),
)
CARGO_MARKERS = (
    ("Cargo test switch set to false",
     re.compile(rb"\b(?:autotests|autobenches|test|harness|doctest)\s*=\s*" + b"false" + rb"\b")),
)
REMOVED_MARKERS = (
    ("Rust test attribute", re.compile(rb"#\s*\[\s*" + b"test" + rb"\s*\]")),
    ("Rust cfg(test) attribute", re.compile(rb"#\s*\[\s*" + b"cfg" + rb"\s*\(\s*test\s*\)\s*\]")),
)
TEST_METHOD = ("test method", re.compile(rb"\bfunc\s+" + b"test" + rb"\w*\s*\("))
SOURCE_EXTENSIONS = (".rs", ".swift", ".m", ".mm", ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".py", ".sh")


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def git(*args):
    """Run git with literal pathspecs and return its standard output as bytes."""
    try:
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args], capture_output=True, timeout=GIT_TIMEOUT_SECONDS
        )
    except (OSError, subprocess.TimeoutExpired) as err:
        raise CheckError(f"git could not run: {err}") from err
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip()
        raise CheckError(f"git {args[0]} failed: {detail}")
    return result.stdout


def resolve_commit(rev):
    """Return the full hash of a commit, refusing anything git could read as an option."""
    if not rev or rev.startswith("-"):
        raise CheckError(f"not a commit: {json.dumps(rev)}")
    out = git("rev-parse", "--verify", "--quiet", "--end-of-options", rev + "^{commit}")
    return out.decode("ascii").strip()


def changed_entries(base, head):
    """Return (path, old mode, new mode, old blob, new blob) for each changed path."""
    out = git("diff", "--no-renames", "--no-abbrev", "--raw", "-z", base, head, "--")
    fields = out.split(b"\0")
    if fields and fields[-1] == b"":
        fields.pop()
    if len(fields) % 2:
        raise CheckError("unexpected output from git diff")
    entries = []
    for meta, raw_path in zip(fields[0::2], fields[1::2]):
        try:
            parts = meta.decode("ascii").split(" ")
        except UnicodeDecodeError as err:
            raise CheckError("unexpected output from git diff") from err
        if len(parts) != 5 or not parts[0].startswith(":"):
            raise CheckError("unexpected output from git diff")
        path = raw_path.decode("utf-8", "surrogateescape")
        entries.append((path, parts[0][1:], parts[1], parts[2], parts[3]))
    return entries


def blob_size(sha):
    return int(git("cat-file", "-s", sha).strip())


def under_gate_dir(path):
    """Say whether a path lies under a gate-evidence directory at any depth."""
    dirs = path.casefold().split("/")[:-1]
    return any(
        tuple(dirs[start:start + len(gate)]) == gate for start in range(len(dirs)) for gate in GATE_DIRS
    )


def evidence_problem(path, old_mode, new_mode, old_blob, new_blob):
    """Return why a change to a gate-evidence file removes or weakens it, or None."""
    if old_mode == ABSENT_MODE or not under_gate_dir(path):
        return None
    if new_mode == ABSENT_MODE:
        return f"{json.dumps(path)}: gate evidence deleted"
    if old_mode not in REGULAR_MODES or new_mode not in REGULAR_MODES:
        if old_mode != new_mode:
            return f"{json.dumps(path)}: gate evidence changed type ({old_mode} to {new_mode})"
        if old_mode == "160000":
            return f"{json.dumps(path)}: gate evidence is a submodule whose change cannot be measured"
    old_size, new_size = blob_size(old_blob), blob_size(new_blob)
    if new_size < old_size:
        return f"{json.dumps(path)}: gate evidence shrinks from {old_size} to {new_size} bytes"
    return None


def in_tests_named_dir(folded_path):
    """Say whether a case-folded path lies under a directory whose name ends with "tests"."""
    return any(part.endswith("tests") for part in folded_path.split("/")[:-1])


def read_side(mode, blob):
    """Return a side's blob bytes, empty when it is absent or not a regular file."""
    return git("cat-file", "blob", blob) if mode in REGULAR_MODES else b""


def marker_problems(path, old_mode, new_mode, old_blob, new_blob):
    """Return a problem for each disabling marker added, or test marker removed, in one file."""
    folded = path.casefold()
    added, removed = [], []
    if folded.endswith(SOURCE_EXTENSIONS):
        added += ADDED_MARKERS
        removed += REMOVED_MARKERS
    if in_tests_named_dir(folded):
        removed.append(TEST_METHOD)
    if folded.rsplit("/", 1)[-1] == "cargo.toml":
        added += CARGO_MARKERS
    if not added and not removed:
        return []
    for mode, blob in ((old_mode, old_blob), (new_mode, new_blob)):
        if mode in REGULAR_MODES and blob_size(blob) > FILE_CAP_BYTES:
            return [f"{json.dumps(path)}: larger than {FILE_CAP_BYTES} bytes, so it cannot be checked"]
    old, new = read_side(old_mode, old_blob), read_side(new_mode, new_blob)
    problems = []
    for name, pattern in added:
        count = len(pattern.findall(new)) - len(pattern.findall(old))
        if count > 0:
            problems.append(f"{json.dumps(path)}: adds {count} {name} marker(s), which ignore or disable a test")
    for name, pattern in removed:
        count = len(pattern.findall(old)) - len(pattern.findall(new))
        if count > 0:
            problems.append(f"{json.dumps(path)}: removes {count} {name}(s)")
    return problems


def main(argv):
    if len(argv) != 3:
        print("::error::usage: check_gate_evidence.py BASE HEAD")
        return 2
    problems = []
    try:
        base = resolve_commit(argv[1])
        head = resolve_commit(argv[2])
        merge_base = git("merge-base", base, head).decode("ascii").strip()
        for entry in changed_entries(merge_base, head):
            problem = evidence_problem(*entry)
            if problem:
                problems.append(problem)
            problems += marker_problems(*entry)
    except (CheckError, ValueError) as err:
        print(f"::error::The gate-evidence check could not decide: {err}")
        return 2
    if not problems:
        print("Gate-evidence check passed.")
        return 0
    for problem in problems:
        print(f"::error::{problem}")
    print(
        "::error::Removing or weakening gate evidence needs maintainer approval (ADR 0047 item 6). "
        "The maintainer-approval mechanism is not defined yet; it is owed with the agent-identity "
        "ticket. Until it exists this check fails unconditionally, and this pull request cannot merge."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
