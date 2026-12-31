#!/usr/bin/env python3
"""Compare the compiler commands of a release build with the record of them (ADR 0045, amendment of 2026-12-26, item 5; ADR 0013, "Compiler command").

Usage, in the root folder of the checkout:
  check_compiler_commands.py RECORD < OUTPUT      refuse a command that item 5 does not allow, and any difference from RECORD
  check_compiler_commands.py features < OUTPUT    print the outside packages with their features, in the form that `check_allowlist.py build` reads;
                                                   here OUTPUT may also hold a run of the tests that builds on the first build

OUTPUT holds what `rustc -vV` and `cargo -vV` print, and then what Cargo prints with `-v` for a build into a new target folder in the checkout.
The lines `running: ...` that the build scripts leave in that folder come after it: one of them has to be the command that compiles SQLCipher, and no other C file may be compiled.
A difference is named on standard output, and the record that fits this build follows it, so that a wanted change can be recorded after its review.

Exit codes: 0 when all is as recorded, 1 when it is not, 2 when the check cannot decide (fail closed).
"""

import os
import re
import shlex
import sys
import tomllib
from collections import Counter
from pathlib import Path

RUNNING = re.compile(r"\s*Running `(.*)`")
OUTSIDE = re.compile(r"<packages>/([A-Za-z0-9_-]+?)-([0-9]+\.[0-9]+\.[0-9]+[0-9A-Za-z.+-]*)/")
BUILD_SCRIPT = re.compile(r"<checkout>/target/release/build/[^\s]+/build[-_]script[-_][A-Za-z0-9_-]+")
SQLCIPHER = re.compile(r"<packages>/sqlcipher-src-[^/\s]+/sqlcipher/sqlcipher\.c")
# The two lines of the record that are no commands begin with VERSION, and the one for SQLCipher with C_COMMAND. In that one the order counts: a later option undoes an earlier one.
VERSION = "version: "
C_COMMAND = "C: "
HASH = re.compile(r"-?[0-9a-f]{16}")
# Options whose value is the next word.
WITH_VALUE = {"--crate-name", "--crate-type", "--out-dir", "--extern", "--cap-lints", "--cfg", "--check-cfg", "-C", "-L", "-l"}
# What Cargo adds on its own, and what it takes from the manifests, the release profile and the build scripts. A --cfg is checked apart from these.
ALLOWED = re.compile(
    r"--(crate-name|crate-type|out-dir|extern|cap-lints|check-cfg) .+|--(edition|error-format|json|emit|allow|warn|force-warn|deny|forbid)=.+|--test|-[Ll] .+"
    r"|-C (opt-level=3|panic=abort|codegen-units=1|debug-assertions=off|overflow-checks=off|embed-bitcode=no|strip=debuginfo|prefer-dynamic|(metadata|extra-filename)=-?[0-9a-f]{16})"
)
# The settings of `[profile.release]` that a command shows. The two others, debug assertions and overflow checks, show only when they are on, which ALLOWED refuses.
SETTINGS = ("opt-level=3", "panic=abort", "codegen-units=1")
FEATURE = re.compile(r'--cfg feature="([A-Za-z0-9_.+-]+)"')
# A setting of Cargo for the compiler reaches every package, so any command may hold this one. Those for sha1 must.
SOFT_SHA1 = '--cfg sha1_backend="soft"'


class CheckError(Exception):
    """The check cannot decide."""


class Command:
    """One command of the compiler: its program, its source file and its options, each option in one string with its value."""

    def __init__(self, words):
        self.program, self.source, self.options = words[0], None, []
        rest = iter(words[1:])
        for word in rest:
            if word in WITH_VALUE:
                self.options.append(f"{word} {next(rest, '')}")
            elif word.startswith("-"):
                if not word.startswith("--diagnostic-width="):
                    self.options.append(word)
            elif self.source is None:
                self.source = word
            else:
                raise CheckError(f"a command with two source files: {self.source} and {word}")
        if self.source is None:
            raise CheckError("a command without a source file")
        outside = OUTSIDE.match(self.source)
        self.package = outside.groups() if outside else None
        self.features = sorted(match[1] for match in map(FEATURE.fullmatch, self.options) if match)

    def values(self, option):
        """The values of the option in this command."""
        return [text[len(option) + 1 :] for text in self.options if text.startswith(option + " ")]

    def line(self):
        """The command as one line of the record."""
        return shlex.join([self.program, *(word for text in self.options for word in text.split(" ", 1)), self.source])

    def name(self):
        """What the command builds, for a message."""
        kind = "tests" if "--test" in self.options else ", ".join(self.values("--crate-type"))
        return f"{' '.join(self.package) if self.package else self.source.removeprefix('<checkout>/')} ({kind})"


def versions(output, toolchain):
    """The versions and commit hashes that the compiler and Cargo report, both of them those of the toolchain file."""
    releases = re.findall(r"^release: (\S+)$", output, re.M)
    hashes = re.findall(r"^commit-hash: ([0-9a-f]{40})$", output, re.M)
    if len(releases) != 2 or len(hashes) != 2:
        raise CheckError("the output does not begin with rustc -vV and cargo -vV")
    if set(releases) != {toolchain}:
        raise CheckError(f"rustc and cargo report the versions {' and '.join(releases)}, and rust-toolchain.toml names {toolchain}")
    return [f"{VERSION}rustc {releases[0]} {hashes[0]}", f"{VERSION}cargo {releases[1]} {hashes[1]}"]


