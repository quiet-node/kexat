#!/usr/bin/env python3
"""Print the licences of the outside packages that the given programs are built from.

Reads the output of `cargo metadata --format-version 1 --filter-platform <target>` on standard input:

    cargo metadata ... | python3 -I third_party_notices.py <package of a program> [...]

The packages have to be fetched. The Rust standard library is no package, so it is not in the output:
Rust ships its notices in `share/doc/rust/COPYRIGHT-library.html` of the toolchain.
"""

import json
import re
import sys
from pathlib import Path

LICENCE_FILE = re.compile(r"(licen[cs]e|copying|notice|copyright)([-._].*)?", re.IGNORECASE)
# Code that a package brings and that has no licence file, because nobody holds a copyright on it.
PUBLIC_DOMAIN = {"sqlcipher-src": "SQLite (https://sqlite.org/copyright.html)"}


def outside_packages(metadata: dict, programs: list[str]) -> list[dict]:
    """The outside packages of the programs, sorted. Those for tests only are left out.

    Packages that only build others stay in: one of them can bring the C code that gets compiled.
    """
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    members = {packages[member]["name"]: member for member in metadata["workspace_members"]}
    if missing := [name for name in programs if name not in members]:
        sys.exit(f"error: no package of the workspace: {', '.join(missing)}")
    seen, waiting = set(), [members[name] for name in programs]
    while waiting:
        if (package := waiting.pop()) not in seen:
            seen.add(package)
            waiting += [
                dependency["pkg"]
                for dependency in nodes[package]["deps"]
                if any(kind["kind"] != "dev" for kind in dependency["dep_kinds"])
            ]
    outside = [packages[package] for package in seen if packages[package]["source"]]
    return sorted(outside, key=lambda package: (package["name"], package["version"]))


def notice(package: dict) -> str:
    """The name, the licence and every licence file of a package, those of bundled code included."""
    folder = Path(package["manifest_path"]).parent
    files = sorted(
        path for path in folder.rglob("*") if path.is_file() and LICENCE_FILE.fullmatch(path.name)
    )
    title = f"{package['name']} {package['version']}"
    if not files:
        sys.exit(f"error: {title} holds no licence file")
    parts = [f"{'=' * 80}\n{title}\nLicence: {package['license'] or 'see below'}\n"]
    for path in files:
        text = path.read_text(encoding="utf-8").strip()
        parts.append(f"{'-' * 80}\n{path.relative_to(folder)}\n\n{text}\n")
    if code := PUBLIC_DOMAIN.get(package["name"]):
        parts.append(f"{'-' * 80}\nIt also holds code in the public domain: {code}\n")
    return "\n".join(parts)


def main() -> None:
    programs = sys.argv[1:]
    if not programs:
        sys.exit("usage: third_party_notices.py <package of a program> [...] < metadata")
    notices = [notice(package) for package in outside_packages(json.load(sys.stdin), programs)]
    print("\n".join([f"Outside packages for {', '.join(programs)}.\n", *notices]), end="")


if __name__ == "__main__":
    main()
