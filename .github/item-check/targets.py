#!/usr/bin/env python3
"""Writes down what the item check has to read: every library and program of the workspace (ADR 0045).

Usage: targets.py FOLDER

FOLDER holds `metadata.json`, the output of `cargo metadata`. The script writes `packages`, `own`, the names of Kexat's libraries, and `targets`, one `<crate>.lib` or `<crate>.bin` for each target that needs records. Exit code: 0 done, 1 the workspace holds something that the check would not read.
"""

import json
import pathlib
import sys


# What Cargo calls a target that other code can use as a crate.
LIBRARIES = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}
RUST = {"core", "alloc", "std", "proc_macro", "test", "std_detect"}


def crates(package, kinds):
    """Returns the crate names of the targets of these kinds."""
    return {target["name"].replace("-", "_") for target in package["targets"] if kinds & set(target["kind"])}


def one_owner(packages, outside):
    """Stops when two packages have a crate of one name, or an outside one has the name of a crate of Rust: the reader tells crates apart by name alone, and it passes over those of Rust."""
    taken = {name: "Rust" for name in RUST}
    for package in outside:
        for name in sorted(crates(package, LIBRARIES)):
            # Two versions of one package share their name.
            if taken.setdefault(name, package["name"]) != package["name"] or name in RUST:
                sys.exit(f"::error::The outside package {package['name']} has a library of the name {name}, and so has {taken[name] if name not in RUST else 'Rust'}.")
    for package in packages:
        for name in sorted(crates(package, LIBRARIES | {"bin"})):
            if name in taken:
                sys.exit(f"::error::{package['name']} has a crate of the name {name}, and so has {taken[name]}.")
        taken.update(dict.fromkeys(crates(package, LIBRARIES | {"bin"}), package["name"]))


def read(packages):
    """Returns the names of the libraries and the targets, or stops with the reason."""
    own, targets = set(), set()
    for package in packages:
        kinds_of_all = {kind for target in package["targets"] for kind in target["kind"]}
        if package["features"] and "bin" in kinds_of_all:
            sys.exit(f"::error::{package['name']} holds a program and has features of its own, so this check does not know which of them a release turns on.")
        if package["features"]:
            print(f"{package['name']} has features: {', '.join(sorted(package['features']))}. Code behind one that no program turns on is not read.")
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
    metadata = json.loads((folder / "metadata.json").read_text(encoding="utf-8"))
    packages = [package for package in metadata["packages"] if package["id"] in metadata["workspace_members"]]
    one_owner(packages, [package for package in metadata["packages"] if package not in packages])
    own, targets = read(packages)
    (folder / "packages").write_text(" ".join(package["name"] for package in packages if any(set(target["kind"]) & {"lib", "bin"} for target in package["targets"])), encoding="utf-8")
    (folder / "own").write_text(" ".join(sorted(own)), encoding="utf-8")
    (folder / "targets").write_text(" ".join(sorted(targets)), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1:])
