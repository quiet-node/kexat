#!/usr/bin/env python3
"""Fail a change that removes or weakens gate evidence (ADR 0047 item 6, decision 7).

Usage: check_gate_evidence.py BASE HEAD

The change is the diff from the merge base of BASE and HEAD to HEAD. It fails when:

- a file under a `fuzz/`, `Fixtures/compat/`, `Vectors/` or `tests/` directory, at any
  depth and without regard to case, is deleted, shrinks, or changes type (for example to a
  symbolic link). Renames are off, so moving such a file counts as deleting it;
- something the base already has gains a marker that ignores or disables a test. In Rust,
  an existing `fn` or `mod` (matched by name within its file) gains the ignore attribute,
  `cfg(any())`, a `cfg_attr` that adds ignore, or should_panic, or an existing file gains an
  inner `cfg(any())`. In other source files (FILE_MARKERS below), a file the base already
  has gains the XCTest skip error in Swift, a skip method call, pytest skip marks, the
  unittest skip-if and skip-test helpers, or the JavaScript xit, xdescribe and xtest forms.
  In a `Cargo.toml` at any depth, an existing package gains `autotests` or `autobenches`
  set to false, the package's `[lib]` gains `test`, `doctest`, `harness` or `bench` set to
  false, or an existing `[[bin]]`, `[[test]]`, `[[bench]]` or `[[example]]` target (matched
  by name) gains one of those set to false;
- the tree holds fewer tests than the base: the totals of Rust test attributes, of Rust
  `cfg(test)` attributes, and of `func test...` methods in files under a directory whose
  name ends with `Tests`, each summed over every changed file. Unchanged files count the
  same on both sides, so a rename or a move nets to zero, while a net loss fails.

New files, new functions, new modules and new Cargo targets are additions, and ADR 0047
needs no approval to add tests or fuzz targets, so a marker in them does not fail: a new
cargo-fuzz target with `test = false`, a new bench with `harness = false`, or a new test
that expects a panic. Only source files (the extensions below) and `Cargo.toml` files are
scanned: Markdown and other prose may name a marker without disabling anything.

Adding corpus files, fixtures, vectors or tests never fails this check.

What this check cannot see, and leaves to the review panel's gate-weakening lens (ADR 0047
item 4): junk that keeps a gate file the same size, a commented-out or weakened assertion,
swapping which test is ignored (one added, one removed), a disabled test renamed in the same
change, a skip added beside a new test in an existing non-Rust file (this check fails it,
which is conservative), test functions in languages other than Rust and Swift, and any
marker spelled in a way the patterns below do not match.

ADR 0047 says this check fails the pull request "unless a maintainer approved it". The
maintainer-approval mechanism is not defined yet: it is owed with the agent-identity ticket
that switches the rulesets on. Inventing one here would create an unreviewed bypass of a
guard (AGENTS.md section 3 rule 3), so the check fails unconditionally on any finding, and
such a pull request cannot merge until that mechanism exists.

File contents are read as blobs by hash, never through `git diff`, so `.gitattributes`
cannot hide a change. A source file larger than the cap fails instead of being skipped.

Exit codes: 0 when nothing is removed or weakened, 1 when something is, 2 when the check
cannot decide (fail closed).
"""

import json
import re
import subprocess
import sys

try:
    import tomllib
except ModuleNotFoundError:
    print("::error::The gate-evidence check needs Python 3.11 or later for tomllib.")
    sys.exit(2)

GIT_TIMEOUT_SECONDS = 120
FILE_CAP_BYTES = 8 << 20
ABSENT_MODE = "000000"
REGULAR_MODES = ("100644", "100755")

# Directory sequences whose files are gate evidence, compared case-folded.
GATE_DIRS = (("fuzz",), ("fixtures", "compat"), ("vectors",), ("tests",))

