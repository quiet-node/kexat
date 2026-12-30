#!/usr/bin/env python3
"""Fail a change that touches a harness path together with any other path.

Usage: harness_paths.py BASE HEAD

The change is the diff from the merge base of BASE and HEAD to HEAD, the range a pull
request shows. The harness paths are those of ADR 0047 item 7 and AGENTS.md section 12,
plus alternate names counted as harness so the check fails closed: a harness directory
named without its slash, `.clippy.toml`, `rust-toolchain`, `.deny.toml`, and a CODEOWNERS
file at the root or under `docs/`. Any symbolic link counts as a harness change, because a link can point a
harmless name at a harness file. Names are compared without regard to case, so `agents.md`
and `.GitHub/x` are harness paths.

A changed `Cargo.toml`, at any depth, is split by meaning: its `[lints]`, `[profile.*]` and
`[workspace.lints]` tables are harness settings and the rest of the file is not. A change to
a `Cargo.toml` that alters no parsed setting at all, such as a comment, cannot be attributed
and counts as a harness change, so the check fails closed. The one exception is a new package
that takes on the lint levels of the workspace with `[lints]` and `workspace = true`: it sets no
level (ADR 0047, amendment of 2026-12-30 on new packages).

ADR 0047 item 7 allows two sets of paths to travel with a harness change: (i) an ADR pull
request with its dependents, and (ii) a dependency admission with `Cargo.toml` and
`Cargo.lock`. Neither set may carry any other harness path.

Exit codes: 0 when the change is harness only, has no harness path, or is one of the
allowed sets; 1 when it mixes a harness path with another path; 2 when the check cannot
decide (fail closed).

The workflow runs this file as the pull request's base commit has it, so a pull request
cannot change the check it is judged by (ADR 0047 item 7).
"""

import json
import os
import re
import subprocess
import sys

try:
    import tomllib
except ModuleNotFoundError:
    print(
        "::error::The harness-path check could not run: it needs Python 3.11 or later "
        f"for tomllib, and this is Python {sys.version.split()[0]}."
    )
    sys.exit(2)

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

GIT_TIMEOUT_SECONDS = 120
MANIFEST_CAP_BYTES = 1 << 20
ABSENT_MODE = "000000"
SYMLINK_MODE = "120000"

ADR_0047 = "docs/adr/0047-engineering-process-and-harness.md"
HARNESS_DIRS = (".github/", ".claude/", ".cargo/", "scripts/", "supply-chain/")
HARNESS_FILES = frozenset(
    {
        ".github",
        ".claude",
        ".cargo",
        "scripts",
        "supply-chain",
        "AGENTS.md",
        "CODEOWNERS",
        "docs/CODEOWNERS",
        "deny.toml",
        ".deny.toml",
        "third_party/ALLOWLIST.md",
        "rust-toolchain.toml",
        "rust-toolchain",
        "clippy.toml",
        ".clippy.toml",
        ADR_0047,
    }
)
FOLDED_DIRS = tuple(name.casefold() for name in HARNESS_DIRS)
FOLDED_FILES = frozenset(name.casefold() for name in HARNESS_FILES)
# A renamed copy of ADR 0047 stays a harness path.
FOLDED_ADR_0047_PREFIX = "docs/adr/0047-"

MANIFEST = "Cargo.toml"
LOCKFILE = "Cargo.lock"

# Allowed co-travel (i), ADR 0047 item 7: an ADR pull request may carry its dependents
# under AGENTS.md section 5 step 5. Matching is exact, never case-folded, so the
# exception is never wider than the names the ADR lists.
ADR_FILE = re.compile(r"docs/adr/[0-9]{4}-[a-z0-9-]+\.md")
ADR_HARNESS = frozenset({"AGENTS.md", ADR_0047})
ADR_DEPENDENTS = frozenset(
    {
        "docs/adr/README.md",
        "docs/product/PRD.md",
        "docs/architecture/SYSTEM_ARCHITECTURE.md",
        "docs/security/SECURITY_ARCHITECTURE.md",
        "docs/security/THREAT_MODEL.md",
        "docs/architecture/RISK_REGISTER.md",
        "docs/architecture/IMPLEMENTATION_PLAN.md",
    }
)

# Allowed co-travel (ii), ADR 0047 item 7: a dependency admission may carry Cargo.toml and
# Cargo.lock with the allowlist files (deny.toml, supply-chain/, third_party/ALLOWLIST.md).
ALLOWLIST_FILES = frozenset({"deny.toml", "third_party/ALLOWLIST.md"})
ALLOWLIST_DIR = "supply-chain/"