def with_fixed_names(text, checkout):
    """The text with fixed names for the folder of the packages and the checkout."""
    return re.sub(r"/[^\s'\"=:]*/registry/src/[^/\s]+/", "<packages>/", text).replace(f"{checkout}/", "<checkout>/")


def c_command(output, checkout):
    """The line of the record for the command that compiles SQLCipher, the only C file of the build."""
    commands = [shlex.split(with_fixed_names(text, checkout)) for text in re.findall(r"^running: (.+)$", output, re.M)]
    compiling = [words for words in commands if "-c" in words]
    if len(compiling) != 1 or not SQLCIPHER.fullmatch(compiling[0][-1]):
        raise CheckError(f"SQLCipher has to be the one C file that the build compiles, and these are: {', '.join(words[-1] for words in compiling) or 'none'}")
    return C_COMMAND + shlex.join(compiling[0])


def commands_of(output, checkout, whole):
    """Every command of the compiler in the output. The folders of the checkout and of the packages get fixed names. With whole, the output has to be that of one build."""
    if whole and (not re.search(r"^\s*Finished `release` profile", output, re.M) or re.search(r"^\s*Fresh ", output, re.M)):
        raise CheckError("the output is not that of a finished release build into a new target folder")
    commands = []
    for text in RUNNING.findall(output):
        words = shlex.split(with_fixed_names(text, checkout))
        if words[0].endswith("/bin/rustc") or words[0] == "rustc":
            commands.append(Command(words))
        elif whole and not BUILD_SCRIPT.fullmatch(words[0]):
            raise CheckError(f"the build starts another program: {words[0]}")
    return commands


def in_programs(commands):
    """The commands whose code goes into a program: those without a build script or a macro, and all libraries that these link."""
    by_file = {name: command for command in commands for name in command.values("-C") if name.startswith("extra-filename=")}
    waiting = [command for command in commands if command.values("--crate-name") != ["build_script_build"] and "--test" not in command.options and "bin" in command.values("--crate-type")]
    found = []
    while waiting:
        command = waiting.pop()
        if command not in found:
            found.append(command)
            for library in command.values("--extern"):
                match = re.search(r"(-[0-9a-f]{16})\.(rlib|rmeta)$", library)
                if match:
                    waiting.append(by_file[f"extra-filename={match[1]}"])
    return found


def refused(commands):
    """One line for each thing that item 5 does not allow."""
    bad = []
    for command in commands:
        for text in command.options:
            if not ALLOWED.fullmatch(text) and not FEATURE.fullmatch(text) and text != SOFT_SHA1:
                bad.append(f"{command.name()}: item 5 does not name the argument {text}")
        if command.package and command.package[0] == "sha1" and SOFT_SHA1 not in command.options:
            bad.append(f"{command.name()}: the argument {SOFT_SHA1} is missing")
    programs = in_programs(commands)
    if not programs:
        raise CheckError("no command builds a program")
    return bad + [f"{command.name()}: its code goes into a program, and it is built without {setting}" for command in programs for setting in SETTINGS if f"-C {setting}" not in command.options]


def differences(recorded, found):
    """What differs between two lists of record lines, in words. Lines that differ in hashes only are counted: another change causes them."""
    old, new = (list((Counter(a) - Counter(b)).elements()) for a, b in ((recorded, found), (found, recorded)))
    said, hashes = [], 0
    for line in new:
        if line.startswith((VERSION, C_COMMAND)):
            said.append(f"now {line}")
            continue
        command = Command(shlex.split(line))
        name = command.name()
        same = [other for other in old if not other.startswith((VERSION, C_COMMAND)) and Command(shlex.split(other)).name() == name]
        if not same:
            said.append(f"new command: {name}")
            continue
        old.remove(same[0])
        before, after = (Counter(HASH.sub("HASH", text) for text in [c.program, *c.options]) for c in (Command(shlex.split(same[0])), command))
        parts = [f"no longer {text}" for text in before - after] + [f"now {text}" for text in after - before]
        if parts:
            said.append(f"{name}: " + "; ".join(parts))
        else:
            hashes += 1
    said += [f"was {line}" if line.startswith((VERSION, C_COMMAND)) else f"command gone: {Command(shlex.split(line)).name()}" for line in old]
    return said + ([f"{hashes} more commands differ only in hashes"] if hashes else [])


def main():
    """Run the check that the argument names."""
    if len(sys.argv) != 2:
        raise CheckError("one argument is needed: the record, or the word features")
    output = sys.stdin.read()
    wants_features = sys.argv[1] == "features"
    commands = commands_of(output, os.getcwd(), whole=not wants_features)
    if wants_features:
        print("\n".join(sorted({f"{c.package[0]} v{c.package[1]} [{','.join(c.features)}]" for c in commands if c.package})))
        return 0
    toolchain = tomllib.loads(Path("rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]
    found = [*versions(output, toolchain), c_command(output, os.getcwd())] + sorted(command.line() for command in commands)
    bad = refused(commands)
    for line in bad:
        print(f"::error::{line}")
    record = Path(sys.argv[1])
    recorded = record.read_text(encoding="utf-8").splitlines() if record.exists() else []
    changed = differences(recorded, found)
    for line in changed:
        print(f"::error::not as recorded: {line}")
    if changed:
        print("The record that fits this build:", *found, "End of the record.", sep="\n")
    if not bad and not changed:
        print(f"All {len(commands)} commands and the one for SQLCipher are as recorded.")
    return 1 if bad or changed else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (CheckError, OSError, ValueError, KeyError) as error:
        print(f"::error::cannot decide: {error}")
        sys.exit(2)
