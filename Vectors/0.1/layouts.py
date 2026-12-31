"""Build the byte layouts of release 0.1 from the ADR texts and write or check their test vectors.

Usage: python3 -B layouts.py write | check

`write` makes every JSON and text file of this folder again. `check` makes them in memory, runs every refusal and
compares each byte with the files; it exits 1 when a file differs, is missing or has no layout. Python standard library
only.
"""

import sys
from pathlib import Path

import encoding_rules
import key_schedule
import key_file
import anchor
import totp
import value_seal
import version_payload
import current_file
import policy_digest
import log_entry
import import_set
import update_manifest
import archive
import backup
import restore
import backup_manifest
from codec import Document
from plain_text import prove_guards

FOLDER = Path(__file__).resolve().parent
MODULES = (
    encoding_rules,
    key_schedule,
    key_file,
    anchor,
    totp,
    value_seal,
    version_payload,
    current_file,
    policy_digest,
    log_entry,
    import_set,
    update_manifest,
    archive,
    backup,
    restore,
    backup_manifest,
)


def documents() -> list[Document]:
    """Return every vector file, each made and proved by its module."""
    return [document for module in MODULES for document in module.documents()]


def files() -> dict[str, bytes]:
    """Return the content of every file by its name, after the guards of the text form are proved."""
    prove_guards()
    return {name: content for document in documents() for name, content in document.files().items()}


def differences() -> list[str]:
    """Return one line for each file of the folder that does not hold exactly what the program makes."""
    made = files()
    stored = {path.name: path.read_bytes() for form in ("*.json", "*.txt") for path in FOLDER.glob(form)}
    return [
        f"{name}: {'missing' if name not in stored else 'no layout' if name not in made else 'differs'}"
        for name in sorted(made.keys() | stored.keys())
        if made.get(name) != stored.get(name)
    ]


def main(arguments: list[str]) -> int:
    """Run one command and return the exit code."""
    if arguments == ["write"]:
        for name, content in files().items():
            (FOLDER / name).write_bytes(content)
        return 0
    if arguments == ["check"]:
        problems = differences()
        print("\n".join(problems) or "Every vector file matches.")
        return 1 if problems else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
