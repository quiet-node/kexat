"""Build the byte layouts of release 0.1 from the ADR texts and write or check their test vectors.

Usage: python3 -B layouts.py write | check

`write` makes every JSON file of this folder again. `check` makes them in memory, runs every refusal and compares each
byte with the files; it exits 1 when a file differs, is missing or has no layout. Python standard library only.
"""

import sys
from pathlib import Path

import encoding_rules
import key_schedule
import key_file
import anchor
import totp
from codec import Document

FOLDER = Path(__file__).resolve().parent
MODULES = (
    encoding_rules,
    key_schedule,
    key_file,
    anchor,
    totp,
)


def documents() -> list[Document]:
    """Return every vector file, each made and proved by its module."""
    return [document for module in MODULES for document in module.documents()]


def differences() -> list[str]:
    """Return one line for each file of the folder that does not hold exactly what the program makes."""
    made = {f"{document.name}.json": document.text().encode() for document in documents()}
    stored = {path.name: path.read_bytes() for path in FOLDER.glob("*.json")}
    return [
        f"{name}: {'missing' if name not in stored else 'no layout' if name not in made else 'differs'}"
        for name in sorted(made.keys() | stored.keys())
        if made.get(name) != stored.get(name)
    ]


def main(arguments: list[str]) -> int:
    """Run one command and return the exit code."""
    if arguments == ["write"]:
        for document in documents():
            (FOLDER / f"{document.name}.json").write_bytes(document.text().encode())
        return 0
    if arguments == ["check"]:
        problems = differences()
        print("\n".join(problems) or "Every vector file matches.")
        return 1 if problems else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
