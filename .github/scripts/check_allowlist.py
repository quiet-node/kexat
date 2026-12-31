#!/usr/bin/env python3
"""Check which packages and package sources the repository names (ADR 0054, amendment of 2026-12-30, the package check, item 9; ADR 0013, amendment "conditions and checks for the SQLCipher pin", items 5 and 6).

Usage, in the root folder of the checkout:
  check_allowlist.py            check the tracked files; no Cargo is started
  check_allowlist.py build      read the output of `cargo tree --prefix none` for a build, and refuse a package that is never built and a SQLCipher package that ADR 0013 does not record

Exit codes: 0 when every rule holds, 1 when one is broken, 2 when the check cannot decide (fail closed).
"""

import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
LISTS = "third_party/ALLOWLIST.md"
LISTED = ("Product", "Never built", "Test only (fuzz)")
SETTINGS = ".cargo/config.toml"
TOOLCHAIN = "rust-toolchain.toml"
NOT_CHECKED = ("vendor", "experiments")
CAP_BYTES = 8 << 20
WAITING_TIME = {"registry": {"global-min-publish-age": "21 days"}}
VENDORED = {"source": {"crates-io": {"replace-with": "vendored-sources"}, "vendored-sources": {"directory": "vendor"}}}
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.+-]+)?")
SHA256 = re.compile(r"[0-9a-f]{64}")
# The versions and checksums that ADR 0013 records in item 1 of its amendment on the SQLCipher pin.
SQLCIPHER = {
    "rusqlite": ("0.44.0", "18c59678a9392184cbb205d0b162dd5a96950101ed44679c7afbe676dd6e2cb9"),
    "libsqlite3-sys": ("0.41.0", "7afda52a0fe64b054cb7027592478e1121f85e3a81cb767e9920eeb4578572aa"),
    "sqlcipher-src": ("421.0.0", "dbcf02307df45f68565e0dcba007c21db0973d911f1fd5956b24a2cea3f3f899"),
}
OWN_NAME = re.compile(r"kexatd?|kexat-[a-z0-9-]+")
TREE_LINE = re.compile(r"([A-Za-z0-9_-]+) v([0-9][0-9A-Za-z.+-]*)(?: \(.*\))*")


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def read(root, name):
    """Return the text of a file up to the size cap."""
    try:
        with open(root / name, "rb") as file:
            data = file.read(CAP_BYTES + 1)
        if len(data) > CAP_BYTES:
            raise CheckError(f"{name} is larger than {CAP_BYTES} bytes")
        return data.decode("utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise CheckError(f"{name} cannot be read") from error


def toml(root, name):
    """Return the table of a TOML file. Nesting that is too deep for the parser counts as a file that cannot be read."""
    try:
        return tomllib.loads(read(root, name))
    except (tomllib.TOMLDecodeError, RecursionError) as error:
        raise CheckError(f"{name} is not valid TOML") from error


def lock_packages(root, name):
    """Return the packages of a lockfile. Cargo still reads a package from the old table `root`, so any other table than `package` stops the check."""
    lock = toml(root, name)
    if lock.keys() - {"version", "package"}:
        raise CheckError(f"{name} holds more than a version and packages")
    return lock.get("package", [])


def rows(text, heading):
    """Return the cells of each row of the table under a heading, without the two rows at its top; none when there is no such heading."""
    section = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.DOTALL | re.MULTILINE)
    lines = [line for line in section[1].splitlines() if line.startswith("|")] if section else []
    return [[cell.strip().strip("`") for cell in line.strip("|").split("|")] for line in lines[2:]]


def packages(text, heading):
    """Return {(name, version): SHA-256} of one list."""
    found = {}
    for cells in rows(text, heading):
        if len(cells) < 6 or not VERSION.fullmatch(cells[1]) or not SHA256.fullmatch(cells[2]) or tuple(cells[:2]) in found:
            raise CheckError(f"{LISTS}, {heading}: a row that cannot be read or stands there twice: {cells[0]}")
        found[cells[0], cells[1]] = cells[2]
    return found


