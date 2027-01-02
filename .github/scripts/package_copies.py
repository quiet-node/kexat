#!/usr/bin/env python3
"""Copy the published file and the index line of every outside package of the lock files into a new folder, and compare the copies with their list (ADR 0044, amendment of 2026-12-31 on fetched packages, item 6).

Usage, in the root folder of the checkout, after check_fetched.py has passed and before anything compiles:
  package_copies.py FOLDER COPIES

FOLDER is registry/src/<registry> of the Cargo home, as for check_fetched.py. COPIES is made here and is a local registry of Cargo: the files `name-version.crate`, and for each package the file in `index/` that Cargo looks for, with one line for each version. Cargo can build from this folder without crates.io.

The list holds the SHA-256 of each of these files, in the form that `sha256sum --check` reads. It is a file of the repository, so the signed tag of a release covers it. The list follows the lock files, and a pull request that changes one of them may not change the list with it (AGENTS.md section 12). So a difference is no refusal here: it gets an exit code of its own, and the release workflow publishes nothing from such a run.

Exit codes: 0 when the copies are those of the list, 2 when a copy cannot be made or the list cannot be read, 3 when the list differs.
"""

import hashlib
import os
import sys
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import CRATES_IO, CheckError, lock_packages  # noqa: E402
from check_fetched import index_line  # noqa: E402
from log_text import quoted  # noqa: E402

LIST = ".github/package-copies.sha256"
LOCKS = ("Cargo.lock", "fuzz/Cargo.lock")


def outside_packages(root):
    """Return the name, the version and the checksum of each outside package of the lock files, sorted."""
    found = set()
    for lock in LOCKS:
        if lock != LOCKS[0] and not (root / lock).exists():
            continue
        for package in lock_packages(root, lock):
            if "source" not in package:
                continue
            if package["source"] != CRATES_IO or "checksum" not in package:
                raise CheckError(f"{lock}: {package['name']} does not come from crates.io with a checksum")
            found.add((package["name"], package["version"], package["checksum"]))
    return sorted(found)


def copy(packages, folder, copies):
    """Write the files of the local registry. Each package is compared with its checksum in the lock file, and its line of the index has to name the same one."""
    registry = folder.parents[1]
    cache, index = registry / "cache" / folder.name, registry / "index" / folder.name / ".cache"
    copies.mkdir()
    for name, version, checksum in packages:
        crate = f"{name}-{version}.crate"
        data = (cache / crate).read_bytes()
        line = index_line(index, name, version)
        if hashlib.sha256(data).hexdigest() != checksum or line["cksum"] != checksum:
            raise CheckError(f"{crate} or its line of the index has another checksum than the lock file")
        (copies / crate).write_bytes(data)
        # `index_line` has checked the form of this file: after the texts of its head, each version stands in front of its line.
        [stored] = (path for path in index.rglob(name.lower()) if path.is_file())
        texts = stored.read_bytes().split(b"\0")
        target = copies / "index" / stored.relative_to(index)
        target.parent.mkdir(parents=True, exist_ok=True)
        with target.open("ab") as file:
            file.write(texts[texts.index(version.encode()) + 1] + b"\n")


def sums(copies):
    """Return the list of the copies."""
    files = sorted(path.relative_to(copies).as_posix() for path in copies.rglob("*") if path.is_file())
    return "".join(f"{hashlib.sha256((copies / name).read_bytes()).hexdigest()}  {name}\n" for name in files)


def main(arguments):
    """Make the copies, compare them with the list, print the result and return the exit code."""
    try:
        if len(arguments) != 2:
            raise CheckError("usage: package_copies.py FOLDER COPIES")
        root, copies = Path.cwd(), Path(arguments[1])
        packages = outside_packages(root)
        copy(packages, Path(arguments[0]), copies)
        made, listed = sums(copies), (root / LIST).read_text(encoding="utf-8")
    except (CheckError, OSError, ValueError, KeyError) as error:
        print(f"::error::The copies of the outside packages could not be made or compared: {quoted(str(error))}")
        return 2
    if made == listed:
        print(f"The copies of {len(packages)} outside packages are those of the list.")
        return 0
    for line in sorted(set(made.splitlines()) ^ set(listed.splitlines())):
        print(f"::warning::{'only in the list' if line in listed.splitlines() else 'not in the list'}: {quoted(line)}")
    print(f"::warning::{LIST} is not the list of these copies. No release is published from a commit in this state. The new list:")
    print(made, end="")
    return 3


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
