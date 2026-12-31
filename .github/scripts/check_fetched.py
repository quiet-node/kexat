#!/usr/bin/env python3
"""Check the packages that Cargo fetched, before anything compiles: each declares the licence of its row in third_party/ALLOWLIST.md, the unpacked files are the published ones, and Cargo gives it the dependencies that its own manifest names (ADR 0044, amendment on fetched packages, items 1 and 5).

Usage, in the root folder of the checkout, after `cargo fetch` and ahead of the first build:
  check_fetched.py FOLDER      FOLDER is registry/src/<registry> of the Cargo home and holds the unpacked packages, each in a folder `name-version`; registry/cache/<registry> beside it holds their published files. Without any outside package neither need exist
  check_fetched.py graph       read the output of `cargo metadata --locked --all-features --format-version 1`, and compare the dependencies of each outside package with its manifest

Exit codes: 0 when every rule holds, 1 when one is broken, 2 when the check cannot decide (fail closed).
"""

import json
import os
import sys
import tarfile
import zlib
from pathlib import Path, PurePosixPath

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import LISTS, CheckError, lock_packages, part, read_lists, text_of, toml  # noqa: E402
from log_text import quoted  # noqa: E402


def stop(error):
    """Raise the error of a folder that cannot be listed: `os.walk` would skip the folder, and the compiler can still read a file in it."""
    raise error


def differs(crate, folder):
    """Return whether the unpacked package is anything but the files of its published file and the marker `.cargo-ok` that Cargo writes into its root folder.

    A reader sees the published file, and the build sees the folder. Cargo makes no links, so each one counts as a difference. Cargo leaves out a published `.cargo-ok` without a message, and where the file system ignores letter case, two names that differ in nothing else become one file.
    """
    top = folder.parent
    published = {PurePosixPath(folder.name, ".cargo-ok")}
    try:
        with tarfile.open(crate, "r:gz") as archive:
            for member in archive:
                if member.isdir():
                    continue
                path = top / member.name
                if not member.isfile() or path.is_symlink() or not path.is_file() or path.stat().st_size != member.size or path.read_bytes() != archive.extractfile(member).read():
                    return True
                published.add(PurePosixPath(member.name))
    except (tarfile.TarError, EOFError, zlib.error) as error:
        raise CheckError(f"{crate.name} cannot be read: {error}") from None
    found = {Path(at, name) for at, folders, names in os.walk(folder, onerror=stop) for name in names + [name for name in folders if Path(at, name).is_symlink()]}
    return {PurePosixPath(path.relative_to(top)) for path in found} != published


def check(root, fetched):
    """Return one line for each fault of an outside package of a lockfile: it has no row, its manifest does not declare the licence that its row records, or its unpacked files are not the published ones. A package that was not fetched stops the check. A fault in the lists is returned alone."""
    lists, bad = read_lists(root)
    if bad:
        return bad
    rows = {key: row for listed in lists.values() for key, row in listed.items()}
    locks = ["Cargo.lock", *(["fuzz/Cargo.lock"] if (root / "fuzz/Cargo.toml").exists() else [])]
    outside = {(package.get("name"), package.get("version")) for lock in locks for package in lock_packages(root, lock) if "source" in package}
    found = []
    for name, version in sorted(outside):
        manifest = f"{name}-{version}/Cargo.toml"
        declared = part(toml(fetched, manifest), "package", dict, manifest)
        if (name, version) not in rows or [declared.get(key) for key in ("name", "version", "license")] != [name, version, rows[name, version]["Declared licence"]]:
            found.append(f"{name} {version}: the fetched package does not declare the licence of {LISTS}")
        if differs(fetched.parents[1] / "cache" / fetched.name / f"{name}-{version}.crate", fetched / f"{name}-{version}"):
            found.append(f"{name} {version}: the unpacked files are not those of the published package")
    return found


def check_graph(text):
    """Return one line for each outside package that Cargo would build with other dependencies than its own manifest names.

    When a line of the index names a dependency more, one less or another kind, system or name, the node of the package in `cargo metadata` changes with it, but the entry of the package keeps the dependencies and the features of its Cargo.toml; `test_check_fetched.py` makes such lines. No checksum notices them. Versions are not compared, so a package that needs two versions of another one is refused.

    An optional dependency belongs to the node when a feature that is on names it. Cargo puts it there for `name?/feature` too, although this form alone does not build it, so the check cannot tell it from `name/feature`. Which features are on is compared with the lists by `check_allowlist.py`.
    """
    try:
        metadata = json.loads(text)
        packages = {package["id"]: package for package in metadata["packages"]}
        libraries = {key: next((target["name"] for target in package["targets"] if {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"} & set(target["kind"])), "") for key, package in packages.items()}
        found = []
        for node in metadata["resolve"]["nodes"]:
            package = packages[node["id"]]
            if package["source"] is None:
                continue
            library = {packages[dep["pkg"]]["name"]: libraries[dep["pkg"]] for dep in node["deps"]}
            graph = {(dep["name"], packages[dep["pkg"]]["name"], use["kind"], use["target"]) for dep in node["deps"] for use in dep["dep_kinds"]}
            features, table = set(node["features"]), package["features"]
            values = {value for feature in features for value in table.get(feature, [])}
            others = {value for value in values if value.startswith("dep:") or "/" in value}
            switched_on = {value.removeprefix("dep:").split("/")[0].removesuffix("?") for value in others}
            named = {
                ((dep["rename"] or library.get(dep["name"], dep["name"])).replace("-", "_"), dep["name"], dep["kind"], dep["target"])
                for dep in package["dependencies"]
                if dep["kind"] != "dev" and (not dep["optional"] or (dep["rename"] or dep["name"]) in switched_on)
            }
            if len(library) != len(node["deps"]) or graph != named or not values - others <= features <= set(table):
                found.append(f"{package['name']} {package['version']}: Cargo gives this package other dependencies than its own manifest names, or two versions of one package")
    except (KeyError, TypeError, AttributeError) as error:
        raise CheckError(f"the output of cargo metadata has another form than expected: {error!r}") from None
    return found


def main():
    """Check what the command line names, print the result and return the exit code."""
    try:
        if len(sys.argv) != 2:
            raise CheckError("usage: check_fetched.py FOLDER | graph")
        if sys.argv[1] == "graph":
            found = check_graph(text_of(sys.stdin.buffer, "the output of cargo metadata"))
        else:
            found = check(Path.cwd(), Path(sys.argv[1]))
    except (CheckError, OSError, ValueError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in found:
        print(f"::error::{quoted(line)}")
    if not found:
        print("Check of the fetched packages passed.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