def own_packages(root, tracked):
    """Return {name: folder} of Kexat's own packages: the members that the root manifest names, and the fuzz package once it exists (ADR 0013, item 5). A member counts only when its folder is crates/ and its own name, which is `kexat`, `kexatd` or starts with "kexat-", so a copied outside package does not pass as Kexat's own. Any other member stops the check."""
    folders = toml(root, "Cargo.toml").get("workspace", {}).get("members", [])
    own = {}
    for folder in [*folders, *(["fuzz"] if "fuzz/Cargo.toml" in tracked else [])]:
        if f"{folder}/Cargo.toml" not in tracked:
            raise CheckError(f"Cargo.toml: {folder} holds no tracked manifest")
        name = toml(root, f"{folder}/Cargo.toml").get("package", {}).get("name")
        if name in own or not isinstance(name, str) or not OWN_NAME.fullmatch(name) or folder not in (f"crates/{name}", "fuzz"):
            raise CheckError(f"{folder}: not a package of Kexat, which has a name of Kexat, is named once and sits in the folder of that name in crates/")
        own[name] = folder
    return own


def check_names(tracked, manifests):
    """Yield a line for each file with a name that is not allowed at its place. Settings files, toolchain files, manifests and lockfiles exist only where they are known. Letter case makes no difference, because macOS makes none."""
    for name in tracked:
        *folders, last = name.lower().split("/")
        if folders and name.split("/")[0] in NOT_CHECKED:
            continue
        settings = folders[-1:] == [".cargo"] and last in ("config", "config.toml") and name != SETTINGS
        toolchain = last in ("rust-toolchain", "rust-toolchain.toml") and name != TOOLCHAIN
        if settings or toolchain or (last == "cargo.toml" and name not in manifests) or (last == "cargo.lock" and name not in ("Cargo.lock", "fuzz/Cargo.lock")):
            yield f"{name}: no such file is allowed here"


def folders_named(manifest):
    """Yield each folder that a manifest takes code from: the members of its workspace and its path dependencies of every kind."""
    workspace = manifest.get("workspace", {})
    yield from workspace.get("members", []) + workspace.get("default-members", [])
    for table in (manifest, workspace, *manifest.get("target", {}).values()):
        for kind, dependencies in table.items():
            if kind.replace("_", "-") in ("dependencies", "dev-dependencies", "build-dependencies"):
                yield from (value["path"] for value in dependencies.values() if isinstance(value, dict) and "path" in value)


def sources_named(manifest):
    """Yield each source file that a manifest names for a build script or a target. Cargo accepts a list for the build script and still reads the old table `project`."""
    build = [manifest.get(table, {}).get("build") for table in ("package", "project")]
    targets = [manifest.get(kind, []) for kind in ("lib", "bin", "test", "bench", "example")]
    named = [*build, *(target.get("path") for value in targets for target in (value if isinstance(value, list) else [value]))]
    yield from (path for value in named for path in (value if isinstance(value, list) else [value]) if isinstance(path, str))


def check_manifest(root, name, own):
    """Yield a line for each thing in a manifest of Kexat that brings in code from elsewhere: a replaced package, a further workspace, a folder that is not one of Kexat's own packages, or a source file outside the folder of the manifest (ADR 0013, item 5). Code that a source file includes is left to review."""
    manifest = toml(root, name)
    if {"patch", "replace"} & manifest.keys():
        yield f"{name}: it replaces a package"
    if "workspace" in manifest and name not in ("Cargo.toml", "fuzz/Cargo.toml"):
        yield f"{name}: it is the manifest of another workspace"
    for folder in folders_named(manifest):
        if os.path.normpath(os.path.join(os.path.dirname(name), folder)) not in own:
            yield f"{name}: it takes code from {folder}, which is no package of Kexat"
    for path in sources_named(manifest):
        if path.startswith("/") or ".." in path.split("/"):
            yield f"{name}: it takes code from {path}, outside its own folder"


def check_licences(root, licences, locked):
    """Yield a line for each package of a lockfile whose copy in vendor/ does not declare the licence that its row records. A row that no lockfile lists yet has no copy."""
    for (name, version), licence in licences.items():
        if (name, version) in locked:
            copies = [toml(root, path)["package"] for path in (f"vendor/{name}/Cargo.toml", f"vendor/{name}-{version}/Cargo.toml") if (root / path).is_file()]
            if [copy.get("license") for copy in copies if copy.get("version") == version] != [licence]:
                yield f"{name} {version}: its copy in vendor/ does not declare the licence of {LISTS}"


