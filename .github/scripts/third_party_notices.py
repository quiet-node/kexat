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

# A path that speaks of a licence: its file is printed, or the script stops.
LICENCE_PATH = re.compile(r"licen[cs]e|copying|notice|copyright", re.IGNORECASE)
# The endings of a licence text, that of `LICENSE-APACHE-2.0` included.
TEXT_ENDING = re.compile(r"|\.(md|txt|mit|apache|lesser|[0-9]+)", re.IGNORECASE)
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


def licence_texts(package: dict, title: str) -> list[tuple[Path, str]]:
    """The path in the package and the text of every licence file, the one that the package declares included.

    Stops the script when a file may be a licence but cannot be printed as one, so that none is left out unseen.
    """
    folder = Path(package["manifest_path"]).parent
    paths = {path.relative_to(folder) for path in folder.rglob("*") if path.is_symlink() or not path.is_dir()}
    paths = {path for path in paths if LICENCE_PATH.search(str(path))}
    declared = {Path(package["license_file"])} if package["license_file"] else set()
    if not paths | declared:
        sys.exit(f"error: {title} holds no licence file")
    texts = []
    for path in sorted(paths | declared):
        file = folder / path
        if not file.is_file() or folder.resolve() not in file.resolve().parents:
            sys.exit(f"error: {title} holds {path}, which is no file of the package")
        if path not in declared and not TEXT_ENDING.fullmatch(path.suffix):
            sys.exit(f"error: {title} holds {path}: licence text or not?")
        if not (text := file.read_text(encoding="utf-8").strip()):
            sys.exit(f"error: {title} holds {path} without text")
        texts.append((path, text))
    return texts


def notice(package: dict) -> str:
    """The name, the licence and every licence file of a package, those of bundled code included."""
    title = f"{package['name']} {package['version']}"
    parts = [f"{'=' * 80}\n{title}\nLicence: {package['license'] or 'see below'}\n"]
    for path, text in licence_texts(package, title):
        parts.append(f"{'-' * 80}\n{path}\n\n{text}\n")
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
