#!/usr/bin/env python3
"""Check the compiler commands of a release build and compare them with their record (ADR 0045, amendment of 2026-12-26, item 5).

Usage, in the checkout: check_compiler_commands.py VERSIONS CARGO_HOME [NAME LOG TARGET]...

VERSIONS holds the output of `cargo -vV` and then of `rustc -vV`. Each LOG is what Cargo printed with `-v` or `-vv` for one build in the new folder TARGET, and CARGO_HOME is the folder with the fetched packages. A NAME that the record knows is a released program, and its commands are compared. The build with the name `vectors` has no record: it holds the tests with the known answers.

Every command may hold only what ADR 0045 names, the features of each outside package are those of the list of packages, and what goes into a program is optimised and has no debug assertions. A command that breaks one of these is refused.

The record follows the lock file, the manifests and the toolchain. A pull request that changes one of the first two may not change the record with it (AGENTS.md section 12), so a difference from the record is no refusal here. It gets an exit code of its own, and the release workflow publishes nothing from such a run.

Exit code: 0 all in order, 1 something refused, 2 the check could not run, 3 in order, but not equal to the record.
"""

import re
import shlex
import sys
import tomllib
from collections import Counter
from pathlib import Path

sys.path.append(str(Path(__file__).parent))
from check_allowlist import read_lists
from log_text import quoted

RECORD = ".github/compiler-commands.txt"
PROGRAMS = ("kexat", "kexatd")
VECTORS = "vectors"

# A command in the output of Cargo. With `-vv` the variables in front of it can hold line ends.
RUNNING = re.compile(r"^ +Running `((?:[^`]|`(?!\n))*)`$", re.MULTILINE)
VARIABLE = re.compile(r"([A-Z_a-z][A-Z_a-z0-9]*)=", re.ASCII)
# The variables that Cargo itself sets in front of a command, as the builds on the runner show them. `-vv` prints them.
OF_COMPILER = r"CARGO|CARGO_(?:CRATE_NAME|MANIFEST_(?:DIR|PATH)|PKG_[A-Z_]+|BIN_NAME|PRIMARY_PACKAGE|TARGET_TMPDIR)|OUT_DIR|DYLD_FALLBACK_LIBRARY_PATH"
OF_BUILD_SCRIPT = OF_COMPILER + r"|CARGO_(?:CFG|FEATURE)_[A-Z0-9_]+|CARGO_MANIFEST_LINKS|CARGO_ENCODED_RUSTFLAGS|CARGO_TRIM_PATHS_(?:REMAP|SCOPE)|DEBUG|HOST|NUM_JOBS|OPT_LEVEL|PROFILE|RUSTC|RUSTDOC|TARGET"
PACKAGE = re.compile(r"PACKAGES/([^/]+?)-([0-9]+\.[0-9]+\.[0-9][^/]*)/")
FEATURE = re.compile(r'feature="([^"]+)"')
BUILD_SCRIPT = "build_script_"

# Each option with its value, as one text. Cargo derives these from the manifests, the profile and the build scripts, or adds them for its messages and bookkeeping.
ALONE = re.compile(
    r"--edition=20[0-9]{2}|--error-format=json|--json=[a-z,-]+|--emit=[a-z,-]+|--test|--(?:warn|deny|forbid|allow|force-warn)=[a-z0-9_:-]+|--diagnostic-width=[0-9]+"
)
WITH_VALUE = re.compile(
    r"--crate-name \w+|--crate-type (?:bin|lib|rlib|proc-macro)|--check-cfg cfg\(.*\)|--cap-lints (?:warn|allow)"
    r'|--cfg feature="[^"]+"|--cfg sha1_backend="soft"|--remap-path-prefix [^ ]+|--print link-args'
    r"|-C (?:opt-level=3|panic=abort|embed-bitcode=no|codegen-units=1|debug-assertions=off|strip=debuginfo|metadata=[0-9a-f]+|extra-filename=-[0-9a-f]+)"
    r"|--out-dir TARGET/[^ ]+|-L (?:dependency|native)=TARGET/[^ ]+|-l (?:static|framework)=\w+"
    r"|--extern (?:\w+:)?\w+(?:=TARGET/[^ ]+)?"
)
TAKES_VALUE = {"--crate-name", "--crate-type", "--check-cfg", "--cap-lints", "--cfg", "--remap-path-prefix", "--print", "-C", "--out-dir", "-L", "-l", "--extern"}
SOURCE = re.compile(r"(?:PACKAGES/|crates/)[\w./+-]+\.rs", re.ASCII)
# The comparison leaves these out: the first two are paths of the target folder, the last sets how wide messages are.
SKIPPED = ("--out-dir ", "-L dependency=", "--diagnostic-width=")


class Unusable(Exception):
    """The output of Cargo, the versions or the record do not have the expected form."""


