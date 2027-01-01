#!/usr/bin/env python3
"""Compare how the SQLCipher inside `kexatd` was compiled and linked with the recorded lists in third_party/sqlcipher (ADR 0013, amendment of 2026-12-24, item 3, Proof).

Usage, on macOS in the root folder of the checkout: check_sqlcipher_build.py OUTPUT CARGO_HOME TOOLCHAIN

OUTPUT is what Cargo printed when it built the release of `kexatd` alone into a new folder `target`, with `-vv`, CC_ENABLE_DEBUG_OUTPUT=1 and `--print link-args` for rustc. CARGO_HOME is the folder with the fetched packages, and TOOLCHAIN what `rustc --print sysroot` prints.

Folders and parts of names that change from build to build get fixed names before the comparison, and every other word has to equal the recorded one. So a path in another folder is a difference. The symbols come from the object file that the compiler wrote, and their libraries from the finished program.

Exit codes: 0 when everything equals its record, 1 when something differs, 2 when the check cannot decide (fail closed).
"""

import difflib
import hashlib
import os
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_allowlist import CheckError  # noqa: E402
from log_text import quoted  # noqa: E402

RECORDS = Path("third_party/sqlcipher")
SOURCES = "sqlcipher-src-421.0.0.sha256"
# The parts of a name that Cargo, rustc and the crate `cc` choose: the folder of rustc for one run, the number before the test file of `cc`, the hash of an object file of rustc, and the hash of a package or a source.
CHOSEN = re.compile(r"(?<=/rustc)[0-9A-Za-z]{6}(?=/)|(?<=/)[0-9]+(?=detect_compiler_family\.c$)|(?<=\.)[0-9a-z]{25}(?=\.rcgu\.o$)|(?<=[/.-])[0-9a-f]{16}(?=[/.-]|$)")
UNDEFINED = re.compile(r"\(undefined\)(?: [a-z]+)* external (\S+) \(from ([^()\s]+)\)")


def tool_output(*command):
    """Return the lines that a tool of macOS prints, without the spaces around them."""
    result = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    if result.returncode != 0:
        raise CheckError(f"{command} failed: {result.stderr.strip()}")
    return [line.strip() for line in result.stdout.splitlines() if line.strip()]


def nm(flags, file):
    """Return what `nm` prints about a file."""
    return tool_output("/usr/bin/nm", flags, file)


def sdk_version():
    """Return the version of the macOS SDK of this machine, asked in the same way as the crate `cc` does."""
    [version] = tool_output("/usr/bin/xcrun", "--show-sdk-version", "--sdk", "macosx")
    return version


def read_list(text):
    """Return the commands of a recorded list. An empty line ends a command, and a line that starts with # is a comment."""
    parts = ("\n".join(line for line in part.splitlines() if not line.startswith("#")).split() for part in text.split("\n\n"))
    return [part for part in parts if part]


def compare(top, name, actual, order=list):
    """Return the differences between the recorded list `name`, its words put in `order`, and the actual commands. Print the actual ones if there are any."""
    recorded = [order(part) for part in read_list((top / RECORDS / name).read_text(encoding="utf-8"))]
    if actual == recorded:
        return []
    print(f"What this build has for {name}, one word on each line:")
    before, after = ([word for command in commands for word in [*command, ""]] for commands in (recorded, actual))
    for word in after:
        print(quoted(word))
    return [f"{name}: {line}" for line in difflib.unified_diff(before, after, "recorded", "this build", lineterm="", n=0)]


def with_fixed_names(command, folders, sdk):
    """Return the words of a command with the fixed names that the recorded lists use."""
    words = []
    for word in command:
        if "{" in word or len(word.split()) != 1:
            raise CheckError(f"the recorded lists cannot hold the word {word!r}")
        for folder, name in folders.items():
            word = re.sub(re.escape(folder) + "(?=[/:]|$)", lambda _, name=name: name, word)
        # Only this one place may follow the SDK of the machine, and only with the version that the SDK reports.
        words.append("-mmacosx-version-min={sdk-version}" if word == f"-mmacosx-version-min={sdk}" else CHOSEN.sub("{hash}", word))
    return words