# Kinds of classified items. Only plain paths may take part in an allowed set.
PATH = "path"
SYMLINK = "symbolic link"
MANIFEST_HARNESS = "[lints], [profile.*] or [workspace.lints]"
MANIFEST_REST = "outside [lints], [profile.*] and [workspace.lints]"
NEW_PACKAGE = "new package that takes on the workspace lints"

# The only spelling that a new package may take on the lints of the workspace with.
WORKSPACE_LINTS = re.compile(r"^\[lints\]\nworkspace = true$", re.MULTILINE)


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def git(*args):
    """Run git with literal pathspecs and return its standard output as bytes."""
    try:
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args],
            stdin=subprocess.DEVNULL, capture_output=True,
            timeout=GIT_TIMEOUT_SECONDS,
        )
    except (OSError, subprocess.TimeoutExpired) as err:
        raise CheckError(f"git could not run: {err}") from err
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip()
        raise CheckError(f"git {args[0]} failed: {quoted(detail)}")
    return result.stdout


def resolve_commit(rev):
    """Return the full hash of a commit, refusing anything git could read as an option."""
    if not rev or rev.startswith("-"):
        raise CheckError(f"not a commit: {json.dumps(rev)}")
    out = git("rev-parse", "--verify", "--quiet", "--end-of-options", rev + "^{commit}")
    return out.decode("ascii").strip()


def changed_entries(base, head):
    """Return (path, old mode, new mode, old blob, new blob) for each changed path.

    Renames are off, so a rename lists both names. Paths that are not UTF-8 keep their
    bytes as surrogate escapes, so they are still classified.
    """
    out = git("diff", "--no-renames", "--ignore-submodules=none", "--no-abbrev", "--raw", "-z", base, head, "--")
    fields = out.split(b"\0")
    if fields and fields[-1] == b"":
        fields.pop()
    if len(fields) % 2:
        raise CheckError("unexpected output from git diff")
    entries = []
    for meta, raw_path in zip(fields[0::2], fields[1::2]):
        try:
            parts = meta.decode("ascii").split(" ")
        except UnicodeDecodeError as err:
            raise CheckError("unexpected output from git diff") from err
        if len(parts) != 5 or not parts[0].startswith(":"):
            raise CheckError("unexpected output from git diff")
        old_mode, new_mode, old_blob, new_blob = parts[0][1:], parts[1], parts[2], parts[3]
        path = raw_path.decode("utf-8", "surrogateescape")
        entries.append((path, old_mode, new_mode, old_blob, new_blob))
    return entries


def load_manifest(mode, blob):
    """Parse one side of a changed Cargo.toml, or return an empty table when it is absent."""
    if mode == ABSENT_MODE:
        return {}
    size = int(git("cat-file", "-s", blob).strip())
    if size > MANIFEST_CAP_BYTES:
        raise CheckError(f"a Cargo.toml is larger than {MANIFEST_CAP_BYTES} bytes")
    try:
        return tomllib.loads(git("cat-file", "blob", blob).decode("utf-8"))
    except (ValueError, RecursionError) as err:
        raise CheckError(f"a Cargo.toml could not be parsed: {err}") from err


def split_manifest(doc):
    """Split a parsed Cargo.toml into its harness tables and everything else."""
    harness = {"lints": doc.get("lints"), "profile": doc.get("profile"), "workspace.lints": None}
    rest = {key: value for key, value in doc.items() if key not in ("lints", "profile")}
    if "workspace" in doc:
        workspace = doc["workspace"]
        # Cargo also reads a list by position, so lints can be set without the `lints` key.
        if not isinstance(workspace, dict):
            raise CheckError("a Cargo.toml has a workspace key that is not a table")
        harness["workspace.lints"] = workspace.get("lints")
        rest["workspace"] = {key: value for key, value in workspace.items() if key != "lints"}
    return harness, rest


def canonical(value):
    """Return a text form that is equal only for values of the same type and content.

    Python compares `1` and `true` as equal. A date or time is tagged with null, which TOML
    cannot write, so no string or list reads the same.
    """
    try:
        return json.dumps(value, sort_keys=True, default=lambda other: [None, repr(other)])
    except (ValueError, RecursionError) as err:
        raise CheckError(f"a Cargo.toml could not be compared: {err}") from err


def manifest_parts(old_mode, new_mode, old_blob, new_blob):
    """Say whether a changed Cargo.toml changes harness tables, other settings, or both."""
    old_harness, old_rest = split_manifest(load_manifest(old_mode, old_blob))
    new_harness, new_rest = split_manifest(load_manifest(new_mode, new_blob))
    harness = canonical(old_harness) != canonical(new_harness)
    rest = canonical(old_rest) != canonical(new_rest)
    if not harness and not rest:
        harness = True
    return harness, rest


