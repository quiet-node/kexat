#!/usr/bin/env python3
"""Lint the lines a change adds to text files.

Usage: lint_text.py BASE HEAD

The change is the diff from the merge base of BASE and HEAD to HEAD. For each regular file
the change adds or modifies, the lines that are new to the file are linted; lines the base
already had, moved or not, are not, so violations already on `main` do not fail an unrelated
change. Rules:

- no em dash (U+2014) in any text file (AGENTS.md section 3 rule 7);
- in code files (`.rs`, `.swift`, `.js`, `.py`, `.sh`), no to-do marker without an issue
  reference such as `#12` or an `/issues/12` link on the same line (AGENTS.md section 7.4).

The file contents are read as blobs by hash and compared in Python, never through
`git diff`, so `.gitattributes`, diff drivers and text conversion cannot hide a file. A file
larger than the cap fails the lint instead of being skipped, so padding cannot bypass it.
Every changed file with a text extension is linted, and a NUL byte in one fails, so a NUL
cannot turn a text file into a skipped binary. A file with any other name is linted unless
it holds a NUL byte, which marks it binary. The em dash is found by its UTF-8 byte sequence,
so an invalid UTF-8 byte elsewhere in a file cannot hide it. Symbolic links and submodules
are not linted.

Exit codes: 0 when no added line breaks a rule, 1 when any does, 2 when the lint cannot
decide (fail closed).
"""

import json
import os
import re
import subprocess
import sys
from collections import Counter

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

GIT_TIMEOUT_SECONDS = 120
FILE_CAP_BYTES = 8 << 20
MAX_REPORTED = 200
REGULAR_MODES = ("100644", "100755")

EM_DASH = chr(0x2014).encode("utf-8")
# The marker is built from parts so this file passes its own lint.
TASK_MARKER = re.compile(r"\b" + "TO" + "DO" + r"\b")
ISSUE_REFERENCE = re.compile(r"#[0-9]+\b|/issues/[0-9]+\b")
CODE_EXTENSIONS = (".rs", ".swift", ".js", ".py", ".sh")
TEXT_EXTENSIONS = CODE_EXTENSIONS + (
    ".md", ".txt", ".yml", ".yaml", ".toml", ".json", ".cfg", ".ini", ".csv", ".html", ".css", ".xml",
    ".plist", ".entitlements", ".ts", ".tsx", ".jsx", ".mjs", ".cjs", ".m", ".mm", ".h", ".c",
    ".gitignore", ".gitattributes",
)


class CheckError(Exception):
    """The lint cannot decide; the script exits 2."""


def git(*args):
    """Run git with literal pathspecs and return its standard output as bytes."""
    try:
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args], stdin=subprocess.DEVNULL, capture_output=True, timeout=GIT_TIMEOUT_SECONDS
        )
    except (OSError, subprocess.TimeoutExpired) as err:
        raise CheckError(f"git could not run: {err}") from err
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip()
        raise CheckError(f"git {args[0]} failed: {quoted(detail)}")
    return result.stdout


def resolve_commit(rev):
    """Return the full hash of a commit, refusing anything git could read as an option."""
    if not rev or rev.startswith("-"):
        raise CheckError(f"not a commit: {json.dumps(rev)}")
    out = git("rev-parse", "--verify", "--quiet", "--end-of-options", rev + "^{commit}")
    return out.decode("ascii").strip()


def changed_entries(base, head):
    """Return (path, old mode, new mode, old blob, new blob) for each changed path."""
    out = git("diff", "--no-renames", "--ignore-submodules=none", "--no-abbrev", "--raw", "-z", base, head, "--")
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


def added_lines(old, new):
    """Yield (line number, line) for each line of NEW that OLD does not already hold.

    Lines are matched as a multiset, so a moved line is not new and an extra copy of an
    existing line is.
    """
    remaining = Counter(old.split(b"\n"))
    for number, line in enumerate(new.split(b"\n"), 1):
        if remaining[line] > 0:
            remaining[line] -= 1
        else:
            yield number, line


def lint_entry(path, old_mode, new_mode, old_blob, new_blob):
    """Return the problems in one changed file, or a note when it is not linted."""
    if new_mode not in REGULAR_MODES:
        return [], None
    if blob_size(new_blob) > FILE_CAP_BYTES:
        return [f"{json.dumps(path)}: larger than {FILE_CAP_BYTES} bytes, so it cannot be linted"], None
    new = git("cat-file", "blob", new_blob)
    folded = path.casefold()
    problems = []
    if folded.endswith(TEXT_EXTENSIONS):
        if b"\0" in new:
            problems.append(f"{json.dumps(path)}: NUL byte in a text file")
    elif b"\0" in new:
        return [], f"skipped binary file {quoted(path)}"
    old = b""
    if old_mode in REGULAR_MODES and blob_size(old_blob) <= FILE_CAP_BYTES:
        old = git("cat-file", "blob", old_blob)
    is_code = folded.endswith(CODE_EXTENSIONS)
    for number, line in added_lines(old, new):
        where = f"{json.dumps(path)}:{number}"
        if EM_DASH in line:
            problems.append(f"{where}: em dash; use a colon, comma, semicolon or period")
        if is_code:
            text = line.decode("utf-8", "replace")
            if TASK_MARKER.search(text) and not ISSUE_REFERENCE.search(text):
                problems.append(f"{where}: to-do marker without an issue reference")
    return problems, None


def main(argv):
    if len(argv) != 3:
        print("::error::usage: lint_text.py BASE HEAD")
        return 2
    problems = []
    try:
        base = resolve_commit(argv[1])
        head = resolve_commit(argv[2])
        merge_base = git("merge-base", base, head).decode("ascii").strip()
        for entry in changed_entries(merge_base, head):
            found, note = lint_entry(*entry)
            problems += found
            if note:
                print(note)
    except (CheckError, ValueError) as err:
        print(f"::error::The text lint could not decide: {err}")
        return 2
    for problem in problems[:MAX_REPORTED]:
        print(f"::error::{problem}")
    if len(problems) > MAX_REPORTED:
        print(f"::error::{len(problems) - MAX_REPORTED} more problems not shown.")
    if problems:
        print(f"Text lint failed with {len(problems)} problems in added lines.")
        return 1
    print("Text lint passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
