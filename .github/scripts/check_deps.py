#!/usr/bin/env python3
"""Refuse a program whose crates break its row in IMPLEMENTATION_PLAN section 3.6 (section 3.4, rule 8).

Usage, in the root folder of the checkout: check_deps.py CARGO [ARGUMENT ...]

The words start Cargo: `cargo` on a machine of a developer, start_cargo.sh in CI. The script asks Cargo for the programs of the workspace, and for each program for its own graph, without development dependencies and for every platform. The graph of the whole workspace would show more than a program links.

Exit codes: 0 when every rule holds, 1 when one is broken, 2 when the check cannot decide (fail closed).
"""

import json
import os
import re
import subprocess
import sys

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import MAY_NAME, quoted  # noqa: E402

KEXATD = {"kexat-core", "kexat-ipc-server", "kexat-ipc", "kexat-wire", "kexat-types", "kexat-policy", "kexat-crypto", "kexat-egress", "kexat-store", "kexat-log", "kexat-files", "kexat-backup", "kexat-sys"}
# The rows of section 3.6: for each program, the crates of Kexat in its graph beside its own package, and the packages from outside that one of them names. A test compares them with the table there. A TLS package of the courier waits for ADR 0057.
ROWS = {
    # Its packages from outside are those that an accepted record lets one of its crates name.
    "kexatd": (KEXATD, set().union(*(MAY_NAME.get(f"crates/{crate}", {}).get("dependencies", ()) for crate in KEXATD))),
    "kexat-courier": ({"kexat-egress", "kexat-ipc", "kexat-wire", "kexat-types", "kexat-sys"}, {"zeroize", "libc"}),
    "kexat": ({"kexat-mcp", "kexat-import", "kexat-parsers", "kexat-ipc-client", "kexat-ipc", "kexat-wire", "kexat-types", "kexat-sys"}, {"sha2", "zeroize", "libc"}),
    "kexat-uninstall": ({"kexat-types"}, set()),
}
# It stops a build for Apple silicon without `sha3` (ADR 0045, amendment of 2026-12-27, rule 1), so every program links it.
REQUIRED = "kexat-types"
TREE_LINE = re.compile(r"([0-9]+) ([A-Za-z0-9_-]+) v[0-9]\S*(?: \(.*\))?")


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def ask(cargo, *arguments):
    """Return what Cargo prints. Its errors go to the log of the job."""
    return subprocess.run([*cargo, *arguments], check=True, stdout=subprocess.PIPE, timeout=300, encoding="utf-8").stdout


def check_program(program, tree, own):
    """Yield one line for each crate in the graph of a program that its row does not name, and one when the required crate is missing."""
    crates, outside = ROWS[program]
    above, found = [], set()
    for line in tree.splitlines():
        match = TREE_LINE.fullmatch(line)
        if not match or int(match[1]) > len(above):
            raise CheckError(f"a line that is not of cargo tree: {line}")
        depth, name = int(match[1]), match[2]
        above[depth:] = [name]
        if name in own:
            found.add(name)
            if name not in crates | {program}:
                yield f"{program}: it links {name}, which its row does not name"
        elif above[depth - 1] in own and name not in outside:
            yield f"{program}: {above[depth - 1]} brings in {name}, which its row does not name"
    if REQUIRED not in found:
        yield f"{program}: it does not link {REQUIRED}"


def check(cargo):
    """Return one line for each broken rule in the workspace of the current folder."""
    packages = json.loads(ask(cargo, "metadata", "--no-deps", "--locked", "--format-version", "1"))["packages"]
    own = {package["name"] for package in packages}
    found = set()
    for package in packages:
        for program in (target["name"] for target in package["targets"] if "bin" in target["kind"]):
            if program not in ROWS or program != package["name"]:
                found.add(f"{program}, a program of the package {package['name']}: section 3.6 has no row for it")
                continue
            tree = ask(cargo, "tree", "--package", program, "--edges", "no-dev", "--target", "all", "--locked", "--prefix", "depth", "--format", " {p}")
            found.update(check_program(program, tree, own))
    return sorted(found)


def main():
    """Check the workspace of the current folder, print the result and return the exit code."""
    try:
        if len(sys.argv) < 2:
            raise CheckError("usage: check_deps.py CARGO [ARGUMENT ...]")
        found = check(sys.argv[1:])
    except (CheckError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in found:
        print(f"::error::{quoted(line)}")
    if not found:
        print("Every program links what its row names.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
