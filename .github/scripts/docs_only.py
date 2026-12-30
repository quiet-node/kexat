"""Say whether a change and its merged result hold only documents, so that the macOS leg of the Rust checks may be left out.

Usage: docs_only.py BASE HEAD, both full commit hashes. Prints "docs_only=true" or "docs_only=false", as a line for GITHUB_OUTPUT, and exits 0. Whatever cannot be read or is not expected gives false, so the leg runs.
"""

import re
import subprocess
import sys

# The documents, besides the Markdown files under docs/. Nothing that the Rust build or a Rust test reads belongs here.
ROOT_DOCUMENTS = frozenset({b"README.md", b"CONTRIBUTING.md", b"SECURITY.md"})
# The modes of a side of a change that a document may have: absent, or a plain file. A link, an executable or a submodule is not one.
PLAIN_MODES = frozenset({b"000000", b"100644"})
COMMIT = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")
# Plain ASCII and a bounded length, so that a name which a Mac cannot check out is never a document. docs/format/ is to hold test vectors (ADR 0016 rule 14); its name is matched in any case, as a Mac folds it.
DOCUMENT = re.compile(rb"docs/(?!(?i:format)/)[A-Za-z0-9._/-]{1,200}\.md")


def is_document(path: bytes) -> bool:
    """Return whether a path of the repository is on the list of documents."""
    return path in ROOT_DOCUMENTS or DOCUMENT.fullmatch(path) is not None


def docs_only(diff: bytes) -> bool:
    """Return whether every entry of a `git diff --raw -z --no-renames` output is a plain document; an empty diff is not one."""
    fields = diff.split(b"\0")
    if fields.pop() != b"" or not fields or len(fields) % 2:
        return False
    for meta, path in zip(fields[::2], fields[1::2]):
        parts = meta.split()
        if len(parts) != 5 or parts[0][1:] not in PLAIN_MODES or parts[1] not in PLAIN_MODES or not is_document(path):
            return False
    return True


def _git(*args: str) -> bytes:
    """Run git in the current repository and return what it prints."""
    return subprocess.run(["git", *args], capture_output=True, check=True, timeout=120).stdout


def changed_only_documents(base: str, head: str) -> bool:
    """Return whether what head changed since it left base, and what merging head changes in base, are only documents; false when git cannot say or the two conflict."""
    if not (COMMIT.fullmatch(base) and COMMIT.fullmatch(head)):
        return False
    try:
        # The merge can touch other paths than the change does: it follows a rename that the base made.
        merged = _git("merge-tree", "--write-tree", "--no-messages", base, head).decode("ascii").strip()
        # Without renames, both paths of a rename are judged. Submodules count whatever the settings of the repository say.
        return all(docs_only(_git("diff", "--raw", "-z", "--no-renames", "--ignore-submodules=none", *commits, "--")) for commits in ((f"{base}...{head}",), (base, merged)))
    except (OSError, UnicodeError, subprocess.SubprocessError):
        return False


def main(argv: list[str]) -> int:
    """Print the answer for the two commits named on the command line."""
    answer = len(argv) == 3 and changed_only_documents(argv[1], argv[2])
    print(f"docs_only={'true' if answer else 'false'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
