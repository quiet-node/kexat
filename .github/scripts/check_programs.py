#!/usr/bin/env python3
"""Refuse a release build of a program of Kexat that holds code which it may not hold: SQLCipher in any program but `kexatd`, and the code of SQLite's start and allocator that is for tests in every one (IMPLEMENTATION_PLAN section 3.4, rule 8; ADR 0013, amendment "a failed first start of SQLCipher is final", points 4 and 5).

Usage, in the root folder of the checkout: check_programs.py CARGO [ARGUMENT ...]

The words start Cargo, as for check_deps.py. Each program is built by a command of its own, because Cargo merges the features of all packages that it builds together. The symbols are those that the release profile leaves in the file; a file without the symbols that it must have is not judged.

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

from check_deps import CheckError, ask, programs_of, run  # noqa: E402

SQLCIPHER = re.compile(r"sqlite|sqlcipher", re.IGNORECASE)
# The texts that ADR 0013 sets. They are the names of two modules of `kexat-sys`, so they stand in the symbol of each function there.
TEST_CODE = ("kexat_sqlite_test_start", "kexat_sqlite_test_allocator")
SYMBOL = re.compile(r" [A-Za-z] (\S+)")
# The line of a library that the program loads: `otool -L` on macOS, `readelf -d` elsewhere.
LIBRARIES = (["otool", "-L"], re.compile(r"\t(\S+) \(")) if sys.platform == "darwin" else (["readelf", "-d"], re.compile(r"\(NEEDED\).*\[(.+)\]"))


def build(cargo, program, *more):
    """Build the release of one program and return its file."""
    printed = ask(cargo, "build", "--release", "--locked", "--package", program, "--bin", program, "--message-format", "json", *more)
    files = [file for line in printed.splitlines() if (file := json.loads(line).get("executable"))]
    if len(files) != 1:
        raise CheckError(f"Cargo names {len(files)} files for {program}")
    return files[0]


def names(command, pattern, file):
    """Return what the pattern finds in the lines that a tool prints about a file. Every program has symbols and loads a library, so a file without any is not one to judge."""
    printed = subprocess.run([*command, file], check=True, stdout=subprocess.PIPE, timeout=60, encoding="utf-8").stdout
    found = {match[1] for line in printed.splitlines() if (match := pattern.search(line))}
    if not found:
        raise CheckError(f"{command[0]} finds nothing in {file}")
    return found


def check_program(program, file):
    """Yield one line for each rule that a built program breaks."""
    symbols, libraries = names(["nm"], SYMBOL, file), names(*LIBRARIES, file)
    # A program whose symbols were removed can still show a few. Its own `main` is not one of them, and neither is the start of SQLite, which `kexatd` always holds.
    if not any(f"{len(program)}{program}4main" in symbol for symbol in symbols):
        raise CheckError(f"{program} does not show the symbol of its own main function")
    if program == "kexatd" and not any(symbol.lstrip("_") == "sqlite3_initialize" for symbol in symbols):
        raise CheckError("kexatd does not show the symbol sqlite3_initialize")
    for text in TEST_CODE:
        if any(text in symbol for symbol in symbols):
            yield f"{program}: it holds test code, {text}"
    if program != "kexatd" and any(SQLCIPHER.search(symbol) for symbol in symbols):
        yield f"{program}: it holds a symbol of SQLite or SQLCipher"
    for library in sorted(libraries):
        if program != "kexatd" and SQLCIPHER.search(library):
            yield f"{program}: it loads {library}"


def check(cargo):
    """Build every program of the workspace of the current folder and return one line for each broken rule."""
    members = json.loads(ask(cargo, "metadata", "--no-deps", "--locked", "--format-version", "1"))["packages"]
    programs = [program for _, program in programs_of(members)]
    if "kexatd" not in programs:
        raise CheckError("the workspace has no program kexatd")
    return [line for program in programs for line in check_program(program, build(cargo, program))]


if __name__ == "__main__":
    sys.exit(run(check, "No program holds SQLCipher or test code that it may not hold."))