# The patterns are built from parts so this file does not match them itself.
RUST_DISABLING = (
    ("Rust ignore attribute", re.compile(rb"#\s*\[\s*" + b"ign" + rb"ore\b")),
    ("cfg(any()) attribute", re.compile(rb"#\s*\[\s*" + b"cfg" + rb"\s*\(\s*any\s*\(\s*\)\s*\)\s*\]")),
    ("cfg_attr ignore", re.compile(b"cfg" + rb"_attr\s*\((?:[^()]|\([^()]*\))*\b" + b"ign" + rb"ore\b")),
    ("should_panic attribute", re.compile(rb"#\s*\[\s*" + b"should" + rb"_panic\b")),
)
RUST_INNER_CFG_OFF = re.compile(rb"#\s*!\s*\[\s*" + b"cfg" + rb"\s*\(\s*any\s*\(\s*\)\s*\)\s*\]")
# A fn or mod with the run of outer attributes before it, possibly empty. Inner attributes
# (#!) are not part of a run.
RUST_ITEM = re.compile(
    rb"((?:#\s*\[[^\]]{0,500}\]\s*)*)"
    rb"(?:\bpub(?:\s*\([^)]*\))?\s+)?(?:\b(?:const|async|unsafe|extern(?:\s+\"[^\"]*\")?)\s+)*"
    rb"\b(fn|mod)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
FILE_MARKERS = (
    ("Swift XCTest skip", re.compile(rb"\b" + b"XCT" + b"Skip")),
    ("skip call", re.compile(rb"\." + b"skip" + rb"\s*\(")),
    ("pytest skip mark", re.compile(b"pytest" + rb"\s*\.\s*mark\s*\.\s*" + b"skip")),
    ("unittest skip helper", re.compile(rb"\b" + b"skip" + rb"(?:If|Unless|Test)\b")),
    ("JavaScript disabled test", re.compile(rb"\bx" + rb"(?:it|describe|test)\s*\(")),
)
# Test counts compared as totals over the change (rename and move safe).
TEST_COUNTS = (
    ("Rust test attribute", re.compile(rb"#\s*\[\s*(?:[A-Za-z_][A-Za-z0-9_]*\s*::\s*)*" + b"test" + rb"\s*\]")),
    ("Rust cfg(test) attribute", re.compile(rb"#\s*\[\s*" + b"cfg" + rb"\s*\(\s*test\s*\)\s*\]")),
)
SWIFT_TEST_METHOD = ("Swift test method", re.compile(rb"\bfunc\s+" + b"test" + rb"\w*\s*\("))
CARGO_PACKAGE_SWITCHES = ("autotests", "autobenches")
CARGO_TARGET_SWITCHES = ("test", "doctest", "harness", "bench")
CARGO_TARGET_ARRAYS = ("bin", "test", "bench", "example")
SOURCE_EXTENSIONS = (".rs", ".swift", ".m", ".mm", ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".py", ".sh")


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


def git(*args):
    """Run git with literal pathspecs and return its standard output as bytes."""
    try:
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args], stdin=subprocess.DEVNULL, capture_output=True, timeout=GIT_TIMEOUT_SECONDS
        )
    except (OSError, subprocess.TimeoutExpired) as err:
        raise CheckError(f"git could not run: {err}") from err
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip()
        raise CheckError(f"git {args[0]} failed: {detail}")
    return result.stdout


def resolve_commit(rev):
    """Return the full hash of a commit, refusing anything git could read as an option."""
    if not rev or rev.startswith("-"):
        raise CheckError(f"not a commit: {json.dumps(rev)}")
    out = git("rev-parse", "--verify", "--quiet", "--end-of-options", rev + "^{commit}")
    return out.decode("ascii").strip()


def changed_entries(base, head):
    """Return (path, old mode, new mode, old blob, new blob) for each changed path."""
    out = git("diff", "--no-renames", "--no-abbrev", "--raw", "-z", base, head, "--")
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
        path = raw_path.decode("utf-8", "surrogateescape")
        entries.append((path, parts[0][1:], parts[1], parts[2], parts[3]))
    return entries


def blob_size(sha):
    return int(git("cat-file", "-s", sha).strip())


def under_gate_dir(path):
    """Say whether a path lies under a gate-evidence directory at any depth."""
    dirs = path.casefold().split("/")[:-1]
    return any(
        tuple(dirs[start:start + len(gate)]) == gate for start in range(len(dirs)) for gate in GATE_DIRS
    )


def evidence_problem(path, old_mode, new_mode, old_blob, new_blob):
    """Return why a change to a gate-evidence file removes or weakens it, or None."""
    if old_mode == ABSENT_MODE or not under_gate_dir(path):
        return None
    if new_mode == ABSENT_MODE:
        return f"{json.dumps(path)}: gate evidence deleted"
    if old_mode not in REGULAR_MODES or new_mode not in REGULAR_MODES:
        if old_mode != new_mode:
            return f"{json.dumps(path)}: gate evidence changed type ({old_mode} to {new_mode})"
        if old_mode == "160000":
            return f"{json.dumps(path)}: gate evidence is a submodule whose change cannot be measured"
    old_size, new_size = blob_size(old_blob), blob_size(new_blob)
    if new_size < old_size:
        return f"{json.dumps(path)}: gate evidence shrinks from {old_size} to {new_size} bytes"
    return None


def in_tests_named_dir(folded_path):
    """Say whether a case-folded path lies under a directory whose name ends with "tests"."""
    return any(part.endswith("tests") for part in folded_path.split("/")[:-1])


def read_side(mode, blob):
    """Return a side's blob bytes, empty when it is absent or not a regular file."""
    return git("cat-file", "blob", blob) if mode in REGULAR_MODES else b""


def rust_items(text):
    """Return {(kind, name): attribute text} for each fn and mod, with its outer attributes."""
    items = {}
    for match in RUST_ITEM.finditer(text):
        key = (match.group(2), match.group(3))
        items[key] = items.get(key, b"") + match.group(1)
    return items


def rust_problems(path, old, new):
    """List disabling markers added to a fn, mod or file the base already has."""
    problems = []
    old_items, new_items = rust_items(old), rust_items(new)
    for key, attributes in new_items.items():
        if key not in old_items:
            continue
        for name, pattern in RUST_DISABLING:
            if len(pattern.findall(attributes)) > len(pattern.findall(old_items[key])):
                problems.append(
                    f"{json.dumps(path)}: the existing {key[0].decode()} {key[1].decode()} gains a {name}"
                )
    if len(RUST_INNER_CFG_OFF.findall(new)) > len(RUST_INNER_CFG_OFF.findall(old)):
        problems.append(f"{json.dumps(path)}: the existing file gains an inner cfg(any()) attribute")
    return problems


