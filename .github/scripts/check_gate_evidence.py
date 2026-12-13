#!/usr/bin/env python3
"""Fail a change that removes or weakens gate evidence (ADR 0047 item 6, decision 7).

Usage: check_gate_evidence.py BASE HEAD

The change is the diff from the merge base of BASE and HEAD to HEAD. It fails when:

- a file under a `fuzz/`, `Fixtures/compat/`, `Vectors/` or `tests/` directory, at any
  depth and without regard to case, is deleted, shrinks, or changes type (for example to a
  symbolic link). Renames are off, so moving such a file counts as deleting it;
- a source file gains an ignored or disabled test marker (the patterns in MARKERS below):
  the Rust ignore attribute (with or without a reason, spaces allowed), the XCTest skip
  error in Swift, or a skip method call as JavaScript and Python test tools use. A marker
  counts as added when the file holds more of it than before, so editing or moving an
  existing marker does not fail. Only source files are scanned (the extensions below):
  Markdown and other prose may name a marker without disabling anything.

Adding corpus files, fixtures, vectors or tests never fails this check.

ADR 0047 says this check fails the pull request "unless a maintainer approved it", but it
defines no mechanism this check can read to learn of that approval. Inventing one here would
create an unreviewed bypass of a guard (AGENTS.md section 3 rule 3), so the check fails
unconditionally on any finding and says so. A maintainer settles such a pull request outside
this check until an ADR defines the mechanism.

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
MARKERS = (
    ("Rust ignore attribute", re.compile(rb"#\s*\[\s*" + b"ign" + rb"ore\b")),
    ("Swift XCTest skip", re.compile(rb"\b" + b"XCT" + b"Skip")),
    ("skip call", re.compile(rb"\." + b"skip" + rb"\s*\(")),
)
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


def marker_problems(path, old_mode, new_mode, old_blob, new_blob):
    """Return a problem for each ignored-test marker the change adds to a source file."""
    if new_mode not in REGULAR_MODES or not path.casefold().endswith(SOURCE_EXTENSIONS):
        return []
    sizes = [blob_size(new_blob)]
    if old_mode in REGULAR_MODES:
        sizes.append(blob_size(old_blob))
    if max(sizes) > FILE_CAP_BYTES:
        return [f"{json.dumps(path)}: larger than {FILE_CAP_BYTES} bytes, so it cannot be checked"]
    new = git("cat-file", "blob", new_blob)
    old = git("cat-file", "blob", old_blob) if old_mode in REGULAR_MODES else b""
    problems = []
    for name, pattern in MARKERS:
        added = len(pattern.findall(new)) - len(pattern.findall(old))
        if added > 0:
            problems.append(f"{json.dumps(path)}: adds {added} {name} marker(s), which ignore or disable a test")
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
        "ADR 0047 defines no mechanism this check can read for that approval, so it fails "
        "unconditionally; a maintainer must settle this pull request."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
