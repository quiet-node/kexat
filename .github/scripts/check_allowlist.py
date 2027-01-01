#!/usr/bin/env python3
"""Check which packages and package sources the repository names, and which crate names which package (ADR 0054, amendment of 2026-12-30, the package check, item 9; ADR 0045, amendment of 2026-12-27, item 1; ADR 0013, amendment "conditions and checks for the SQLCipher pin", items 5 and 6).

Usage, in the root folder of the checkout:
  check_allowlist.py            check the tracked files; no Cargo is started
  check_allowlist.py build      read the output of `cargo tree --locked --prefix none --format "{p} [{f}]"` for the workspace or one package, and refuse a package that is never built, an outside package without a row under "Product", one with other features than its row, and a SQLCipher package that ADR 0013 does not record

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
# Letters, digits and marks that hide nothing on the page: no HTML, no link, a plain web address included, and no backslash. An underscore stands only between letters or digits, where it cannot turn text into italics. The first letter or digit makes sure that a reader sees something.
TEXT = r"(?!.*(?:://|[Ww]{3}\.))[(`]?[A-Za-z0-9](?:[A-Za-z0-9 .,:;()/\"'`+-]|(?<=[A-Za-z0-9])_(?=[A-Za-z0-9]))*"
NAME = r"`[A-Za-z][A-Za-z0-9_-]*`"
NUMBER = r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.+-]+)?"
FEATURE = r"[A-Za-z0-9_.+-]+"
# The columns of every list, each with the pattern of its cells.
COLUMNS = {"Package": NAME, "Version": NUMBER, "SHA-256": "`[0-9a-f]{64}`", "Key or secret": "yes|no", "Reason": TEXT, "Declared licence": TEXT}
# The lists, in the order of the file. CI judges a pull request with this script as main has it, so a new form of a list, or of the output of `cargo tree`, takes two pull requests: the first lets the script accept both forms, and the second changes the form and takes the old one out.
LISTED = {
    "Product": COLUMNS | {"Features": f"{FEATURE}(?:, {FEATURE})*"},
    "Never built": COLUMNS | {"Other licences in its files": TEXT, "Brought in by": TEXT},
    "Test only (fuzz)": COLUMNS,
}
SETTINGS = ".cargo/config.toml"
TOOLCHAIN = "rust-toolchain.toml"
CAP_BYTES = 8 << 20
# What a manifest of Kexat may hold. A replaced package, another workspace and every key that Cargo may add later are not here.
MANIFEST_KEYS = {"package", "workspace", "features", "lints", "profile", "dependencies", "dev-dependencies", "build-dependencies", "target", "lib", "bin", "test", "bench", "example"}
# The root manifest is only the workspace. A package there could build code from any folder of the repository (ADR 0013, item 5).
ROOT_KEYS = {"workspace", "profile"}
# What the table `workspace` of the two workspaces may hold. Cargo only warns about a key that it does not know.
WORKSPACE_KEYS = {"members", "default-members", "exclude", "resolver", "package", "dependencies", "lints"}
PACKAGE_KEYS = {"name", "version", "edition", "rust-version", "publish", "license", "description", "repository", "build", "default-run", "autolib", "autobins", "autotests", "autobenches", "autoexamples", "metadata"}
WAITING_TIME = {"registry": {"global-min-publish-age": "21 days"}}
PROFILES = ("minimal", "default", "complete")
PLAIN_NAME = re.compile(r"[a-z0-9_-]+")
# The versions and checksums that ADR 0013 records in item 1 of its amendment on the SQLCipher pin, and the full version of `sqlcipher-src` as the record of its files has it, because a lock file holds that one.
SQLCIPHER = {
    "rusqlite": ("0.44.0", "18c59678a9392184cbb205d0b162dd5a96950101ed44679c7afbe676dd6e2cb9"),
    "libsqlite3-sys": ("0.41.0", "7afda52a0fe64b054cb7027592478e1121f85e3a81cb767e9920eeb4578572aa"),
    "sqlcipher-src": ("421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2", "dbcf02307df45f68565e0dcba007c21db0973d911f1fd5956b24a2cea3f3f899"),
}
# The packages from outside that a manifest may name, by the folder of the manifest and the table of dependencies. The rows of the crates are the rows of ADR 0045 that are accepted (amendment of 2026-12-27, item 1; amendment of 2026-12-30 on admission in groups, items 5 and 8; for `libc` also the amendment of 2026-12-30 on the calls of the secret buffer; for `argon2` and `blake2` the amendment "Argon2id for the master password", item 3). `kexat-store` has the one package that its row in IMPLEMENTATION_PLAN section 3.2 names, admitted by ADR 0044, and `kexat-sys` names it too, for the one checked call that starts SQLite (ADR 0013, amendment "a failed first start of SQLCipher is final", point 4). The row of the fuzz package has the one crate that its targets call (ADR 0054, "4. Fuzzing"). A folder that is not here names no package from outside.
MAY_NAME = {
    "crates/kexat-crypto": {"dependencies": {"argon2", "blake2", "chacha20poly1305", "cipher", "getrandom", "hkdf", "hmac", "poly1305", "sha2", "subtle", "zeroize"}},
    "crates/kexat-store": {"dependencies": {"rusqlite"}},
    "crates/kexat-sys": {"dependencies": {"libc", "rusqlite", "zeroize"}},
    "fuzz": {"dependencies": {"libfuzzer-sys"}},
}
# The features of `kexat-sys` that a manifest may turn on, by its folder and the table of dependencies; None stands for every one. What is not here turns on none (ADR 0013, amendment "a failed first start of SQLCipher is final", points 4 and 5).
SYS_FEATURES = {
    ("crates/kexat-store", "dependencies"): {"sqlite"},
    ("crates/kexat-store", "build-dependencies"): {"sqlite"},
    ("crates/kexat-store", "dev-dependencies"): None,
    ("crates/kexat-core", "dev-dependencies"): {"sqlite-start-seam"},
}
# The one thing that each feature of `kexat-sys` turns on, so that `sqlite` brings no test code and neither test feature brings the other (the same amendment, point 5).
SYS_ITEMS = {"sqlite": "dep:rusqlite", "sqlite-start-seam": "sqlite", "sqlite-test-allocator": "sqlite"}
OWN_NAME = re.compile(r"kexatd?|kexat-[a-z0-9-]+")
TREE_LINE = re.compile(r"([A-Za-z0-9_-]+) v([0-9][0-9A-Za-z.+-]*)(?: \(.*\))* \[([A-Za-z0-9_.+,-]*)\](?: \(\*\))?")


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def text_of(file, name):
    """Return the text of an open file. A file over the size cap, or one that is not UTF-8, stops the check."""
    data = file.read(CAP_BYTES + 1)
    if len(data) > CAP_BYTES:
        raise CheckError(f"{name} is larger than {CAP_BYTES} bytes")
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError as error:
        raise CheckError(f"{name} cannot be read") from error


def read(root, name):
    """Return the text of a file of the checkout."""
    try:
        with open(root / name, "rb") as file:
            return text_of(file, name)
    except OSError as error:
        raise CheckError(f"{name} cannot be read") from error


def toml(root, name):
    """Return the table of a TOML file. Nesting that is too deep for the parser counts as a file that cannot be read."""
    try:
        return tomllib.loads(read(root, name))
    except (tomllib.TOMLDecodeError, RecursionError) as error:
        raise CheckError(f"{name} is not valid TOML") from error


def part(table, key, kind, name, items=object):
    """Return the value of a key in a table of the file `name`, or an empty one when the key is not there. A value of another kind, or a list with an item of another kind, stops the check."""
    value = table.get(key, kind())
    if not isinstance(value, kind) or (kind is list and not all(isinstance(item, items) for item in value)):
        raise CheckError(f"{name}: {key} holds a value of the wrong kind")
    return value


def lock_packages(root, name):
    """Return the packages of a lockfile. Cargo still reads a package from the old table `root`, so any other table than `package` stops the check."""
    lock = toml(root, name)
    if lock.keys() - {"version", "package"}:
        raise CheckError(f"{name} holds more than a version and packages")
    listed = part(lock, "package", list, name, dict)
    for package in listed:
        for key in ("name", "version", "source", "checksum"):
            part(package, key, str, name)
    return listed


def read_lists(root):
    """Return {heading: {(name, version): the other cells of the row, by column}} and a line for the first fault. A reader sees the page and not the file, so the file has one exact form, in which the rows that a reader sees are the rows that count: the title, one paragraph and the lists, each a heading and its table. A version of a package stands in it once; names that differ only in letter case, `-` and `_` count as one."""
    text, at, lists, seen = read(root, LISTS), 0, {heading: {} for heading in LISTED}, set()
    steps = [(None, "# Packages from outside\n\n"), (None, f"{TEXT}\n")]
    for heading, columns in LISTED.items():
        head = f"\n## {heading}\n\n| {' | '.join(columns)} |\n|{'---|' * len(columns)}\n"
        row = r" \| ".join(f"(?:{cell})" for cell in columns.values())
        steps += [(None, re.escape(head)), (heading, rf"(?:\| {row} \|\n)*")]
    for heading, pattern in [*steps, (None, r"\Z")]:
        match = re.compile(pattern).match(text, at)
        line = text.count("\n", 0, at) + 1
        if not match:
            return {}, [f"{LISTS}: from line {line} on it does not have the form that check_allowlist.py sets"]
        at = match.end()
        for line, row in enumerate(match[0].splitlines() if heading else (), line):
            name, version, *cells = (cell.strip(" `") for cell in row.strip("|").split("|"))
            key = name.replace("_", "-").lower(), version
            if key in seen:
                return {}, [f"{LISTS}, line {line}: {name} {version} stands there twice"]
            seen.add(key)
            lists[heading][name, version] = dict(zip([*LISTED[heading]][2:], cells))
    return lists, []


def own_packages(root, tracked):
    """Return {name: folder} of Kexat's own packages: the members that the root manifest names, and the fuzz package once it exists (ADR 0013, item 5). A member counts only when its folder is crates/ and its own name, which is `kexat`, `kexatd` or starts with "kexat-", so a copied outside package does not pass as Kexat's own. Any other member stops the check."""
    folders = part(part(toml(root, "Cargo.toml"), "workspace", dict, "Cargo.toml"), "members", list, "Cargo.toml", str)
    own = {}
    for folder in [*folders, *(["fuzz"] if "fuzz/Cargo.toml" in tracked else [])]:
        manifest = f"{folder}/Cargo.toml"
        if manifest not in tracked:
            raise CheckError(f"Cargo.toml: {folder} holds no tracked manifest")
        name = part(part(toml(root, manifest), "package", dict, manifest), "name", str, manifest)
        if name in own or not OWN_NAME.fullmatch(name) or folder not in (f"crates/{name}", "fuzz"):
            raise CheckError(f"{folder}: not a package of Kexat, which has a name of Kexat, is named once and sits in the folder of that name in crates/")
        own[name] = folder
    return own


def check_names(root, tracked, manifests):
    """Yield a line for each file with a name that is not allowed at its place, and for each link, because the folder behind a link has other names here than for Cargo. Settings files, toolchain files, manifests and lockfiles exist only where they are known, and nothing is in the output folder of Cargo or in `vendor/`, the folder for copies of outside packages, which the repository does not hold (ADR 0044, amendment on fetched packages). Letter case makes no difference, because macOS makes none."""
    for name in tracked:
        *folders, last = name.lower().split("/")
        if name.startswith("experiments/"):
            continue
        if (root / name).is_symlink() or not (root / name).is_file():
            yield f"{name}: it is no regular file"
        settings = folders[-1:] == [".cargo"] and last in ("config", "config.toml") and name != SETTINGS
        toolchain = last in ("rust-toolchain", "rust-toolchain.toml") and name != TOOLCHAIN
        # Cargo takes what it finds in its output folder for its own finished work and does not compare it again.
        built = re.match(r"(fuzz/)?target(/|$)", name.lower())
        copied = re.match(r"vendor(/|$)", name.lower())
        if settings or toolchain or built or copied or (last == "cargo.toml" and name not in manifests) or (last == "cargo.lock" and name not in ("Cargo.lock", "fuzz/Cargo.lock")):
            yield f"{name}: no such file is allowed here"


def dependencies(manifest, name):
    """Yield (kind, key, value) for each dependency in a manifest or in its table `workspace`, those for one target included. Cargo also reads the older spelling with an underscore."""
    targets = part(manifest, "target", dict, name)
    for table in (manifest, *(part(targets, key, dict, name) for key in targets)):
        for key in table:
            kind = key.replace("_", "-")
            if kind in ("dependencies", "dev-dependencies", "build-dependencies"):
                yield from ((kind, *entry) for entry in part(table, key, dict, name).items())


def folders_named(manifest, name):
    """Yield each folder that a manifest takes code from: the members of its workspace and its path dependencies of every kind."""
    workspace = part(manifest, "workspace", dict, name)
    yield from part(workspace, "members", list, name, str) + part(workspace, "default-members", list, name, str)
    for _, _, value in (*dependencies(manifest, name), *dependencies(workspace, name)):
        if isinstance(value, dict) and "path" in value:
            yield part(value, "path", str, name)


def package_named(key, value, shared, name):
    """Return the name of the package that a dependency takes: its key, or the key `package` beside it or, for a dependency that the workspace describes, there."""
    if isinstance(value, dict) and value.get("workspace") is True:
        value = shared.get(key)
    return part(value, "package", str, name) or key if isinstance(value, dict) else key


def check_sqlcipher(root, name):
    """Yield a line for each way in which a manifest brings in the SQLCipher of `kexat-sys` outside `kexat-store`, or a test feature of `kexat-sys` into a release (ADR 0013, amendment "a failed first start of SQLCipher is final", points 4 and 5). `kexat-sys` holds `rusqlite` as an optional dependency, has no default feature, and each feature that SYS_ITEMS names turns on exactly what stands there. Only `kexat-store` and the tests of `kexat-core` turn on a feature of `kexat-sys`, as SYS_FEATURES says, and no feature of a package passes one on. The resolver of the workspace has to keep the features of tests out of a normal build. This check does not see one thing: a package that depends on `kexat-store` holds SQLCipher too, and is not refused. That needs the dependency graph of each program and comes with the programs."""
    manifest, folder = toml(root, name), os.path.dirname(name)
    top = "fuzz/Cargo.toml" if folder == "fuzz" else "Cargo.toml"
    shared = part(part(toml(root, top), "workspace", dict, top), "dependencies", dict, top)
    features, keys = part(manifest, "features", dict, name), set()
    if folder == "crates/kexat-sys" and part(features, "default", list, name):
        yield f"{name}: it may have no default feature"
    for feature, item in SYS_ITEMS.items():
        if folder == "crates/kexat-sys" and feature in features and part(features, feature, list, name) != [item]:
            yield f"{name}: its feature {feature} must turn on {item} and nothing else"
    for kind, key, value in (*dependencies(manifest, name), *(("workspace.dependencies", *entry) for entry in shared.items() if name == top)):
        package, entry = package_named(key, value, shared, name), value if isinstance(value, dict) else {}
        if folder == "crates/kexat-sys" and package == "rusqlite" and entry.get("optional") is not True:
            yield f"{name}: rusqlite under {kind} must be optional"
        if package == "kexat-sys":
            keys.add(key)
            turned_on = part(entry, "features", list, name, str)
            allowed = SYS_FEATURES.get((folder, kind), set())
            if allowed is not None and set(turned_on) - allowed:
                yield f"{name}: it may turn on {' '.join(('only the feature', *allowed)) if allowed else 'no feature'} of kexat-sys under {kind}"
    # Resolver 1, the default of a workspace without a package, gives a normal build the features that only dev-dependencies turn on. Resolver 3, the one of this repository, keeps them apart (Cargo book, "Dependency resolution").
    if (name == "Cargo.toml" or name == top and keys) and part(manifest, "workspace", dict, name).get("resolver") != "3":
        yield f'{name}: its workspace must state the resolver "3"'
    for feature in features:
        for item in part(features, feature, list, name, str):
            if "/" in item and item.split("/")[0].removesuffix("?") in keys:
                yield f"{name}: its feature {feature} may turn on no feature of kexat-sys"


def check_package_names(root, name, own):
    """Yield a line for each dependency that a manifest may not name in that table. The folder of the manifest decides, so no package gets the row of another one by taking its name. The name of a package is its key, or the key `package` beside it or, for a dependency that the workspace describes, there. What the workspace describes is for its members, so there each package may stand that one of them may name."""
    manifest, folder = toml(root, name), os.path.dirname(name)
    top = "fuzz/Cargo.toml" if folder == "fuzz" else "Cargo.toml"
    shared = part(part(toml(root, top), "workspace", dict, top), "dependencies", dict, top)
    named, allowed = [*dependencies(manifest, name)], MAY_NAME.get(folder, {})
    if name == top:
        named += [("workspace.dependencies", *entry) for entry in shared.items()]
        rows = [row for place, row in MAY_NAME.items() if (place == "fuzz") == (folder == "fuzz")]
        allowed = allowed | {"workspace.dependencies": set().union(*(packages for row in rows for packages in row.values()))}
    for kind, key, value in named:
        if isinstance(value, dict) and "workspace" in value:
            # Cargo refuses `false`. For a value that is no boolean, it builds the package that this entry names.
            if value["workspace"] is not True:
                yield f"{name}: the key workspace of {key} under {kind} may only be true"
                continue
        package = package_named(key, value, shared, name)
        if package not in own.keys() | allowed.get(kind, set()):
            yield f"{name}: it may not name {package} under {kind}"


def sources_named(manifest, name):
    """Yield each source file that a manifest names for a build script or a target. Cargo accepts a list for the build script, and `true` or `false`."""
    build = part(manifest, "package", dict, name).get("build")
    yield from (path for path in (build if isinstance(build, list) else [build]) if isinstance(path, str))
    targets = [target for kind in ("bin", "test", "bench", "example") for target in part(manifest, kind, list, name, dict)]
    yield from (part(target, "path", str, name) for target in (part(manifest, "lib", dict, name), *targets))


def check_manifest(root, name, own):
    """Yield a line for each thing in a manifest of Kexat that brings in code from elsewhere: a key that is not on the lists above, which name no replaced package and no other workspace, a further workspace, a folder that is not one of Kexat's own packages, or a source file outside the folder of the manifest (ADR 0013, item 5). Code that a source file includes is left to review."""
    manifest = toml(root, name)
    for key in sorted((manifest.keys() - (ROOT_KEYS if name == "Cargo.toml" else MANIFEST_KEYS)) | (part(manifest, "package", dict, name).keys() - PACKAGE_KEYS)):
        yield f"{name}: the key {key} is not one that a manifest of Kexat may hold"
    for key in sorted(part(manifest, "workspace", dict, name).keys() - WORKSPACE_KEYS):
        yield f"{name}: the key workspace.{key} is not one that a manifest of Kexat may hold"
    if "workspace" in manifest and name not in ("Cargo.toml", "fuzz/Cargo.toml"):
        yield f"{name}: it is the manifest of another workspace"
    for folder in folders_named(manifest, name):
        if os.path.normpath(os.path.join(os.path.dirname(name), folder)) not in own:
            yield f"{name}: it takes code from {folder}, which is no package of Kexat"
    for path in sources_named(manifest, name):
        if path.startswith("/") or ".." in path.split("/"):
            yield f"{name}: it takes code from {path}, outside its own folder"