def refuse_others(variables, allowed):
    """Stop when a command has a variable whose name `allowed` does not match, since it could change what the command makes."""
    for name in variables:
        if not re.fullmatch(allowed, name):
            raise Unusable(f"a command has the variable {name}, which is none that Cargo sets itself")


def commands(text, packages, target):
    """Return the commands of the compiler in the output of Cargo, each as a list of arguments in which an option stands with its value. The folders of the packages and of the build get the names PACKAGES and TARGET."""
    if re.search(r"^ +Fresh ", text, re.MULTILINE):
        raise Unusable("Cargo took something that was built before, so its output does not hold every command")
    if "\r" in text:
        raise Unusable("the output of Cargo holds a carriage return, so a line of it may not be one that Cargo wrote")
    found = []
    for line in RUNNING.findall(text):
        words, variables = shlex.split(line), []
        while words and (variable := VARIABLE.match(words[0])):
            variables.append(variable[1])
            del words[0]
        if any(re.search(r"(?:^|[/=])\.\.(?:/|$)", word) for word in words):
            raise Unusable(f"a command names a folder by `..`: {' '.join(words)[:200]}")
        words = [re.sub(rf"(^|=){re.escape(str(packages))}/", r"\1PACKAGES/", re.sub(rf"(^|=){re.escape(str(target))}/", r"\1TARGET/", word)) for word in words]
        if words and re.fullmatch(r"TARGET/release/build/[^ ]+/build[-_]script[-_]\w+(?:-[0-9a-f]+)?", words[0]) and len(words) == 1:
            refuse_others(variables, OF_BUILD_SCRIPT)
            continue # Cargo runs a build script that it has built.
        if not words or words[0] != "rustc":
            raise Unusable(f"Cargo started something else than the compiler: {' '.join(words)[:200]}")
        refuse_others(variables, OF_COMPILER)
        arguments, rest = [], iter(words[1:])
        for word in rest:
            arguments.append(f"{word} {next(rest, '')}" if word in TAKES_VALUE else word)
        found.append(arguments)
    if not found:
        raise Unusable("the output of Cargo holds no command")
    return found


def value(command, option):
    """Return the values that an option has in one command."""
    return [argument[len(option):] for argument in command if argument.startswith(option)]


def is_program(command):
    """Say whether a command makes a program or a test, and not a build script."""
    return "--test" in command or "--crate-type bin" in command and not "".join(value(command, "--crate-name ")).startswith(BUILD_SCRIPT)


def faults(name, found, rows):
    """Yield one line for each command of one build that holds what ADR 0045 does not allow. `rows` are the rows of the list of packages by name and version."""
    programs = [command for command in found if is_program(command)]
    made = [value(command, "--crate-name ") for command in programs]
    if not programs or name != VECTORS and made != [[name]]:
        yield f"{name}: the output of Cargo does not hold the command of the program"
    # The command of a program names the folder of every library that goes into it.
    linked = {folder for command in programs for folder in value(command, "-L dependency=")}
    for command in found:
        title = f"{name}: {' '.join(value(command, '--crate-name ')) or 'a command without a name'}"
        sources = [argument for argument in command if SOURCE.fullmatch(argument)]
        others = [argument for argument in command if not ALONE.fullmatch(argument) and not WITH_VALUE.fullmatch(argument) and argument not in sources]
        if others or len(sources) != 1 or len(value(command, "--crate-name ")) != 1:
            yield f"{title}: an argument that ADR 0045 does not name, or not one name and one source file: {others or sources}"
            continue
        if (command in programs or set(value(command, "--out-dir ")) & linked) and "-C opt-level=3" not in command:
            yield f"{title}: this goes into a program and has no opt-level=3"
        if "sha1" in value(command, "--crate-name ") and '--cfg sha1_backend="soft"' not in command:
            yield f'{title}: the argument --cfg sha1_backend="soft" is missing'
        if package := PACKAGE.match(sources[0]):
            row = rows.get(package.groups())
            features = {FEATURE.fullmatch(cfg)[1] for cfg in value(command, "--cfg ") if FEATURE.fullmatch(cfg)}
            if row is None:
                yield f"{title}: the list of packages has no row for {package[1]} {package[2]}"
            elif features != (wanted := set() if row["Features"] == "none" else set(row["Features"].split(", "))):
                yield f"{title}: other features than in the list of packages: {sorted(features ^ wanted)}"


def compared(found):
    """Return the commands of one build as the record holds them, sorted."""
    return sorted(shlex.join(["rustc", *(word for argument in command if not argument.startswith(SKIPPED) for word in split(argument))]) for command in found)


def split(argument):
    """Return the one or two words of an argument."""
    option, _, rest = argument.partition(" ")
    return [option, rest] if option in TAKES_VALUE else [argument]


