#!/usr/bin/env python3
"""Compares the recorded uses of outside packages with the list of what Kexat's code may use (ADR 0045).

Usage: check_items.py LIST RECORDS TARGET...

LIST is the TOML file with the allowed uses, RECORDS the folder that the reader of the compiler's data (driver.rs) wrote. It holds at least one file for each TARGET, such as `kexat.bin` or `kexat_types.lib`: one for each set of features that the target was built with. Everything that no row allows is printed and refused. Exit code: 0 nothing refused, 1 something refused, 2 the check could not run.
"""

import pathlib
import re
import sys
import tomllib

# Uses that have no row: rule 1 of the ADR refuses a listed type in a public item, and what the reader cannot read is refused.
NEVER = {"include", "loose macro", "public type", "public name", "unreadable", "assembly"}
KINDS = NEVER | {"bound", "built", "call", "cast", "constant", "extern", "field", "impl for", "impl of", "link", "macro", "name", "static", "through", "type", "variant"}
IMPORT = re.compile(r"\{use#[0-9]+\}$")
# What no row has to name, because it runs no code of a package. The types that these carry are recorded apart from them.
# A method of Option or Result that asks its types for a trait has a record of the kind `bound` for it.
CARRIES = (
    re.compile(r"through core::(option::Option|result::Result)(::<[^ ]+( [^ ]+)*>)?::\w+$"),
    re.compile(r"through core::mem::drop$"),
    # The first half of `?`. The second half, `from_residual`, can convert the error with code of a package.
    re.compile(r"(call|bound) <core::(option::Option|result::Result)<.*> as core::ops::try_trait::Try>(::branch)?$"),
    re.compile(r"bound <core::(option::Option|result::Result)<.*> as core::ops::try_trait::FromResidual>$"),
    # The error stays the same type, so the conversion runs no code of a package.
    re.compile(r"(call|bound) <core::option::Option<.*> as core::ops::try_trait::FromResidual<core::option::Option<!>>>(::from_residual)?$"),
    re.compile(r"(call|bound) <core::result::Result<.*, ([^ ].*)> as core::ops::try_trait::FromResidual<core::result::Result<!, \2>>>(::from_residual)?$"),
)
LIFETIME = re.compile(r"for<'[^>]*> |'\w+(?!')(, | )?")
NUMBER = re.compile(r"typenum::uint::UInt<(typenum::uint::UTerm|#[0-9]+), typenum::bit::B([01])>")
# A library and a program of one package can have the same crate name, so a row names one of the two.
TARGET = re.compile(r"\w+\.(?:lib|bin)")
FILE = re.compile(r"(\w+\.(?:lib|bin))(?:-[0-9a-f]+)?\.txt")
# `update` takes the bytes of an array of any length as those of a slice.
UPDATE = re.compile(r"(?<= as digest::digest::Digest>::update::<&)\[u8; [^\]]+\](?=>$)")
PATH = re.compile(r"\w+(?:::\w+)+")
METHOD = re.compile(r"call <.+ as (\w+(?:::\w+)+).*>::(\w+)(?:::<.*>)?$")
CLOSURE = re.compile(r"\{closure@[^{}]*\}")


class Unusable(Exception):
    """The list or the records do not have the expected form."""


def short(item):
    """Leaves out what says nothing about a use: lifetimes, the place of a closure, and the long form of a number in a type."""
    item = CLOSURE.sub("{closure}", LIFETIME.sub("", item))
    while (number := NUMBER.search(item)) is not None:
        value = 0 if number[1].startswith("typenum") else int(number[1][1:])
        item = f"{item[:number.start()]}#{2 * value + int(number[2])}{item[number.end():]}"
    return UPDATE.sub("[u8]", item)


def names(row):
    """Returns what the items of a row name. To write a path runs nothing: the use of what it names has a record of its own."""
    found = {name for item in row["items"] for name in PATH.findall(item)}
    return found | {f"{method[1]}::{method[2]}" for item in row["items"] if (method := METHOD.match(item))}