def file_marker_problems(path, old, new):
    """List disabling markers a non-Rust source file the base already has gains."""
    problems = []
    for name, pattern in FILE_MARKERS:
        count = len(pattern.findall(new)) - len(pattern.findall(old))
        if count > 0:
            problems.append(f"{json.dumps(path)}: adds {count} {name} marker(s), which skip or disable a test")
    return problems


def load_manifest(data):
    try:
        return tomllib.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError, RecursionError) as err:
        raise CheckError(f"a Cargo.toml could not be parsed: {err}") from err


def newly_false(old, new, keys):
    """Return the keys that NEW sets to false and OLD did not."""
    if not isinstance(old, dict) or not isinstance(new, dict):
        return []
    return [key for key in keys if new.get(key) is False and old.get(key) is not False]


def by_name(targets):
    return {target.get("name"): target for target in targets if isinstance(target, dict)} if isinstance(targets, list) else {}


def cargo_problems(path, old, new):
    """List test switches set to false on a package or target the base already has."""
    old_doc, new_doc = load_manifest(old), load_manifest(new)
    problems = []
    old_package, new_package = old_doc.get("package"), new_doc.get("package")
    for key in newly_false(old_package, new_package, CARGO_PACKAGE_SWITCHES):
        problems.append(f"{json.dumps(path)}: the existing package sets {key} = false")
    # The library target exists whenever the package did, even without a [lib] table.
    if isinstance(old_package, dict):
        old_lib = old_doc.get("lib") if isinstance(old_doc.get("lib"), dict) else {}
        for key in newly_false(old_lib, new_doc.get("lib"), CARGO_TARGET_SWITCHES):
            problems.append(f"{json.dumps(path)}: the existing library target sets {key} = false")
    for array in CARGO_TARGET_ARRAYS:
        old_targets, new_targets = by_name(old_doc.get(array)), by_name(new_doc.get(array))
        for name, target in new_targets.items():
            if name in old_targets:
                for key in newly_false(old_targets[name], target, CARGO_TARGET_SWITCHES):
                    problems.append(f"{json.dumps(path)}: the existing [[{array}]] {json.dumps(name)} sets {key} = false")
    return problems


def marker_problems(path, old_mode, new_mode, old_blob, new_blob, totals):
    """Return the markers one file gains on existing items, and add its test counts to TOTALS."""
    folded = path.casefold()
    is_source = folded.endswith(SOURCE_EXTENSIONS)
    is_manifest = folded.rsplit("/", 1)[-1] == "cargo.toml"
    counts = list(TEST_COUNTS) if folded.endswith(".rs") else []
    if in_tests_named_dir(folded):
        counts.append(SWIFT_TEST_METHOD)
    if not (is_source or is_manifest or counts):
        return []
    for mode, blob in ((old_mode, old_blob), (new_mode, new_blob)):
        if mode in REGULAR_MODES and blob_size(blob) > FILE_CAP_BYTES:
            return [f"{json.dumps(path)}: larger than {FILE_CAP_BYTES} bytes, so it cannot be checked"]
    old, new = read_side(old_mode, old_blob), read_side(new_mode, new_blob)
    for name, pattern in counts:
        totals[name] = totals.get(name, 0) + len(pattern.findall(new)) - len(pattern.findall(old))
    if old_mode not in REGULAR_MODES or new_mode not in REGULAR_MODES:
        return []
    if is_manifest:
        return cargo_problems(path, old, new)
    if folded.endswith(".rs"):
        return rust_problems(path, old, new)
    if is_source:
        return file_marker_problems(path, old, new)
    return []


def main(argv):
    if len(argv) != 3:
        print("::error::usage: check_gate_evidence.py BASE HEAD")
        return 2
    problems = []
    try:
        base = resolve_commit(argv[1])
        head = resolve_commit(argv[2])
        merge_base = git("merge-base", base, head).decode("ascii").strip()
        totals = {}
        for entry in changed_entries(merge_base, head):
            problem = evidence_problem(*entry)
            if problem:
                problems.append(problem)
            problems += marker_problems(*entry, totals)
        for name, delta in totals.items():
            if delta < 0:
                problems.append(f"the change removes {-delta} {name}(s) across the tree")
    except (CheckError, ValueError) as err:
        print(f"::error::The gate-evidence check could not decide: {err}")
        return 2
    if not problems:
        print("Gate-evidence check passed.")
        return 0
    for problem in problems:
        print(f"::error::{problem}")
    print(
        "::error::Removing or weakening gate evidence needs maintainer approval (ADR 0047 item 6). "
        "The maintainer-approval mechanism is not defined yet; it is owed with the agent-identity "
        "ticket. Until it exists this check fails unconditionally, and this pull request cannot merge."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
