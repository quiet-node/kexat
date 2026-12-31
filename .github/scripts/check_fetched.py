#!/usr/bin/env python3
"""Check the packages that Cargo fetched, before anything compiles: each declares the licence of its row in third_party/ALLOWLIST.md, the unpacked files are the published ones, and Cargo gives it the dependencies that its own manifest names (ADR 0044, amendment on fetched packages, items 1 and 5).

Usage, in the root folder of the checkout, after `cargo fetch` and ahead of the first build:
  check_fetched.py FOLDER      FOLDER is registry/src/<registry> of the Cargo home and holds the unpacked packages, each in a folder `name-version`; registry/cache/<registry> beside it holds their published files. Without any outside package neither need exist
  check_fetched.py graph FOLDER   read the output of `cargo metadata --locked --all-features --format-version 1`, and compare what Cargo and the index say about the dependencies of each outside package with its manifest. The index is registry/index/<registry> beside FOLDER

Exit codes: 0 when every rule holds, 1 when one is broken, 2 when the check cannot decide (fail closed).
"""

import gzip
import json
import os
import sys
import tarfile
import zlib
from pathlib import Path, PurePosixPath

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import CRATES_IO, LISTS, CheckError, lock_packages, part, read_lists, text_of, toml  # noqa: E402
from log_text import quoted  # noqa: E402

# How the file starts in which Cargo keeps its lines of the index, and the keys that a line, a dependency in it and a dependency in a manifest may have. Cargo knows more keys of a dependency, among them those for another registry, a path, a repository, a program and a public one: each is refused.
INDEX_FORM = bytes([3, 2, 0, 0, 0])
LINE_KEYS = {"cksum", "deps", "features", "features2", "links", "name", "pubtime", "rust_version", "v", "vers", "yanked"}
DEPENDENCY_KEYS = {"default_features", "features", "kind", "name", "optional", "package", "req", "target"}
MANIFEST_KEYS = {"default-features", "features", "optional", "package", "version"}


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
        with gzip.open(crate) as data, tarfile.open(fileobj=data, mode="r:") as archive:
            end = 0
            for member in archive:
                end = member.offset_data + member.size
                if member.isdir():
                    continue
                path = top / member.name
                if not member.isfile() or path.is_symlink() or not path.is_file() or path.stat().st_size != member.size or path.read_bytes() != archive.extractfile(member).read():
                    return True
                published.add(PurePosixPath(member.name))
            # The loop ends without a word at a damaged entry and never reads the end of the file, which holds the checksum of gzip.
            data.seek(end)
            if data.read().strip(b"\0"):
                raise CheckError(f"{crate.name} holds data after its last entry")
    except (tarfile.TarError, EOFError, zlib.error, gzip.BadGzipFile) as error:
        raise CheckError(f"{crate.name} cannot be read: {error}") from None
    found = {Path(at, name) for at, folders, names in os.walk(folder, onerror=stop) for name in names + [name for name in folders if Path(at, name).is_symlink()]}
    return folder.is_symlink() or (folder / ".cargo-ok").is_symlink() or {PurePosixPath(path.relative_to(top)) for path in found} != published


def outside_packages(root, *locks):
    """Return the name, the version and the checksum of each outside package of these lockfiles."""
    return {(package.get("name"), package.get("version"), package.get("checksum")) for lock in locks for package in lock_packages(root, lock) if "source" in package}


def check(root, fetched):
    """Return one line for each fault of an outside package of a lockfile: it has no row, its manifest does not declare the licence that its row records, or its unpacked files are not the published ones. A package that was not fetched stops the check. A fault in the lists is returned alone."""
    lists, bad = read_lists(root)
    if bad:
        return bad
    rows = {key: row for listed in lists.values() for key, row in listed.items()}
    found = []
    locks = ["Cargo.lock", *(["fuzz/Cargo.lock"] if (root / "fuzz/Cargo.toml").exists() else [])]
    for name, version in sorted({key[:2] for key in outside_packages(root, *locks)}):
        manifest = f"{name}-{version}/Cargo.toml"
        declared = part(toml(fetched, manifest), "package", dict, manifest)
        if (name, version) not in rows or [declared.get(key) for key in ("name", "version", "license")] != [name, version, rows[name, version]["Declared licence"]]:
            found.append(f"{name} {version}: the fetched package does not declare the licence of {LISTS}")
        if differs(fetched.parent.parent / "cache" / fetched.name / f"{name}-{version}.crate", fetched / f"{name}-{version}"):
            found.append(f"{name} {version}: the unpacked files are not those of the published package")
    return found


def once(pairs):
    """Return a JSON object, and stop at a key that stands in it twice: Cargo and this check could each take another value."""
    table = dict(pairs)
    if len(table) != len(pairs):
        raise CheckError("the index names a key twice")
    return table


def index_line(index, name, version):
    """Return the line of the index for one version of a package.

    Cargo reads the line from a file in its home and never compares it with the package. The form of that file is internal to Cargo: five bytes for the version of the form, a text about the age of the file, then a version and its line in JSON by turns, each text with a zero byte at its end. The toolchain is pinned, and any other form stops the check.
    """
    low = name.lower()
    path = index / (str(len(low)) if len(low) < 3 else f"3/{low[0]}" if len(low) == 3 else f"{low[:2]}/{low[2:4]}") / low
    content = path.read_bytes()
    _, *texts, end = content[len(INDEX_FORM):].split(b"\0")
    versions, lines = texts[::2], [json.loads(text, object_pairs_hook=once) for text in texts[1::2]]
    if not content.startswith(INDEX_FORM) or end or [line["vers"].encode() for line in lines] != versions or len(set(versions)) != len(versions) or version.encode() not in versions:
        raise CheckError(f"{name}: the stored index has another form than expected, or no line for {version}")
    line = lines[versions.index(version.encode())]
    if line["name"] != name or not line.keys() <= LINE_KEYS or any(dependency.keys() - DEPENDENCY_KEYS for dependency in line["deps"]) or line["features"].keys() & (line.get("features2") or {}).keys():
        raise CheckError(f"{name} {version}: the line of the index has another form than expected")
    return line


