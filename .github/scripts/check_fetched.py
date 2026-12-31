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


def switched_on(asked, table, optional):
    """Return the features that are on in a package when `asked` names some of them; `table` is its list of features, `optional` holds the names of its optional dependencies."""
    features, open_ones = set(), set(asked) & set(table)
    while open_ones:
        feature = open_ones.pop()
        features.add(feature)
        for value in table[feature]:
            dependency, slash, _ = value.partition("/")
            # `name/feature` switches the feature `name` on as well, but only for an optional dependency.
            wanted = dependency if not slash or dependency in optional else None
            if wanted in table and wanted not in features:
                open_ones.add(wanted)
    return features


def check_graph(text):
    """Return one line for each outside package that Cargo would build with other dependencies or features than the manifests ask for.

    When a line of the index differs from the Cargo.toml of its package, the nodes in `cargo metadata` follow the line, but the entries of the packages keep what their manifests say; `test_check_fetched.py` makes such lines. No checksum notices them. So the dependencies and features of each node are worked out again from the entries. Versions are not compared, and a package that needs two versions of another one is refused.

    An optional dependency belongs to the node when a feature that is on names it. Cargo puts it there for `name?/feature` too, although this form alone does not build it, so the check cannot tell it from `name/feature`.
    """
    try:
        metadata = json.loads(text)
        packages = {package["id"]: package for package in metadata["packages"]}
        libraries = {key: next((target["name"] for target in package["targets"] if {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"} & set(target["kind"])), "") for key, package in packages.items()}
        asked, wrong = {key: set() for key in packages}, set()
        for node in metadata["resolve"]["nodes"]:
            package = packages[node["id"]]
            outside = package["source"] is not None
            found = {packages[dep["pkg"]]["name"]: dep["pkg"] for dep in node["deps"]}
            values = [value.removeprefix("dep:").partition("/") for feature in node["features"] for value in package["features"].get(feature, []) if value.startswith("dep:") or "/" in value]
            named = set()
            for dep in package["dependencies"]:
                name = dep["rename"] or dep["name"]
                own = [feature for dependency, _, feature in values if dependency.removesuffix("?") == name]
                if (outside and dep["kind"] == "dev") or (dep["optional"] and not own):
                    continue
                key = found.get(dep["name"])
                named.add(((dep["rename"] or libraries.get(key, name)).replace("-", "_"), key, dep["kind"], dep["target"]))
                asked.setdefault(key, set()).update(dep["features"], own, ["default"] if dep["uses_default_features"] else [])
            graph = {(dep["name"], dep["pkg"], use["kind"], use["target"]) for dep in node["deps"] for use in dep["dep_kinds"]}
            if outside and (len(found) != len(node["deps"]) or graph != named):
                wrong.add(node["id"])
        for node in metadata["resolve"]["nodes"]:
            package = packages[node["id"]]
            optional = {dep["rename"] or dep["name"] for dep in package["dependencies"] if dep["optional"]}
            if package["source"] is not None and set(node["features"]) != switched_on(asked[node["id"]], package["features"], optional):
                wrong.add(node["id"])
    except (KeyError, TypeError, AttributeError) as error:
        raise CheckError(f"the output of cargo metadata has another form than expected: {error!r}") from None
    return [f"{packages[key]['name']} {packages[key]['version']}: Cargo gives this package other dependencies or features than the manifests ask for, or two versions of one package" for key in sorted(wrong)]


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
