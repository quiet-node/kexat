#!/usr/bin/env python3
"""Say whether a file that the macOS job of the script tests depends on differs from a commit.

Usage: macos_inputs.py COMMIT

It compares COMMIT with the checked-out commit and prints `unchanged` when none of those files
differs and `changed` when one does. The files are the inputs of ADR 0054, amendment of
2026-12-28: what stands under experiments/F3-S3/, each file directly in experiments/, the runner of
the experiment tests, this file and the harness workflow. The workflow takes the answer of the copy
that the main branch holds, and takes a hosted Mac on every answer but `unchanged`.

Exit codes: 0 with an answer; 2 on a wrong call; another status, with no answer, when git fails.
"""

import re
import subprocess
import sys

INPUT = re.compile(rb"experiments/(?:F3-S3/.*|[^/]*)|\.github/scripts/(?:run_experiment_tests|macos_inputs)\.py|\.github/workflows/harness\.yml", re.DOTALL)


def main():
    """Print the answer and return the exit code."""
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        print("usage: macos_inputs.py COMMIT", file=sys.stderr)
        return 2
    # A setting of the commit must not hide a change of a submodule, and a rename counts for both of its paths.
    command = ["git", "diff", "--name-only", "-z", "--no-renames", "--ignore-submodules=none", sys.argv[1], "HEAD", "--"]
    paths = subprocess.run(command, stdout=subprocess.PIPE, check=True).stdout.split(b"\0")[:-1]
    print("changed" if any(INPUT.fullmatch(path) for path in paths) else "unchanged")
    return 0


if __name__ == "__main__":
    sys.exit(main())