def entry(dependencies, features):
    """Return the dependencies and the features of a package in the form in which its line of the index and its manifest are compared. Their order means nothing."""
    return sorted(dependencies, key=repr), {feature: sorted(values) for feature, values in features.items()}


def of_index(line):
    """Return the entry that Cargo makes of a line of the index."""
    features = line["features"] | (line.get("features2") or {})
    named = {value for values in features.values() for value in values}
    for dependency in line["deps"]:
        implied = f"dep:{dependency['name']}"
        if dependency["optional"] and implied not in named: # Cargo gives such a dependency a feature of its name.
            features.setdefault(dependency["name"], [implied])
    # A dependency has another name in the code of the package exactly when the line holds the key `package`.
    return entry([(dependency["name"] if dependency.get("package") else None, dependency.get("package") or dependency["name"], dependency["kind"], dependency["target"], dependency["req"], dependency["optional"], dependency["default_features"], sorted(dependency["features"])) for dependency in line["deps"]], features)


def of_manifest(package):
    """Return the entry that Cargo made of the manifest of a package."""
    return entry([(dependency["rename"], dependency["name"], dependency["kind"] or "normal", dependency["target"], dependency["req"], dependency["optional"], dependency["uses_default_features"], sorted(dependency["features"])) for dependency in package["dependencies"]], package["features"])


def from_elsewhere(manifest):
    """Return whether a manifest gives a dependency a key with which it could come from elsewhere than crates.io, or writes such a key or the name of such a table with an underscore in place of the hyphen.

    The output of `cargo metadata` shows neither: of a published package Cargo skips a `path` without a word, and beside the form with the hyphen it skips the other one.
    """
    tables = [manifest, *manifest.get("target", {}).values()]
    named = [dependency for table in tables for key, listed in table.items() if key.endswith("dependencies") for dependency in listed.values()]
    return any(key.endswith("_dependencies") for table in tables for key in table) or any(not isinstance(dependency, str) and dependency.keys() - MANIFEST_KEYS for dependency in named)


def check_graph(text, fetched):
    """Return one line for each outside package whose line of the index differs from its own manifest in the dependencies or the features, whose manifest takes a dependency from elsewhere than crates.io, or to which Cargo gives other dependencies than the manifest names. Each outside package of the lockfile must be in the output.

    No checksum covers the line, and Cargo takes the dependencies and the features of a package from it. In the output of `cargo metadata` the nodes follow the line, but the entries of the packages keep what their manifests say. A line may differ in `yanked`, which changes after the publication and is the matter of cargo-deny, in `pubtime` and `v`, which no manifest holds, and in `links` and `rust_version`: these five play a part only when Cargo chooses versions, and the lockfile has chosen them. The nodes are compared by name and not by version, so a package that needs two versions of another one is refused. So is a line that leaves out a field which Cargo would fill in, as a few old ones do, or that writes the condition of a system in another way than Cargo prints it.
    """
    found, compared = [], set()
    try:
        metadata = json.loads(text)
        outside = outside_packages(Path(metadata["workspace_root"]), "Cargo.lock")
        packages = {package["id"]: package for package in metadata["packages"]}
        for node in metadata["resolve"]["nodes"]:
            package = packages[node["id"]]
            if package["source"] is None:
                continue
            name, version = package["name"], package["version"]
            line = index_line(fetched.parent.parent / "index" / fetched.name / ".cache", name, version)
            if package["source"] != CRATES_IO or (name, version, line["cksum"]) not in outside:
                raise CheckError(f"{name} {version}: the lockfile does not name this package from crates.io with the checksum that the index has")
            compared.add((name, version, line["cksum"]))
            if of_index(line) != of_manifest(package):
                found.append(f"{name} {version}: the line of the crates.io index differs from the manifest of the package")
            if from_elsewhere(toml(fetched, f"{name}-{version}/Cargo.toml")):
                found.append(f"{name} {version}: the manifest takes a dependency from elsewhere than crates.io, or in a form that this check does not know")
            given = [packages[dependency["pkg"]]["name"] for dependency in node["deps"]]
            graph = {(packages[dependency["pkg"]]["name"], use["kind"], use["target"]) for dependency in node["deps"] for use in dependency["dep_kinds"]}
            named = {(dependency["name"], dependency["kind"], dependency["target"]) for dependency in package["dependencies"] if dependency["kind"] != "dev"}
            required = {(dependency["name"], dependency["kind"], dependency["target"]) for dependency in package["dependencies"] if dependency["kind"] != "dev" and not dependency["optional"]}
            if len(set(given)) != len(given) or not required <= graph <= named:
                found.append(f"{name} {version}: Cargo gives this package other dependencies than its manifest names, or two versions of one package")
        if compared != outside:
            raise CheckError("the output of cargo metadata leaves out an outside package of the lockfile")
    except (KeyError, TypeError, AttributeError, RecursionError) as error:
        raise CheckError(f"the index or the output of cargo metadata has another form than expected: {error!r}") from None
    return found


def main():
    """Check what the command line names, print the result and return the exit code."""
    try:
        match sys.argv[1:]:
            case ["graph", folder]:
                found = check_graph(text_of(sys.stdin.buffer, "the output of cargo metadata"), Path(folder))
            case [folder] if folder != "graph":
                found = check(Path.cwd(), Path(folder))
            case _:
                raise CheckError("usage: check_fetched.py FOLDER | graph FOLDER")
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