def check_build(root, tree):
    """Return one line for each package of the list of packages that are never built in the output of `cargo tree` (ADR 0013, item 6), and for each SQLCipher package of a lockfile that is neither the recorded one nor on that list (item 5). An empty or unknown output decides nothing."""
    never, found = packages(read(root, LISTS), "Never built"), set()
    lines = [line for line in tree.splitlines() if line]
    for line in lines:
        match = TREE_LINE.fullmatch(line)
        if not match:
            raise CheckError(f"a line that is not of cargo tree: {line}")
        if match.groups() in never:
            found.add(f"{match[1]} {match[2]}: it is never to be built, and this build needs it")
    if not lines:
        raise CheckError("cargo tree printed nothing")
    for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
        if lock == "Cargo.lock" or (root / lock).exists():
            for package in lock_packages(root, lock):
                name, version, checksum = (package.get(key) for key in ("name", "version", "checksum"))
                if name in SQLCIPHER and (version, checksum) != SQLCIPHER[name] and (checksum is None or never.get((name, version)) != checksum):
                    found.add(f"{lock}: {name} {version} has another version or checksum than ADR 0013 records")
    return sorted(found)


def check_lockfile(name, listed, own, allowed):
    """Yield a line for each package that is neither Kexat's own nor one of crates.io with the version and checksum of a list."""
    for package in listed:
        key = package.get("name"), package.get("version")
        if "source" not in package:
            fine = key[0] in own
        else:
            fine = package["source"] == CRATES_IO and key in allowed and package.get("checksum") == allowed[key]
        if not fine:
            yield f"{name}: {key[0]} {key[1]} is on no list with this source and checksum"


def check(root, tracked):
    """Return one line for each broken rule."""
    text = read(root, LISTS)
    own = own_packages(root, tracked)
    product, never, test_only = (packages(text, heading) for heading in LISTED)
    twice = [(name, version) for name, version in never if (name, version) in product | test_only]
    manifests = {"Cargo.toml", *(f"{folder}/Cargo.toml" for folder in own.values())}
    found = [*check_names(tracked, manifests), *(f"{name} {version}: it is in the tables Product and Never built, or Test only and Never built" for name, version in twice)]
    for name in sorted(manifests):
        found += check_manifest(root, name, own.values())
    if SETTINGS in tracked and toml(root, SETTINGS) not in (WAITING_TIME, WAITING_TIME | VENDORED):
        found.append(f"{SETTINGS}: it holds more or less than the waiting time and the source replacement of ADR 0013")
    toolchain = toml(root, TOOLCHAIN)
    table = toolchain.get("toolchain", {})
    if toolchain.keys() != {"toolchain"} or table.keys() - {"channel", "profile", "components", "targets"} or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", str(table.get("channel"))):
        found.append(f"{TOOLCHAIN}: it holds more than a version number, a profile, components and targets")
    locks = {"Cargo.lock": product | never}
    if "fuzz/Cargo.toml" in tracked:
        locks["fuzz/Cargo.lock"] = product | never | test_only
    locked, outside = set(), {name for name, _ in product | never | test_only}
    for name, allowed in locks.items():
        listed = lock_packages(root, name)
        locked |= {(package.get("name"), package.get("version")) for package in listed}
        outside |= {package.get("name") for package in listed if "source" in package}
        found += check_lockfile(name, listed, own, allowed)
    found += [f"{name}: a package of Kexat has the name of a package from outside" for name in sorted(outside & own.keys())]
    licences = {(cells[0], cells[1]): cells[5] for heading in LISTED for cells in rows(text, heading)}
    found += check_licences(root, licences, locked)
    return found


def main():
    """Check the tracked files of the current folder, print the result and return the exit code."""
    try:
        if sys.argv[1:] == ["build"]:
            found = check_build(Path.cwd(), sys.stdin.read(CAP_BYTES))
        elif sys.argv[1:]:
            raise CheckError("usage: check_allowlist.py [build]")
        else:
            listing = subprocess.run(["git", "ls-files", "-z"], check=True, capture_output=True, timeout=120).stdout
            found = check(Path.cwd(), [os.fsdecode(name) for name in listing.split(b"\0") if name])
    except (CheckError, OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in found:
        print(f"::error::{quoted(line)}")
    if not found:
        print("Allowlist check passed.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