def check_symbols(top, built, libraries):
    """Compare the outside symbols of the object file `built`, each with its library, and refuse a library of the build that defines one of them."""
    outside = nm("-ju", built)
    program = str(top / "target/release/kexatd")
    lines = [line for line in nm("-m", program) if "(undefined)" in line]
    found = [UNDEFINED.search(line) for line in lines]
    if not outside or not found or None in found:
        raise CheckError("nm names no outside symbols, or one without its library")
    origin = {match[1]: match[2] for match in found}
    findings = [f"{file} defines {name}, which SQLCipher takes from outside" for file in [program, *libraries] for name in sorted(set(outside) & set(nm("-jU", file)))]
    print("Libraries that SQLCipher uses:", quoted(" ".join(sorted({origin[name] for name in outside if name in origin}))))
    return findings + compare(top, "outside-symbols.txt", [sorted(f"{name}={origin.get(name, '-')}" for name in outside)], sorted)


def check(top, log, home, toolchain):
    """Return every difference between the build that `log` shows, in the checkout `top`, and its record."""
    lines = log.splitlines()
    if sum(line.lstrip().startswith("Compiling libsqlite3-sys v") for line in lines) != 1:
        raise CheckError("the output does not show that libsqlite3-sys was compiled once")
    compiled = [shlex.split(line.partition("running: ")[2]) for line in lines if "running: " in line]
    linked = [shlex.split(line) for line in lines if '"-nodefaultlibs"' in line]
    if len(linked) != 1:
        raise CheckError(f"the output holds {len(linked)} link commands, not one")
    folders, sdk = {str(top / "target"): "{target}", home: "{cargo-home}", toolchain: "{toolchain}"}, sdk_version()
    findings = compare(top, "build-commands.txt", [with_fixed_names(command, folders, sdk) for command in compiled])
    findings += compare(top, "link-command.txt", [with_fixed_names(linked[0], folders, None)])
    compilers = [command for command in compiled if "-c" in command]
    path = [word.removeprefix("PATH=") for word in linked[0] if word.startswith("PATH=")]
    if len(compilers) != 1 or len(path) != 1:
        return [*findings, "the output does not hold one command that compiles and one PATH"]
    for tool in ("cc", "ar"):
        if (found := shutil.which(tool, path=path[0])) != f"/usr/bin/{tool}":
            findings.append(f"PATH gives {found} for {tool}, not the one of macOS")
    source, built = (compilers[0][compilers[0].index(option) + 1] for option in ("-c", "-o"))
    digest = hashlib.sha256(Path(source).read_bytes()).hexdigest()
    print("Source of SQLCipher:", quoted(source), digest)
    print("Command that compiles it:", quoted(shlex.join(compilers[0])))
    if f"{digest}  sqlcipher/sqlcipher.c" not in (top / RECORDS / SOURCES).read_text(encoding="utf-8").splitlines():
        findings.append(f"{source} has not the SHA-256 that {SOURCES} records")
    return findings + check_symbols(top, built, [word for word in linked[0] if word.endswith(".rlib")])


def main():
    """Check the build that the command line names, print the result and return the exit code."""
    try:
        if len(sys.argv) != 4:
            raise CheckError("usage: check_sqlcipher_build.py OUTPUT CARGO_HOME TOOLCHAIN")
        findings = check(Path.cwd(), Path(sys.argv[1]).read_text(encoding="utf-8"), *sys.argv[2:])
    except (CheckError, OSError, ValueError, IndexError) as error:
        print(f"::error::{quoted(str(error))}")
        return 2
    for line in findings:
        print(f"::error::{quoted(line)}")
    if not findings:
        print("The build of SQLCipher equals its record.")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