def read_list(path):
    """Returns the rows of the list and the packages that are open apart from some refused calls."""
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    rows, open_packages = data.pop("use"), data.pop("open", [])
    if data:
        raise Unusable(f"unknown key in the list: {sorted(data)}")
    for row in rows:
        if set(row) != {"name", "crate", "functions", "items"}:
            raise Unusable(f"a row has other keys than name, crate, functions and items: {row}")
        if not TARGET.fullmatch(row["crate"]):
            raise Unusable(f"a row does not say whether its crate is a library or a program: {row['crate']}")
        for item in row["items"]:
            if not any(item.startswith(kind + " ") for kind in KINDS - NEVER):
                raise Unusable(f"an item does not start with a kind of use that a row can allow: {item}")
    for entry in open_packages:
        if set(entry) != {"package", "crates", "refused", "hands_out"}:
            raise Unusable(f"an open package has other keys than package, crates, refused and hands_out: {entry}")
        if not all(TARGET.fullmatch(crate) for crate in entry["crates"]):
            raise Unusable(f"an open package does not say whether its crates are libraries or programs: {entry['crates']}")
    return rows, open_packages


def read_records(folder, target):
    """Yields place, kind, item and packages of each recorded use of one target, such as `kexat.bin`, in every build of it."""
    paths = sorted(path for path in folder.iterdir() if (name := FILE.fullmatch(path.name)) and name[1] == target)
    if not paths:
        raise Unusable(f"no records for {target}: the reader did not see it")
    for path in paths:
        lines = path.read_text(encoding="utf-8").split("\n")
        # The last line says that the reader came to its end.
        if lines[-2:] != ["end", ""]:
            raise Unusable(f"the records in {path.name} are not complete")
        for line in lines[:-2]:
            fields = line.split("\t")
            if len(fields) != 4 or fields[1] not in KINDS:
                raise Unusable(f"{path.name}: a record that this check does not know: {line!r}")
            yield short(fields[0]), fields[1], short(fields[2]), set(fields[3].split())


def allowed(target, place, kind, item, packages, rows, open_packages):
    """Says whether the list allows one use in one target, such as `kexat.bin`."""
    if kind in NEVER:
        return False
    use = f"{kind} {item}"
    if any(pattern.match(use) for pattern in CARRIES) or use.startswith(f"through {target.partition('.')[0]}::"):
        return True
    mine = [row for row in rows if row["crate"] == target]
    # An import belongs to no function. What it names has to be in a row of this crate.
    if any((place in row["functions"] or kind == "name" and IMPORT.search(place)) and (use in row["items"] or kind == "name" and item in names(row)) for row in mine):
        return True
    return any(
        target in entry["crates"] and not any(re.search(pattern, item) for pattern in entry["refused"]) and packages_besides(entry, item, packages) == {entry["package"]}
        for entry in open_packages
    )


def packages_besides(entry, item, packages):
    """Returns the packages of a use. An item of another package that the open one hands out as its own counts as the open one's."""
    for path in entry["hands_out"]:
        rest = re.sub(rf"\b{re.escape(path)}\b", "", item)
        other = path.partition("::")[0]
        if rest != item and f"{other}::" not in rest:
            packages = {entry["package"] if package == other else package for package in packages}
    return packages


def refused(list_path, folder, targets):
    """Returns the uses that no row of the list allows, as (target, place, use)."""
    rows, open_packages = read_list(list_path)
    unknown = [path.name for path in folder.glob("*.txt") if not (name := FILE.fullmatch(path.name)) or name[1] not in targets]
    if unknown:
        raise Unusable(f"records of something that is no target: {sorted(unknown)}")
    # A use that two builds of one target share is named once.
    return list(dict.fromkeys(
        (target, place, f"{kind} {item}")
        for target in targets
        for place, kind, item, packages in read_records(folder, target)
        if not allowed(target, place, kind, item, packages, rows, open_packages)
    ))


def main(arguments):
    if len(arguments) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        found = refused(pathlib.Path(arguments[0]), pathlib.Path(arguments[1]), arguments[2:])
    except (Unusable, OSError, ValueError, KeyError, TypeError, re.error) as error:
        print(f"::error::The item check could not run: {error}")
        return 2
    for target, place, use in found:
        print(f"{target}\t{place}\t{use}")
    print(f"Item check: {len(found)} refused in {len(arguments) - 2} crates.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