def is_new_package(path, old_mode, new_mode, new_blob):
    """Say whether a Cargo.toml is the new manifest of a package that sets no lint level and no profile.

    It is not the manifest at the root, it has no `[profile]` and no `[workspace]` table, and its
    lint table is exactly WORKSPACE_LINTS.
    """
    if old_mode != ABSENT_MODE or path == MANIFEST:
        return False
    doc = load_manifest(new_mode, new_blob)
    if "package" not in doc or "profile" in doc or "workspace" in doc:
        return False
    if canonical(doc.get("lints")) != canonical({"workspace": True}):
        return False
    # Changing the value in the one spelling changes the table only if the table is written that way.
    # The same lines inside a text value do not count.
    text = git("cat-file", "blob", new_blob).decode("utf-8")
    changed = tomllib.loads(WORKSPACE_LINTS.sub("[lints]\nworkspace = false", text))
    return canonical(changed.get("lints")) == canonical({"workspace": False})


def basename(path):
    return path.rsplit("/", 1)[-1]


def is_harness(path):
    """Say whether a path is a harness path, without regard to case."""
    name = path.casefold()
    return (
        name in FOLDED_FILES
        or name.startswith(FOLDED_DIRS)
        or name.startswith(FOLDED_ADR_0047_PREFIX)
        or (basename(name) == MANIFEST.casefold() and basename(path) != MANIFEST)
    )


def classify(base, head):
    """Split the changed paths into harness items and other items, each (path, kind)."""
    harness, other = [], []
    entries = changed_entries(base, head)
    # A deleted manifest can be the old name of a new one, so beside it no package counts as new.
    may_be_new = not any(basename(path) == MANIFEST and new_mode == ABSENT_MODE for path, _, new_mode, _, _ in entries)
    for path, old_mode, new_mode, old_blob, new_blob in entries:
        if SYMLINK_MODE in (old_mode, new_mode):
            harness.append((path, SYMLINK))
        elif is_harness(path):
            # The directory rule comes first: a Cargo.toml inside a harness directory is a
            # harness file as a whole, not split by table.
            harness.append((path, PATH))
        elif basename(path) == MANIFEST and may_be_new and is_new_package(path, old_mode, new_mode, new_blob):
            other.append((path, NEW_PACKAGE))
        elif basename(path) == MANIFEST:
            lints_or_profile, rest = manifest_parts(old_mode, new_mode, old_blob, new_blob)
            if lints_or_profile:
                harness.append((path, MANIFEST_HARNESS))
            if rest:
                other.append((path, MANIFEST_REST))
        else:
            other.append((path, PATH))
    return harness, other


def is_adr_set(harness, other):
    """Allowed co-travel (i): an ADR file changes, and every path is AGENTS.md, an ADR file or a dependent."""
    items = harness + other
    return (
        all(kind == PATH and path in ADR_HARNESS for path, kind in harness)
        and all(kind == PATH and (ADR_FILE.fullmatch(path) or path in ADR_DEPENDENTS) for path, kind in other)
        and any(kind == PATH and ADR_FILE.fullmatch(path) for path, kind in items)
    )


def is_dependency_set(harness, other):
    """Allowed co-travel (ii): only allowlist files on the harness side, only Cargo.toml and Cargo.lock beside them."""
    return all(
        kind == PATH and (path in ALLOWLIST_FILES or path.startswith(ALLOWLIST_DIR)) for path, kind in harness
    ) and all(
        (kind == MANIFEST_REST and basename(path) == MANIFEST) or (kind == PATH and basename(path) == LOCKFILE)
        for path, kind in other
    )


def main(argv):
    if len(argv) != 3:
        print("::error::usage: harness_paths.py BASE HEAD")
        return 2
    try:
        base = resolve_commit(argv[1])
        head = resolve_commit(argv[2])
        merge_base = git("merge-base", base, head).decode("ascii").strip()
        harness, other = classify(merge_base, head)
    except CheckError as err:
        print(f"::error::The harness-path check could not decide: {err}")
        return 2
    print(f"Changes from the merge base {merge_base} to {head}:")
    for path, kind in harness:
        print(f"  harness: {quoted(path)} ({kind})")
    for path, kind in other:
        print(f"  other:   {quoted(path)} ({kind})")
    if not harness or not other:
        print("Harness-path check passed.")
        return 0
    if is_adr_set(harness, other):
        print("Harness-path check passed: an ADR pull request with its dependents (ADR 0047 item 7 (i)).")
        return 0
    if is_dependency_set(harness, other):
        print("Harness-path check passed: a dependency admission (ADR 0047 item 7 (ii)).")
        return 0
    print(
        "::error::This change touches a harness path and another path. A pull request that "
        "changes a harness path changes nothing else, except the two sets ADR 0047 item 7 allows."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
