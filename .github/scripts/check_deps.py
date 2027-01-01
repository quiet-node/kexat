#!/usr/bin/env python3
"""Refuse a program of Kexat that is made of other crates than IMPLEMENTATION_PLAN section 3.6 allows, or whose sources use SQLite at a place that is not recorded (section 3.4, rule 8; ADR 0013).

Usage, in the root folder of the checkout: check_deps.py CARGO [ARGUMENT ...]

The words start Cargo: `cargo` on the machine of a developer, start_cargo.sh in CI. Nothing is compiled. Cargo prints the graph of each program alone, without development dependencies, because it merges the features of all packages that it builds together.

Exit codes: 0 when every rule holds, 1 when one is broken, 2 when the check cannot decide (fail closed).
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import MAY_NAME, quoted  # noqa: E402

CORE = {"kexat-core", "kexat-ipc-server", "kexat-ipc", "kexat-wire", "kexat-types", "kexat-policy", "kexat-crypto", "kexat-egress", "kexat-store", "kexat-log", "kexat-files", "kexat-backup", "kexat-sys"}
# The rows of section 3.6 for the programs that exist: the crates of Kexat in the graph beside the program itself, and the packages from outside that one of them may bring in directly. For `kexatd` those are the packages that the records let its crates name. A test compares the rows with the table there.
ROWS = {
    "kexatd": (CORE, set().union(*(MAY_NAME.get(f"crates/{crate}", {}).get("dependencies", ()) for crate in CORE))),
    "kexat": ({"kexat-mcp", "kexat-import", "kexat-parsers", "kexat-ipc-client", "kexat-ipc", "kexat-wire", "kexat-types", "kexat-sys"}, {"sha2", "zeroize", "libc"}),
}
# ADR 0045, amendment of 2026-12-27, item 7, rule 1: this crate stops a build for Apple silicon without the feature `sha3` of the compiler, so a program without it would go unchecked.
IN_EVERY_PROGRAM = "kexat-types"
# ADR 0013, amendment "a failed first start of SQLCipher is final": point 4 for SQLCipher, which only `kexatd` holds, and points 3 and 5 for the features that no program has.
SQLCIPHER = {"rusqlite", "libsqlite3-sys", "sqlcipher-src"}
NEVER_ON = {("kexat-sys", "sqlite-start-seam"), ("kexat-sys", "sqlite-test-allocator"), ("rusqlite", "session")}
ONLY_KEXATD = ("kexat-sys", "sqlite")

# Each list below says how often its words stand in which file. The search finds neither a name that the code puts together nor every spelling of a call: source that is written to hide one is left to review.
# ADR 0013, amendment "SQLite is never shut down", point 2. The version is a part of the path and the lock file holds its checksum, so a number stands for fixed places: declarations, definitions, comments, documentation, build flags, the text of an error, and the clean-up that SQLCipher runs itself when the process ends.
SHUTDOWN = re.compile(rb"sqlite3_shutdown|sqlcipher_extra_shutdown")
SHUTDOWN_PLACES = {
    "libsqlite3-sys-0.41.0/bindgen-bindings/bindgen_3.45.3.rs": 1,
    "libsqlite3-sys-0.41.0/build.rs": 1,
    "libsqlite3-sys-0.41.0/sqlcipher/bindgen_bundled_version.rs": 1,
    "libsqlite3-sys-0.41.0/sqlite3/bindgen_bundled_version.rs": 1,
    "libsqlite3-sys-0.41.0/sqlite3/sqlite3.c": 28,
    "libsqlite3-sys-0.41.0/sqlite3/sqlite3.h": 24,
    "rusqlite-0.44.0/bindings.md": 1,
    "sqlcipher-src-421.0.0/sqlcipher/sqlcipher.c": 40,
    "sqlcipher-src-421.0.0/sqlcipher/sqlite3.h": 24,
}
# ADR 0013, amendment "conditions and checks for the SQLCipher pin", item 2: the one function of `kexat-store` that opens connections, with the look at the build before the first one, and the call of `kexat-sys` that starts SQLite. The layer on the allocator is for one test, and the two files `tests.rs` hold tests. All three are in no program, and they are counted because only a `cfg` keeps them out.
CALLS = re.compile(rb"Connection\s*::\s*open|Connection\s+as\s|sqlite3_\w+|auto_extension")
CALL_PLACES = {
    "kexat-store/src/database.rs": 2,
    "kexat-store/src/database/tests.rs": 11,
    "kexat-store/src/folder/tests.rs": 1,
    "kexat-sys/src/kexat_sqlite_test_allocator.rs": 8,
    "kexat-sys/src/sqlite.rs": 1,
}
# The attribute `path` and the macro `include!` can put a file into a program that no search reads, such as one of a test.
BY_PATH = re.compile(rb"#\s*!?\s*\[[^]]*\bpath\s*=|\binclude\s*!")
TREE_LINE = re.compile(r"([0-9]+) ([A-Za-z0-9_-]+) v([0-9]\S*)(?: \(.*\))? \[([^]]*)\](?: \(\*\))?")


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def ask(cargo, *arguments):
    """Return what Cargo prints on its standard output. Its errors go to the log of the job."""
    return subprocess.run([*cargo, *arguments], check=True, stdout=subprocess.PIPE, timeout=900, encoding="utf-8").stdout


def programs_of(members):
    """Return (package, program) for each program that the packages of the workspace build."""
    return [(package["name"], target["name"]) for package in members for target in package["targets"] if "bin" in target["kind"]]


def graph_of(cargo, program, *more):
    """Return (depth, name, version, features) for each line of the graph of a program, as its build command makes it."""
    graph = []
    for line in ask(cargo, "tree", "--package", program, "--edges", "no-dev", "--locked", "--prefix", "depth", "--format", " {p} [{f}]", *more).splitlines():
        match = TREE_LINE.fullmatch(line)
        if not match:
            raise CheckError(f"a line that is not of cargo tree: {line}")
        graph.append((int(match[1]), match[2], match[3], set(match[4].split(",")) - {""}))
    return graph


def check_graph(program, graph, own):
    """Yield one line for each crate or feature in the graph of a program that it may not have, and one if the crate that every program needs is missing."""
    crates, outside = ROWS[program]
    if IN_EVERY_PROGRAM not in {name for _, name, _, _ in graph}:
        yield f"{program}: it does not link {IN_EVERY_PROGRAM}, which every program needs"
    above = []
    for depth, name, _, features in graph:
        above[depth:] = [name]
        if name in own and name not in crates | {program}:
            yield f"{program}: it links {name}, which its row does not name"
        if name not in own and above[depth - 1] in own and name not in outside:
            yield f"{program}: {above[depth - 1]} brings in {name}, which its row does not name"
        if name in SQLCIPHER and program != "kexatd":
            yield f"{program}: it links {name}, a part of SQLCipher"
        for feature in sorted(features):
            if (name, feature) in NEVER_ON or ((name, feature) == ONLY_KEXATD and program != "kexatd"):
                yield f"{program}: it turns on the feature {feature} of {name}"


def places(texts, label, pattern):
    """Return {file: number of matches} for the files of a package, given as {path: content}, that hold a word of the pattern."""
    counts = {f"{label}/{path}": len(pattern.findall(text)) for path, text in texts.items()}
    return {file: count for file, count in counts.items() if count}


def unrecorded(found, listed, what):
    """Yield one line for each file with more places than the list records. Fewer are fine, so that a list can change before the code does: CI runs this script as the base commit has it. A search that meets no recorded file at all has looked in the wrong folders."""
    if not found.keys() & listed.keys():
        raise CheckError(f"the search for {what} finds no recorded place")
    for path, count in found.items():
        if count > listed.get(path, 0):
            yield f"{path}: {what} stands there more often than check_deps.py records ({count}, not {listed.get(path, 0)})"


def check_sources(graph, packages, own):
    """Yield one line for each place in the sources of `kexatd` that is not recorded. In a crate of Kexat the search for calls leaves out one folder, `tests` beside `src`, because Cargo builds its files into tests alone. So a file that comes into a program in another way is refused."""
    listed = {(package["name"], package["version"]): package for package in packages}
    shutdown, calls = {}, {}
    for name, version in sorted({(name, version) for _, name, version, _ in graph}):
        package = listed[name, version]
        folder, label = Path(package["manifest_path"]).parent, name if name in own else f"{name}-{version.split('+')[0]}"
        texts = {path.relative_to(folder).as_posix(): path.read_bytes() for path in sorted(folder.rglob("*")) if path.is_file()}
        if not texts:
            raise CheckError(f"{label} holds no file")
        shutdown |= places(texts, label, SHUTDOWN)
        if name in own:
            searched = {path: text for path, text in texts.items() if not path.startswith("tests/")}
            calls |= places(searched, label, CALLS)
            for file in places(searched, label, BY_PATH):
                yield f"{file}: it takes in a file by its path, which the search for calls of SQLite may not have read"
            for source in {os.path.relpath(target["src_path"], folder) for target in package["targets"] if target["kind"] != ["test"]} - searched.keys():
                yield f"{label}: Cargo builds {source} into it, which the search for calls of SQLite does not read"
    yield from unrecorded(shutdown, SHUTDOWN_PLACES, "a function that shuts SQLite down")
    yield from unrecorded(calls, CALL_PLACES, "a call of SQLite")


def check(cargo):
    """Return one line for each broken rule in the workspace of the current folder."""
    metadata = json.loads(ask(cargo, "metadata", "--locked", "--format-version", "1"))
    members = [package for package in metadata["packages"] if package["id"] in metadata["workspace_members"]]
    own, found, graphs = {package["name"] for package in members}, set(), {}
    for package, program in programs_of(members):
        if program not in ROWS or program != package:
            found.add(f"{program}, a program of the package {package}: section 3.6 has no row for it")
            continue
        graphs[program] = graph_of(cargo, program)
        found.update(check_graph(program, graphs[program], own))
    if "kexatd" not in graphs:
        raise CheckError("the workspace has no program kexatd")
    return sorted(found.union(check_sources(graphs["kexatd"], metadata["packages"], own)))


def run(check_of, good):
    """Call the check with the words that start Cargo, print the result and return the exit code."""
    try:
        if len(sys.argv) < 2:
            raise CheckError("usage: SCRIPT CARGO [ARGUMENT ...]")
        found = check_of(sys.argv[1:])
    except (CheckError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in found:
        print(f"::error::{quoted(line)}")
    if not found:
        print(good)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(run(check, "Each program links what its row names, and SQLite is used only at the recorded places."))