def versions(text):
    """Return the version and the commit hash of Cargo and of the compiler, as `cargo -vV` and `rustc -vV` print them."""
    releases, hashes = re.findall(r"^release: (\S+)$", text, re.MULTILINE), re.findall(r"^commit-hash: ([0-9a-f]{40})$", text, re.MULTILINE)
    if [line.split(" ")[0] for line in text.splitlines() if re.match(r"(?:cargo|rustc) [0-9]", line)] != ["cargo", "rustc"] or len(releases) != 2 or len(hashes) != 2:
        raise Unusable("the versions are not the output of `cargo -vV` and then of `rustc -vV`")
    return releases, hashes


def write(release, commit, builds):
    """Return the text of a record."""
    parts = [f"rustc {release} {commit}\n", *(f"\n[{name}]\n" + "".join(f"{command}\n" for command in builds[name]) for name in PROGRAMS)]
    return "".join(parts)


def read(text):
    """Return the version, the commit hash and the commands by program of a record. Its form is the one that `write` gives it."""
    head, *parts = re.split(r"\n\[(\w+)\]\n", text)
    first = re.fullmatch(r"rustc (\S+) ([0-9a-f]{40})\n", head)
    builds = {name: part.splitlines() for name, part in zip(parts[::2], parts[1::2])}
    if not first or tuple(builds) != PROGRAMS or not all(lines and all(line.startswith("rustc ") for line in lines) for lines in builds.values()) or write(*first.groups(), builds) != text:
        raise Unusable(f"{RECORD} does not have the form of a record")
    return first[1], first[2], builds


def differences(name, old, new):
    """Yield one line for each command that differs between the record and a build, with the arguments that only one of them has."""
    def by_source(lines):
        """Return the commands by what they build. A package has one command for its build script and one for its library."""
        found = {}
        for line in lines:
            words = shlex.split(line)
            found.setdefault(" ".join(word for word in words if SOURCE.fullmatch(word)), []).extend(words)
        return found
    before, after = by_source(old), by_source(new)
    for source in sorted(before.keys() | after.keys()):
        a, b = before.get(source), after.get(source)
        if a == b:
            continue
        if a is None or b is None:
            yield f"{name}: {source}: {'not in the record' if a is None else 'only in the record'}"
        else:
            gone, come = list((Counter(a) - Counter(b)).elements()), list((Counter(b) - Counter(a)).elements())
            yield f"{name}: {source}: " + (f"only in the record {gone}, only in this build {come}" if gone or come else "the same arguments in another order")


def check(root, arguments):
    """Return the refused commands, the differences from the record and the record that this build gives. Raise Unusable when a part is missing."""
    texts, home, *builds = arguments
    if len(builds) % 3 or [*builds[::3]] != [*PROGRAMS, VECTORS]:
        raise Unusable(f"the builds are not {', '.join([*PROGRAMS, VECTORS])}")
    (cargo, release), (_, commit) = versions(Path(texts).read_text(encoding="utf-8"))
    pinned = tomllib.loads((root / "rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]
    old_release, old_commit, old = read((root / RECORD).read_text(encoding="utf-8"))
    refused = []
    if {cargo, release} != {pinned}:
        refused.append(f"rust-toolchain.toml names {pinned}, and the build used Cargo {cargo} and the compiler {release}")
    if release == old_release and commit != old_commit:
        refused.append(f"the compiler {release} comes from the commit {commit}, and the record names {old_commit}")
    lists, bad = read_lists(root)
    if bad:
        raise Unusable("; ".join(bad))
    folders = [*(Path(home) / "registry/src").iterdir()]
    if len(folders) != 1:
        raise Unusable("the folder of Cargo does not hold the packages of one source")
    new = {}
    for name, log, target in zip(builds[::3], builds[1::3], builds[2::3]):
        found = commands(Path(log).read_bytes().decode("utf-8"), folders[0], target)
        refused += faults(name, found, lists["Product"])
        new[name] = compared(found)
    changed = [line for name in PROGRAMS for line in differences(name, old[name], new[name])]
    if release != old_release:
        changed.insert(0, f"the record is of the compiler {old_release}, and the build used {release}")
    text = write(release, commit, new)
    if not changed and text != write(old_release, old_commit, old):
        changed.append("the commands stand in another order")
    return refused, changed, text


def main(arguments):
    """Check what the command line names, print the result and return the exit code."""
    try:
        if len(arguments) < 2:
            raise Unusable(__doc__.splitlines()[2])
        refused, changed, text = check(Path.cwd(), arguments)
    except (Unusable, OSError, ValueError, KeyError) as error:
        print(f"::error::The compiler commands could not be checked: {quoted(str(error))}")
        return 2
    for line in refused:
        print(f"::error::{quoted(line)}")
    if refused:
        return 1
    if not changed:
        print("The compiler commands of both programs are allowed and equal to the record.")
        return 0
    for line in changed:
        print(f"::warning::{quoted(line)}")
    print(f"::warning::The commands are allowed, but {RECORD} does not hold them. No release is published from a commit in this state. The new record:")
    print(text.replace("##[", "##\\u005b"))
    return 3


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
