#!/usr/bin/env python3
"""Refuse a built program that holds SQLCipher or test code (IMPLEMENTATION_PLAN section 3.4, rule 8; ADR 0013, amendment "a failed first start of SQLCipher is final", point 4).

Usage, in the root folder of the checkout: check_programs.py CARGO [ARGUMENT ...]

The words start Cargo, as for check_deps.py. The script builds each program of the workspace by a command of its own, because Cargo merges the features of all packages that it builds together. Then it reads the names of the symbols and of the libraries that the program loads.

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

from check_allowlist import quoted  # noqa: E402
from check_deps import CheckError, ask  # noqa: E402

SQLCIPHER = re.compile(r"sqlite|sqlcipher", re.IGNORECASE)
# The module `sqlite::seam` of `kexat-sys`, as the compiler writes its path into a symbol. A test sets the result of SQLite's start there.
TEST_CODE = re.compile(r"6sqlite4seam")
# A line for each library that the program loads: `otool -L` on macOS, `readelf -d` elsewhere.
LIBRARIES = (["otool", "-L"], re.compile(r"\t(\S+) \(")) if sys.platform == "darwin" else (["readelf", "-d"], re.compile(r"\(NEEDED\).*\[(.+)\]"))


def names(command, file, pattern):
    """Return what the pattern finds in the lines that a tool prints about a file. A file without any is not one to judge."""
    printed = subprocess.run([*command, file], check=True, stdout=subprocess.PIPE, timeout=60, encoding="utf-8").stdout
    found = {match[1] for line in printed.splitlines() if (match := pattern.search(line))}
    if not found:
        raise CheckError(f"{command[0]} finds nothing in {file}")
    return found


def check_program(program, file):
    """Yield one line for each rule that a built program breaks."""
    symbols = names(["nm"], file, re.compile(r" [A-Za-z] (\S+)"))
    # macOS keeps some names in a program whose symbols were removed. The name of its own `main` is not one of them.
    crate = program.replace("-", "_")
    if not any(f"{len(crate)}{crate}4main" in symbol for symbol in symbols):
        raise CheckError(f"{program} does not hold the symbol of its own main function")
    if any(TEST_CODE.search(symbol) for symbol in symbols):
        yield f"{program}: it holds the code that a test starts SQLite with"
    if program == "kexatd":
        return
    if any(SQLCIPHER.search(symbol) for symbol in symbols):
        yield f"{program}: it holds a symbol of SQLite or SQLCipher"
    for library in names(LIBRARIES[0], file, LIBRARIES[1]):
        if SQLCIPHER.search(library):
            yield f"{program}: it loads {library}"


def check(cargo):
    """Build every program of the workspace of the current folder and return one line for each broken rule."""
    found = set()
    for package in json.loads(ask(cargo, "metadata", "--no-deps", "--locked", "--format-version", "1"))["packages"]:
        for program in (target["name"] for target in package["targets"] if "bin" in target["kind"]):
            built = ask(cargo, "build", "--locked", "--package", package["name"], "--bin", program, "--message-format", "json")
            files = [file for line in built.splitlines() if (file := json.loads(line).get("executable"))]
            if len(files) != 1:
                raise CheckError(f"Cargo names {len(files)} files for {program}")
            found.update(check_program(program, files[0]))
    return sorted(found)


def main():
    """Check the workspace of the current folder, print the result and return the exit code."""
    try:
        if len(sys.argv) < 2:
            raise CheckError("usage: check_programs.py CARGO [ARGUMENT ...]")
        found = check(sys.argv[1:])
    except (CheckError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in found:
        print(f"::error::{quoted(line)}")
    if not found:
        print("No program holds SQLCipher or test code that it may not hold.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
