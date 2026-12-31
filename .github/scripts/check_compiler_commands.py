#!/usr/bin/env python3
"""Compare the compiler commands of a release build with the record of them (ADR 0045, amendment of 2026-12-26, item 5; ADR 0013, "Compiler command").

Usage, in the root folder of the checkout:
  check_compiler_commands.py RECORD < OUTPUT      refuse a command that item 5 does not allow, and any difference from RECORD
  check_compiler_commands.py features < OUTPUT    print the outside packages with their features, in the form that `check_allowlist.py build` reads;
                                                   here OUTPUT may also hold a run of the tests that builds on the first build

OUTPUT holds what `rustc -vV` and `cargo -vV` print, and then what Cargo prints with `-v` for a build into a new target folder in the checkout.
After it come the lines that the build scripts leave in that folder: `running: ...` for each program they start, where one command compiles SQLCipher and no other C file,
and `FILE:cargo::rustc-cfg=...` for each --cfg they set, with the path of the file in the checkout.
Everything in a command has to have a form that this file names. What has another form is refused, also when the record holds it.
A difference is named on standard output, and the record that fits this build follows it, so that a wanted change can be recorded after its review.

CARGO_HOME names the folder of Cargo, as for the build.

Exit codes: 0 when all is as recorded, 1 when it is not, 2 when the check cannot decide (fail closed).
"""

import os
import re
import shlex
import sys
import tomllib
from collections import Counter
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(str(Path(__file__).resolve().parent))

from log_text import quoted  # noqa: E402