def check_build(root, tree):
    """Return one line for each package in the output of `cargo tree` that is on the list of packages that are never built (ADR 0013, item 6), that has no row under "Product", or whose features are not exactly those of its row (ADR 0045, amendment of 2026-12-30 on admission in groups, item 1), and for each SQLCipher package of a lockfile that is neither the recorded one nor on the first list (item 5). An empty or unknown output decides nothing. A fault in the lists is returned alone, before the output is read."""
    lists, bad = read_lists(root)
    if bad:
        return bad
    product, never, found = lists["Product"], lists["Never built"], set()
    own = {(package.get("name"), package.get("version")) for package in lock_packages(root, "Cargo.lock") if "source" not in package}
    lines = [line for line in tree.splitlines() if line]
    for line in lines:
        match = TREE_LINE.fullmatch(line)
        if not match:
            raise CheckError(f"a line that is not of cargo tree: {line}")
        name, version, built = match.groups()
        if (name, version) in never:
            found.add(f"{name} {version}: it is never to be built, and this build needs it")
        elif (name, version) not in own | product.keys():
            found.add(f"{name} {version}: this build needs it, and it has no row under Product")
        elif (name, version) not in own and set(filter(None, built.split(","))) != set(product[name, version]["Features"].split(", ")) - {"none"}:
            found.add(f"{name} {version}: this build gives it the features {built or 'none'}, and its row under Product names others")
    if not lines:
        raise CheckError("cargo tree printed nothing")
    for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
        if lock == "Cargo.lock" or (root / lock).exists():
            for package in lock_packages(root, lock):
                name, version, checksum = (package.get(key) for key in ("name", "version", "checksum"))
                if name in SQLCIPHER and (version, checksum) != SQLCIPHER[name] and (checksum is None or never.get((name, version), {}).get("SHA-256") != checksum):
                    found.add(f"{lock}: {name} {version} has another version or checksum than ADR 0013 records")
    return sorted(found)


