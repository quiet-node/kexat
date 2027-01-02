#!/usr/bin/env python3
"""Shows that the item check refuses what it has to refuse, and allows what the list allows (ADR 0045).

Usage: check_proof.py LIST RECORDS PROOF_SOURCE

RECORDS holds what the reader wrote about the test programs under PROOF_SOURCE. Each module of `refused.rs` is judged as if it stood in the function of the row that its comment names (`none`: in no row; `macro of f`: the function `f` of the module has a row for the macro `assert_type_eq` of `typenum`, and every use stays where it is; `open PACKAGE`: as if that package were open), and each function of `allowed.rs` in its own row, or, for `open_PACKAGE`, in a crate that the list opens that package to. Exit code: 0 all as expected, 1 otherwise.
"""

import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import check_items

CRATE = "item_check_proof"
MACRO_OF_F = "macro of f"
MARKED = (" (inside other code)", " (a second one of this path)")  # As driver.rs writes them.
MODULE = re.compile(r"^// ([^|\n]+) \| ([^\n]+)\nmod (\w+) \{", re.MULTILINE)


def judge(uses, row, target, rows, open_packages):
    """Returns the refused uses, with every use put into the function of the row."""
    place = next((r["functions"][0] for r in rows if r["name"] == row and r["functions"]), "nowhere")
    found = []
    for old, kind, item, packages in uses:
        # An import keeps its own kind of place, and so does the hidden type that a trait method hands out. A place that the reader marked stays marked.
        where = old if old.endswith(MARKED) or check_items.IMPORT.search(old) or "{anon_assoc#" in old else place
        if not check_items.allowed(target, where, kind, item, packages, rows, open_packages):
            found.append(f"{kind} {item}")
    return found


def main(arguments):
    list_path, records, source = (pathlib.Path(argument) for argument in arguments)
    rows, open_packages = check_items.read_list(list_path)
    crates = {row["name"]: row["crate"] for row in rows}
    # The rows stand for functions of the product, which the proof does not know.
    rows = [dict(row, functions=[f"{row['crate']}::{number}"]) for number, row in enumerate(rows)]
    uses = list(check_items.read_records(records, f"{CRATE}.lib"))
    wrong = []

    def of(part, name):
        path = re.compile(rf"(<.*)?\b{CRATE}::{part}::{name}\b")
        return [use for use in uses if path.match(use[0])]

    allowed = {place.split("::")[2] for place, *_ in uses if place.startswith(f"{CRATE}::allowed::") and "{use#" not in place.split("::")[2]}
    names = {row["name"].replace(" ", "_").replace("-", "_"): row["name"] for row in rows}
    opened = {f"open_{entry['package']}": entry for entry in open_packages}
    for function in sorted(allowed):
        if function in opened:
            crate = opened[function]["crates"][0]
            wrong += [f"allowed.rs: {function}: refused, but the list opens the package: {use}" for use in judge(of("allowed", function), None, crate, rows, open_packages)]
            for other in ("kexat_types.lib", crate.replace(".lib", ".bin")):
                if not judge(of("allowed", function), None, other, rows, open_packages):
                    wrong.append(f"allowed.rs: {function} passes in {other}")
            continue
        row = names.get(function)
        if row is None:
            wrong.append(f"allowed.rs: {function} is no row of the list")
            continue
        wrong += [f"allowed.rs: {function}: refused, but the list allows it: {use}" for use in judge(of("allowed", function), row, crates[row], rows, open_packages)]
        # A listed use in another function, and in another crate. Only a row that lists all of this one may let the program pass.
        own = set(next(r["items"] for r in rows if r["name"] == row))
        for other in rows:
            if other["name"] != row and not own <= set(other["items"]):
                if not judge(of("allowed", function), other["name"], other["crate"], rows, open_packages):
                    wrong.append(f"allowed.rs: {function} passes in the function of {other['name']}")
        if not judge(of("allowed", function), row, "kexat_types.lib", rows, open_packages):
            wrong.append(f"allowed.rs: {function} passes in another crate")
        if not judge(of("allowed", function), row, crates[row].replace(".lib", ".bin"), rows, open_packages):
            wrong.append(f"allowed.rs: {function} passes in a program of the same name")
    wrong += [f"allowed.rs has no function for the row {row}" for name, row in names.items() if name not in allowed]
    wrong += [f"allowed.rs has no function for the open package: {name}" for name in opened if name not in allowed]
    text = (source / "refused.rs").read_text(encoding="utf-8")
    modules = MODULE.findall(text)
    if len(modules) != len(re.findall(r"^mod ", text, re.MULTILINE)):
        wrong.append("refused.rs: a module has no line that names its row and its refusal")
    for row, expected, name in modules:
        _, stand_in, package = row.partition("open ")
        if row == MACRO_OF_F:
            own = [{"name": row, "crate": "kexat_sys.lib", "functions": [f"{CRATE}::refused::{name}::f"], "items": ["macro typenum::assert_type_eq"]}]
            found = [f"{use[1]} {use[2]} in {use[0]}" for use in of("refused", name) if use[1] == "macro" and not check_items.allowed("kexat_sys.lib", *use, own, [])]
            if len(found) != 1 or not re.search(expected, found[0]):
                wrong.append(f"refused.rs: {name} passes the check, or another function is refused: {found}")
            continue
        if row != "none" and not stand_in and row not in crates:
            wrong.append(f"refused.rs: {name} names no row of the list: {row}")
            continue
        # The record of an `include!` or of a macro outside every function names a line of the file and no module.
        start = text[:text.index(f"\nmod {name} {{") + 1].count("\n") + 1
        end = start + text[text.index(f"\nmod {name} {{") + 1:].split("\n}", 1)[0].count("\n") + 1
        macros = [use for use in uses if use[1] in ("include", "loose macro") and start <= int(re.search(r"refused\.rs:([0-9]+)", use[2])[1]) <= end]
        judged = open_packages
        if stand_in:
            # Any package of the proof can stand in for an open one, and `u8` for a type that it must not get.
            judged = [dict(entry, package=package, crates=["kexat_sys.lib"], refused=[*entry["refused"], r"\bu8\b"]) for entry in open_packages]
        found = judge(of("refused", name) + macros, row, crates.get(row, "kexat_sys.lib"), rows, judged)
        if not any(re.search(expected, use) for use in found):
            wrong.append(f"refused.rs: {name} passes the check, or is refused for something else: {found}")
    for line in wrong:
        print(f"::error::{line}".replace("##[", "##\\u005b"))  # As in check_items.py.
    print(f"Proof of the item check: {len(modules)} forbidden and {len(allowed)} allowed programs, {len(wrong)} not as expected.")
    return 1 if wrong or not modules or not allowed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
