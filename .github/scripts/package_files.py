#!/usr/bin/env python3
"""The published file and the index line of each outside package of the lockfiles, which each release carries (ADR 0044, amendment on fetched packages, item 6).

Usage, in the root folder of the checkout:
  package_files.py collect SOURCE FOLDER     Copy them from the Cargo home that fetched the packages. SOURCE is its registry/src/<registry>, as for check_fetched.py.
  package_files.py registry FOLDER REGISTRY  Make a local registry of Cargo from them, to build again when crates.io no longer has a package.

FOLDER holds two files for each package: NAME-VERSION.crate as published, and NAME-VERSION.json, its line of the crates.io index with a line end. third_party/package-files.txt lists the SHA-256 of all
of them, in the form that `shasum -a 256 -c` reads. Each use compares FOLDER with this list. After a difference it names each one and prints the list that fits, and no local registry is made.

Exit codes: 0 when the files are those of the list, 1 when they differ from it, 2 when the script cannot decide (fail closed).
"""

import hashlib
import os
import sys
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import CheckError  # noqa: E402
from check_fetched import INDEX_FORM, index_line, outside_packages  # noqa: E402
from log_text import quoted  # noqa: E402

LIST = "third_party/package-files.txt"


def sha256(content):
    """Return the SHA-256 of these bytes as text."""
    return hashlib.sha256(content).hexdigest()


def index_file(index, name):
    """Return where the index keeps the lines of a package, in the layout that crates.io, the Cargo home and a local registry share."""
    low = name.lower()
    return index / (str(len(low)) if len(low) < 3 else f"3/{low[0]}" if len(low) == 3 else f"{low[:2]}/{low[2:4]}") / low


def collect(root, source, folder):
    """Copy the published file and the index line of each outside package into a new folder."""
    folder.mkdir()
    index = source.parents[1] / "index" / source.name / ".cache"
    for name, version, checksum in sorted(outside_packages(root)):
        crate = (source.parents[1] / "cache" / source.name / f"{name}-{version}.crate").read_bytes()
        if not sha256(crate) == checksum == index_line(index, name, version)["cksum"]:
            raise CheckError(f"{name} {version}: the published file or the index has another checksum than the lockfile")
        _, *texts = index_file(index, name).read_bytes()[len(INDEX_FORM):].split(b"\0")
        (folder / f"{name}-{version}.crate").write_bytes(crate)
        (folder / f"{name}-{version}.json").write_bytes(texts[texts.index(version.encode()) + 1] + b"\n")


def differences(root, folder):
    """Return the differences between the files of the folder, the list and the lockfiles, and the list that fits."""
    expected = {f"{name}-{version}.{kind}" for name, version, _ in outside_packages(root) for kind in ("crate", "json")}
    found = {path.name: sha256(path.read_bytes()) for path in folder.iterdir()}
    fitting = "".join(f"{found[name]}  {name}\n" for name in sorted(found))
    listed = {}
    for line in (root / LIST).read_text(encoding="utf-8").splitlines() if (root / LIST).exists() else []:
        value, _, name = line.partition("  ")
        if name in listed:
            raise CheckError(f"{LIST} names a file twice: {name}")
        listed[name] = value
    differs = [f"{name}: it is missing" for name in sorted((expected | listed.keys()) - found.keys())]
    differs += [f"{name}: no lockfile names this package" for name in sorted((found.keys() | listed.keys()) - expected)]
    differs += [f"{name}: {'it is not in the list' if name not in listed else 'the list has another SHA-256'}" for name in sorted(found) if listed.get(name) != found[name]]
    return differs, fitting


def make_registry(root, folder, registry):
    """Make the folder that Cargo reads as a local registry: the published files, and one index file for each name."""
    index = registry / "index"
    index.mkdir(parents=True)
    for name, version, _ in sorted(outside_packages(root)):
        (registry / f"{name}-{version}.crate").write_bytes((folder / f"{name}-{version}.crate").read_bytes())
        lines = index_file(index, name)
        lines.parent.mkdir(parents=True, exist_ok=True)
        with lines.open("ab") as file:
            file.write((folder / f"{name}-{version}.json").read_bytes())


def main():
    """Do what the command line names, print the result and return the exit code."""
    try:
        if len(sys.argv) != 4 or sys.argv[1] not in ("collect", "registry"):
            raise CheckError("usage: package_files.py collect SOURCE FOLDER | registry FOLDER REGISTRY")
        root, first, second = Path.cwd(), Path(sys.argv[2]), Path(sys.argv[3])
        folder = second if sys.argv[1] == "collect" else first
        if sys.argv[1] == "collect":
            collect(root, first, folder)
        differs, fitting = differences(root, folder)
        if not differs and sys.argv[1] == "registry":
            make_registry(root, folder, second)
    except (CheckError, OSError, ValueError, KeyError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in differs:
        print(f"::error::{quoted(line)}")
    if differs:
        print(f"The list that fits these files, for {LIST}:\n{fitting}End of the list.")
        return 1
    print(f"All {len(fitting.splitlines())} files of the outside packages are as listed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
