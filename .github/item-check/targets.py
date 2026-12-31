#!/usr/bin/env python3
"""Writes down what the item check has to read: every library and program of the workspace (ADR 0045).

Usage: targets.py FOLDER

FOLDER holds `metadata.json`, the output of `cargo metadata --no-deps`. The script writes `own`, the names of Kexat's libraries, and `targets`, one `<crate>.lib` or `<crate>.bin` for each file of records that has to exist. Exit code: 0 done, 1 the workspace holds something that the check would not read.
"""

import json
import pathlib
import sys


def read(packages):
    """Returns the names of the libraries and the targets, or stops with the reason."""
    own, targets = set(), set()
    for package in packages:
        if package["features"]:
            sys.exit(f"::error::{package['name']} has features of its own, so one run does not read what each program is built from.")
        for target in package["targets"]:
            kinds = set(target["kind"])
            name = target["name"].replace("-", "_")
            if kinds == {"lib"}:
                own.add(name)
                found = f"{name}.lib"
            elif kinds == {"bin"}:
                found = f"{name}.bin"
            elif kinds <= {"test", "example", "bench"}:
                continue  # The list does not bind tests.
            else:
                sys.exit(f"::error::{package['name']} has a target that this check does not read: {sorted(kinds)}")
            if found in targets:
                sys.exit(f"::error::Two targets have the name {found}, so one would hide the records of the other.")
            targets.add(found)
    if not targets:
        sys.exit("::error::The workspace has nothing to read.")
    return own, targets


def main(arguments):
    folder = pathlib.Path(arguments[0])
    own, targets = read(json.loads((folder / "metadata.json").read_text(encoding="utf-8"))["packages"])
    (folder / "own").write_text(" ".join(sorted(own)), encoding="utf-8")
    (folder / "targets").write_text(" ".join(sorted(targets)), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1:])
