#!/usr/bin/env python3
"""Check that every file, link and submodule link of a commit is a regular file.

Usage: check_file_modes.py COMMIT

The other check scripts and the reviews are written for files, so nothing that `git ls-tree -r` lists
for COMMIT may have a mode other than 100644 or 100755. That rules out submodule links and symbolic
links. The listing goes into folders and does not name them, so an empty folder is not seen.

The tree is read as git objects of COMMIT, never from the working tree. A path is pull request text,
so it is printed only through log_text.quoted, on a line that starts with `::error::`.

Exit codes: 0 when the rule holds, 1 when it is broken, 2 when the check cannot decide (fail
closed): no such commit, an empty tree, output of git that cannot be read, or a listing over the cap.
"""

import os
import re
import subprocess
import sys
import threading

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

GIT_TIMEOUT_SECONDS = 120
HASH_CAP_BYTES = 1 << 10
LISTING_CAP_BYTES = 8 << 20
MAX_REPORTED = 200
REGULAR_MODES = ("100644", "100755")
RECORD = re.compile(rb"([0-7]{6}) [a-z]+ [0-9a-f]+\t(.+)", re.DOTALL)


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def git(cap, *args):
    """Run git and return at most CAP bytes of its standard output, failing when there is more."""
    try:
        with subprocess.Popen(["git", *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as process:
            # A timer, since the limit must also end a read that waits for a git that hangs.
            timer = threading.Timer(GIT_TIMEOUT_SECONDS, process.kill)
            timer.start()
            try:
                out = process.stdout.read(cap + 1)
                if len(out) > cap:
                    process.kill()
                    raise CheckError(f"the output of git {args[0]} is larger than {cap} bytes")
                code = process.wait()
            finally:
                timer.cancel()
    except OSError as err:
        raise CheckError(f"git {args[0]} could not run") from err
    if code != 0:
        raise CheckError(f"git {args[0]} failed")
    return out


def resolve_commit(rev):
    """Return the full hash of a commit, refusing anything git could read as an option."""
    if not rev or rev.startswith("-"):
        raise CheckError("the argument is not a commit")
    return git(HASH_CAP_BYTES, "rev-parse", "--verify", "--quiet", "--end-of-options", rev + "^{commit}").decode("ascii").strip()


def refused_entries(commit):
    """Return (path, mode) for every entry of COMMIT that is not a regular file."""
    out = git(LISTING_CAP_BYTES, "ls-tree", "-r", "-z", "--full-tree", commit)
    if not out.endswith(b"\0"):
        raise CheckError("the tree is empty or its listing is cut off")
    refused = []
    for record in out[:-1].split(b"\0"):
        match = RECORD.fullmatch(record)
        if not match:
            raise CheckError("unexpected output from git ls-tree")
        mode = match.group(1).decode("ascii")
        if mode not in REGULAR_MODES:
            refused.append((match.group(2).decode("utf-8", "surrogateescape"), mode))
    return refused


def main(argv):
    if len(argv) != 2:
        print("::error::usage: check_file_modes.py COMMIT")
        return 2
    try:
        refused = refused_entries(resolve_commit(argv[1]))
    except (CheckError, ValueError) as err:
        print(f"::error::The file mode check could not decide: {err}")
        return 2
    for path, mode in refused[:MAX_REPORTED]:
        print(f"::error::{quoted(path)} has mode {mode}; only regular files (100644, 100755) may be in the tree.")
    if len(refused) > MAX_REPORTED:
        print(f"::error::{len(refused) - MAX_REPORTED} more entries not shown.")
    if refused:
        print(f"File mode check failed: {len(refused)} refused.")
        return 1
    print("File mode check passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