RUNNING = re.compile(r"\s*Running `(.*)`")
OUTSIDE = re.compile(r"<packages>/([A-Za-z0-9_-]+?)-([0-9]+\.[0-9]+\.[0-9]+[0-9A-Za-z.+-]*)/")
OWN = re.compile(r"crates/(?:[A-Za-z0-9_-]+/)+[A-Za-z0-9_-]+\.rs")
# Where Cargo puts what one command builds.
OUT = r"<checkout>/target/release/build/[A-Za-z0-9_-]+/[0-9a-f]{16}/out"
BUILD_SCRIPT = re.compile(rf"{OUT}/build_script_[A-Za-z0-9_]+")
TEST_PROGRAM = re.compile(r"<checkout>/target/release/[A-Za-z0-9_/-]+")
LIBRARY = re.compile(rf"[A-Za-z0-9_]+=({OUT})/lib[A-Za-z0-9_]+(-[0-9a-f]{{16}})\.(?:rlib|rmeta|dylib)")
# What the build script of SQLCipher starts: questions about the compiler, the command that compiles it, and those that put the result into a library.
OBJECT = rf"{OUT}/[0-9a-f]{{16}}-sqlcipher\.o"
SQLCIPHER = re.compile(
    r"cc -O3( -f(function-sections|data-sections|PIC))* --target=arm64-apple-macosx -mmacosx-version-min=[0-9.]+ -w( -[DU][A-Z_][A-Z0-9_]*(=[A-Za-z0-9_]+)?)+"
    rf" -o {OBJECT} -c <packages>/sqlcipher-src-[A-Za-z0-9.+-]+/sqlcipher/sqlcipher\.c"
)
OTHER_STEPS = re.compile(
    rf"cc -E {OUT}/[0-9]+detect_compiler_family\.c|cc (-\?|--version)|xcrun --show-sdk-version --sdk macosx|ar cqD? {OUT}/libsqlcipher\.a {OBJECT}|ar s {OUT}/libsqlcipher\.a"
)
BUILD_SCRIPT_CFG = re.compile(r"^target/release/build/([A-Za-z0-9_-]+)/[^:\s]+:cargo::?rustc-cfg=(.+)$", re.M)
# The two lines of the record that are no commands begin with VERSION, and the one for SQLCipher with C_COMMAND. In that one the order counts: a later option undoes an earlier one.
VERSION = "version: "
C_COMMAND = "C: "
HASH = re.compile(r"-?[0-9a-f]{16}")
# Options whose value is the next word.
WITH_VALUE = {"--crate-name", "--crate-type", "--out-dir", "--extern", "--cap-lints", "--cfg", "--check-cfg", "--remap-path-prefix", "--target", "-C", "-L", "-l"}
# What Cargo adds on its own, and what it takes from the manifests, the release profile and the build scripts. A --cfg and an --extern are checked apart from these.
ALLOWED = re.compile(
    r"--crate-name [A-Za-z0-9_]+|--crate-type (lib|bin|proc-macro)|--edition=20[0-9]{2}|--error-format=json|--json=[a-z,-]+|--emit=dep-info,(metadata,)?link"
    rf"|--out-dir {OUT}|-L (dependency|native)={OUT}|-l (framework=[A-Za-z]+|static=sqlcipher)|--cap-lints (allow|warn)|--check-cfg cfg\(.*\)"
    r"|--(allow|warn|force-warn|deny|forbid)=[a-z0-9_:-]+|--remap-path-prefix[ =][^@].*"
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
        if not words:
            raise CheckError("an empty line where a command has to be")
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


def with_fixed_names(text, checkout, cargo_home):
    """The text with fixed names for the folders of the packages of crates.io, of Cargo and of the checkout."""
    for folder, name in (
        (rf"{re.escape(cargo_home)}/registry/src/index\.crates\.io-[0-9a-f]{{16}}", "<packages>"),
        (re.escape(cargo_home), "<cargo-home>"),
        (re.escape(checkout), "<checkout>"),
    ):
        text = re.sub(rf"(?<![^\s'\"=`]){folder}(?=[/=\s'\"]|$)", name, text)
    return text


def commands_of(output, whole):
    """Every command of the compiler in the output. With whole, the output has to be that of one build, and otherwise tests may run after it."""
    if whole and (not re.search(r"^\s*Finished `release` profile", output, re.M) or re.search(r"^\s*Fresh ", output, re.M)):
        raise CheckError("the output is not that of a finished release build into a new target folder")
    commands = []
    for text in RUNNING.findall(output):
        words = shlex.split(text)
        if words and words[0].rsplit("/", 1)[-1] == "rustc":
            commands.append(Command(words))
        elif not words or not (BUILD_SCRIPT.fullmatch(words[0]) or not whole and (words[0] == "rustdoc" or TEST_PROGRAM.fullmatch(words[0]))):
            raise CheckError(f"the build starts another program: {text}")
    return commands


def refused_in_place(command):
    """One line when the command starts another compiler than that of the toolchain, which Cargo names without a folder, or builds a file from elsewhere."""
    bad = [f"{command.name()}: it starts another compiler, {command.program}"] if command.program != "rustc" else []
    return bad if command.package or OWN.fullmatch(command.source) else [*bad, f"{command.name()}: its source is neither in a package of crates.io nor in a crate of Kexat"]


def in_programs(commands, by_file):
    """The commands whose code goes into a program: those that build one, and all libraries that these link."""
    waiting = [command for command in commands if "bin" in command.values("--crate-type") and not command.values("--crate-name")[0].startswith("build_script_")]
    found = []
    while waiting:
        command = waiting.pop()
        if command not in found:
            found.append(command)
            waiting += [by_file[match.groups()] for match in map(LIBRARY.fullmatch, command.values("--extern")) if match and match.groups() in by_file]
    return found


def refused(commands, output):
    """One line for each thing in the commands of the compiler that item 5 does not allow."""
    bad = []
    by_file = {(folder, name.removeprefix("extra-filename=")): c for c in commands for folder in c.values("--out-dir") for name in c.values("-C") if name.startswith("extra-filename=")}
    of_build_scripts = {(package, value) for package, value in BUILD_SCRIPT_CFG.findall(output)}
    for command in commands:
        bad += refused_in_place(command)
        package = command.package[0] if command.package else "".join(Path(command.source).parts[1:2])
        for text in command.options:
            library = LIBRARY.fullmatch(text.removeprefix("--extern "))
            if library and library.groups() not in by_file:
                bad.append(f"{command.name()}: no command of this build makes the library of {text}")
            elif not library and text not in (SOFT_SHA1, "--extern proc_macro") and not ALLOWED.fullmatch(text) and not FEATURE.fullmatch(text):
                if (package, text.removeprefix("--cfg ")) not in of_build_scripts:
                    bad.append(f"{command.name()}: item 5 does not name the argument {text}")
        if "sha1" in (package, *command.values("--crate-name")) and SOFT_SHA1 not in command.options:
            bad.append(f"{command.name()}: the argument {SOFT_SHA1} is missing")
    programs = in_programs(commands, by_file)
    if not programs:
        raise CheckError("no command builds a program")
    return bad + [f"{command.name()}: its code goes into a program, and it is built without {setting}" for command in programs for setting in SETTINGS if f"-C {setting}" not in command.options]


def c_commands(output, commands):
    """The lines of the record for the commands that compile C code, and one line for each thing in them that is refused."""
    steps = [shlex.split(text) for text in re.findall(r"^running: (.*)$", output, re.M)]
    compiling = [words for words in steps if not OTHER_STEPS.fullmatch(" ".join(words))]
    bad = [f"a build script starts something else than the one compiler command for SQLCipher: {shlex.join(words)}" for words in compiling if not SQLCIPHER.fullmatch(" ".join(words))]
    wanted = sum(1 for command in commands if command.package and command.package[0] == "libsqlite3-sys" and command.values("--crate-type") == ["lib"])
    if len(compiling) != wanted:
        bad.append(f"the build compiles SQLCipher {len(compiling)} times and has to do it {wanted} times")
    return [C_COMMAND + shlex.join(words) for words in compiling], bad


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
        before, after = (Counter(HASH.sub("HASH", text) for text in [c.program, *c.options, c.source]) for c in (Command(shlex.split(same[0])), command))
        parts = [f"no longer {text}" for text in before - after] + [f"now {text}" for text in after - before]
        if parts:
            said.append(f"{name}: " + "; ".join(parts))
        elif HASH.sub("HASH", same[0]) != HASH.sub("HASH", line):
            said.append(f"{name}: the same arguments in another order, now {line}")
        else:
            hashes += 1
    said += [f"was {line}" if line.startswith((VERSION, C_COMMAND)) else f"command gone: {Command(shlex.split(line)).name()}" for line in old]
    return said + ([f"{hashes} more commands differ only in hashes"] if hashes else [])


def main():
    """Run the check that the argument names."""
    if len(sys.argv) != 2:
        raise CheckError("one argument is needed: the record, or the word features")
    output = with_fixed_names(sys.stdin.read(), os.getcwd(), os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo"))
    wants_features = sys.argv[1] == "features"
    commands = commands_of(output, whole=not wants_features)
    if wants_features:
        for line in (line for command in commands for line in refused_in_place(command)):
            raise CheckError(line)
        print("\n".join(sorted({f"{c.package[0]} v{c.package[1]} [{','.join(c.features)}]" for c in commands if c.package})))
        return 0
    toolchain = tomllib.loads(Path("rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]
    of_sqlcipher, bad = c_commands(output, commands)
    found = [*versions(output, toolchain), *of_sqlcipher] + sorted(command.line() for command in commands)
    if any("##[" in line for line in found):
        raise CheckError("a command holds text that the log would not show as it is")
    bad = refused(commands, output) + bad
    for line in bad:
        print(f"::error::{quoted(line)}")
    record = Path(sys.argv[1])
    recorded = record.read_text(encoding="utf-8").splitlines() if record.exists() else []
    changed = differences(recorded, found)
    for line in changed:
        print(f"::error::{quoted('not as recorded: ' + line)}")
    if changed:
        print("The record that fits this build:", *found, "End of the record.", sep="\n")
    if not bad and not changed:
        print(f"All {len(found) - 2} commands are as recorded.")
    return 1 if bad or changed else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (CheckError, OSError, ValueError, KeyError) as error:
        print(f"::error::{quoted(f'cannot decide: {error}')}")
        sys.exit(2)