def check_lockfile(name, listed, own, allowed):
    """Yield a line for each package that is neither Kexat's own nor one of crates.io with the version and checksum of a list."""
    for package in listed:
        key = package.get("name"), package.get("version")
        if "source" not in package:
            fine = key[0] in own
        else:
            fine = package["source"] == CRATES_IO and key in allowed and package.get("checksum") == allowed[key]["SHA-256"]
        if not fine:
            yield f"{name}: {key[0]} {key[1]} is on no list with this source and checksum"


def check(root, tracked):
    """Return one line for each broken rule. A fault in the lists is returned alone, since no other rule can be judged without them."""
    lists, bad = read_lists(root)
    if bad:
        return bad
    own = own_packages(root, tracked)
    product, never, test_only = lists.values()
    manifests = {"Cargo.toml", *(f"{folder}/Cargo.toml" for folder in own.values())}
    found = [*check_names(root, tracked, manifests)]
    for name in sorted(manifests):
        found += [*check_manifest(root, name, own.values()), *check_package_names(root, name, own), *check_sqlcipher(root, name)]
    if toml(root, SETTINGS) != WAITING_TIME:
        found.append(f"{SETTINGS}: it holds more or less than the waiting time")
    toolchain = toml(root, TOOLCHAIN)
    table = part(toolchain, "toolchain", dict, TOOLCHAIN)
    names = [table.get(key, []) for key in ("components", "targets")]
    plain = table.get("profile", "minimal") in PROFILES and all(isinstance(value, list) and all(isinstance(item, str) and PLAIN_NAME.fullmatch(item) for item in value) for value in names)
    if toolchain.keys() != {"toolchain"} or table.keys() - {"channel", "profile", "components", "targets"} or not plain or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", str(table.get("channel"))):
        found.append(f"{TOOLCHAIN}: it holds something besides a version number, a known profile and the names of components and targets")
    locks = {"Cargo.lock": product | never}
    if {"fuzz/Cargo.toml", "fuzz/Cargo.lock"} & set(tracked):
        locks["fuzz/Cargo.lock"] = product | never | test_only
    outside = {name for name, _ in product | never | test_only}
    for name, allowed in locks.items():
        listed = lock_packages(root, name)
        outside |= {package.get("name") for package in listed if "source" in package}
        # Without a source, Cargo.lock names only members of the root workspace, and the fuzz package is none.
        found += check_lockfile(name, listed, {package for package, folder in own.items() if folder != "fuzz" or name != "Cargo.lock"}, allowed)
    return found + [f"{name}: a package of Kexat has the name of a package from outside" for name in sorted(outside & own.keys())]


def main():
    """Check the tracked files of the current folder, print the result and return the exit code."""
    try:
        if sys.argv[1:] == ["build"]:
            found = check_build(Path.cwd(), text_of(sys.stdin.buffer, "the output of cargo tree"))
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
