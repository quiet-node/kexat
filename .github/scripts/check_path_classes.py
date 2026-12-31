#!/usr/bin/env python3
"""Validate the path-to-class table, CODEOWNERS and the reviewer allowlist.

Usage:
    check_path_classes.py [--root DIR]
    check_path_classes.py [--root DIR] classify --paths-from FILE [-z]

Validate mode (no command) checks that the three files under .github/ parse,
that every table pattern decides the class or approval of some path, that the
table meets the floor set by ADR 0047 and AGENTS.md section 8, and that
CODEOWNERS gates exactly the paths the table sends to maintainer approval
(ADR 0047 item 6).

Classify mode runs the same checks, then reads repository-relative paths from
FILE, one per line, or NUL-separated with -z (for example from
"git diff --name-only -z"). For each path it prints one line

    CLASS<TAB>APPROVAL<TAB>PATH

where CLASS is S0 to S3 and APPROVAL is "maintainer" or "-", then a final
line "HIGHEST<TAB>CLASS<TAB>APPROVAL" with the highest class and
"maintainer" if any path needs it. A path the table does not cover is S3
maintainer. FILE is capped at MAX_PATHS_BYTES in total and each path at
MAX_LINE_CHARS; it must name at least one path, and every path must be
printable ASCII. A path with any other character, a non-ASCII name
included, fails closed and needs maintainers.
On any error nothing is printed to standard output, the errors go to
standard error, and the exit status is non-zero, so a caller fails closed.

Exit status: 0 when every check passes, 1 on any error, 2 on a usage error.

Tests, from the repository root:
    python3 -I -B -m unittest discover -s .github/scripts -p 'test_*.py'

The files are hostile input: each read is capped in size and line length,
must be printable ASCII, and is parsed by a fixed grammar. No file content is
executed, evaluated or used to build a regular expression. Python standard
library only (AGENTS.md section 3 rule 5).
"""

import argparse
import itertools
import os
import re
import stat
import sys
from dataclasses import dataclass
from pathlib import Path

TABLE_PATH = Path(".github/path-classes.txt")
CODEOWNERS_PATH = Path(".github/CODEOWNERS")
ALLOWLIST_PATH = Path(".github/review-allowlist.txt")

OWNER = "@quiet-node"
MAX_FILE_BYTES = 64 * 1024
MAX_PATHS_BYTES = 4 * 1024 * 1024
MAX_LINE_CHARS = 200
MAX_RULES = 300
MAX_UNANCHORED = 4
MAX_REPORTED = 50

CLASSES = {"S0": 0, "S1": 1, "S2": 2, "S3": 3}
APPROVAL = {"maintainer": True, "-": False}
S3 = 3

# Fixed patterns; none is built from file content.
LITERAL = re.compile(r"[A-Za-z0-9._-]+")
LOGIN = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}")

# Probe segments start with "~", which no pattern may contain, so a probe never
# collides with a pattern segment.
PROBE = "~probe"

# Minimum class and required approval per path. Rows come from ADR 0047
# (items 2, 6 and 7), AGENTS.md section 8 and the classes the table already
# sets. A test holds each row equal to the table, so a raised class raises its
# row in the same change. This floor is what makes "lowering a class needs an
# ADR" checkable: lowering a path below its row fails here, so the row must
# change too, and this script is a harness path run from the base commit.
FLOOR = (
    # Harness paths (ADR 0047 item 7, AGENTS.md section 12) and manifests, which are none but need a maintainer row too.
    ("AGENTS.md", 2, True),
    (".claude/settings.json", 2, True),
    (".github/CODEOWNERS", 2, True),
    (".github/path-classes.txt", 2, True),
    (".github/review-allowlist.txt", 2, True),
    (".github/scripts/check_path_classes.py", 2, True),
    (".github/workflows/ci.yml", S3, True),
    (".cargo/config.toml", 2, True),
    ("scripts/build", S3, True),
    ("deny.toml", 2, True),
    ("supply-chain/audits.toml", 2, True),
    ("third_party/ALLOWLIST.md", 2, True),
    ("rust-toolchain.toml", 2, True),
    ("clippy.toml", 2, True),
    ("Cargo.toml", 2, True),
    ("crates/kexat-wire/Cargo.toml", 3, True),
    ("docs/adr/0047-engineering-process-and-harness.md", S3, True),
    # Files that define or evidence a gate (ADR 0047 item 6).
    ("docs/product/PRD.md", 0, True),
    ("docs/architecture/IMPLEMENTATION_PLAN.md", 0, True),
    ("docs/security/THREAT_MODEL.md", 0, True),
    ("docs/spikes/report.md", 0, True),
    # Spike code and reports (ADR 0047, amendment of 2026-12-14).
    ("experiments/F1-SP-14/README.md", 2, True),
    ("experiments/F1-SP-14/main.swift", 2, True),
    ("experiments/CLEANUP.md", 2, True),
    # Spikes that are S3 (ADR 0047).
    ("experiments/F2-S-5/README.md", S3, True),
    ("experiments/F5-SP-6/README.md", S3, True),
    ("experiments/F5-SP-1/README.md", S3, True),
    ("experiments/QA-S-1/README.md", S3, True),
    ("experiments/SA-S-12/README.md", S3, True),
    ("experiments/F2-S-6/README.md", S3, True),
    ("Vectors/statement/format1.json", S3, True),
    ("vendor/zeroize/src/lib.rs", 2, True),
    ("third_party/age/main.go", 2, True),
    # Reading records that may touch cryptography (ADR 0047, amendment of 2026-12-20).
    ("third_party/build-helpers/cc-1.15.0.md", S3, True),
    ("third_party/crypto-crates/AUDIT.md", S3, True),
    ("third_party/sqlcipher/AUDIT.md", S3, True),
    # Derived S3 (ADR 0047 item 2, AGENTS.md section 8).
    ("Packaging/scripts/postinstall", S3, True),
    ("app/Kexat/Kexat.entitlements", S3, True),
    ("app/DeviceKeysSecureEnclave/Keys.swift", S3, True),
    ("app/Kexat.xcodeproj/project.pbxproj", S3, True),
    ("spikes/example/example.entitlements", S3, True),
    ("experiments/F1-SP-16/peer.entitlements", S3, True),
    ("experiments/F1-SP-16/Peer.xcodeproj/project.pbxproj", S3, True),
    ("experiments/F1-SP-16/Signing.xcconfig", S3, True),
    ("extension/manifest.json", S3, True),
    ("scripts/sign", S3, True),
    ("crates/kexat-crypto/src/lib.rs", S3, True),
    ("crates/kexat-statement/src/lib.rs", S3, True),
    ("crates/kexat-backup/src/lib.rs", S3, True),
    ("crates/kexat-egress/src/lib.rs", S3, True),
    ("crates/kexat-courier/src/lib.rs", S3, True),
    ("crates/kexat-policy/src/lib.rs", S3, True),
    ("crates/kexat-ipc-server/src/lib.rs", S3, True),
    ("crates/kexat-sys/src/lib.rs", S3, True),
    ("crates/kexat-core/src/lib.rs", S3, True),
    ("crates/kexat-store/src/lib.rs", S3, True),  # keys SQLCipher, holds the slot D wrap
    # Raised to S3 where the plan leaves the contents open (PD-57).
    ("crates/kexat-types/src/lib.rs", S3, True),
    ("crates/kexat-parsers/src/lib.rs", S3, True),
    ("crates/kexat-ssh-rules/src/lib.rs", S3, True),
    ("crates/kexat-import/src/lib.rs", S3, True),
    ("crates/kexat-bridge/src/lib.rs", S3, True),
    ("crates/kexat-ipc-client/src/lib.rs", S3, True),
    # Every ADR decides S3 subjects (key hierarchy, wraps, approval statement),
    # so docs/adr/ is S3 as a whole; no per-file list can miss a new ADR.
    ("docs/adr/README.md", S3, True),
    ("docs/adr/0001-example.md", S3, True),
    # These two documents define cryptographic constructions.
    ("docs/architecture/SYSTEM_ARCHITECTURE.md", S3, True),
    ("docs/security/SECURITY_ARCHITECTURE.md", S3, True),
    ("docs/format/labels.md", S3, True),
    ("docs/runbooks/release.md", S3, True),
    # Derived at least S2 (AGENTS.md section 8: parsers, socket code, logging;
    # guard-carrying code).
    ("crates/kexat-wire/src/lib.rs", 3, True),
    ("crates/kexat-log/src/lib.rs", 2, False),
    ("crates/kexat-ipc/src/lib.rs", 2, False),
    ("crates/kexat-mcp/src/lib.rs", 2, False),
    ("extension/content/fill.js", 2, False),
    # Fail closed: an unplanned crate or top-level path stays S3.
    ("crates/kexat-unplanned/src/lib.rs", S3, True),
    ("unplanned/file", S3, True),
    # Single files with a class of their own and no approval mark.
    (".gitignore", 1, False),
    ("Cargo.lock", 2, False),
)

# A row of FLOOR holds one path. A folder or a file name is held by the table
# rule itself: a rule must name the folder or a parent of it, or name that file
# name as written, at least at this class. A path takes the highest class of all
# rules that match it, so no other rule can then lower any part of it. The
# fail-closed default does not count: a narrower rule could lower it unseen.
FOLDER_FLOOR = (
    (".github/workflows", S3, True),
    ("scripts", S3, True),
    ("docs/adr", S3, True),
    ("docs/format", S3, True),
    ("docs/runbooks", S3, True),
    ("crates/kexat-types", S3, True),
    ("crates/kexat-statement", S3, True),
    ("crates/kexat-policy", S3, True),
    ("crates/kexat-parsers", S3, True),
    ("crates/kexat-ssh-rules", S3, True),
    ("crates/kexat-crypto", S3, True),
    ("crates/kexat-import", S3, True),
    ("crates/kexat-sys", S3, True),
    ("crates/kexat-store", S3, True),
    ("crates/kexat-backup", S3, True),
    ("crates/kexat-egress", S3, True),
    ("crates/kexat-courier", S3, True),
    ("crates/kexat-bridge", S3, True),
    ("crates/kexat-ipc-server", S3, True),
    ("crates/kexat-ipc-client", S3, True),
    ("crates/kexat-core", S3, True),
    ("crates/kexatd", S3, True),
    ("crates/kexat", S3, True),
    ("crates/kexat-uninstall", S3, True),
    ("crates/kexat-files", S3, True),
    ("app", S3, True),
    ("Packaging", S3, True),
    ("Vectors", S3, True),
    ("third_party/build-helpers", S3, True),
    ("third_party/crypto-crates", S3, True),
    ("third_party/sqlcipher", S3, True),
    ("experiments/F2-S-5", S3, True),
    ("experiments/F5-SP-6", S3, True),
    ("experiments/F5-SP-1", S3, True),
    ("experiments/QA-S-1", S3, True),
    ("experiments/SA-S-12", S3, True),
    ("experiments/F2-S-6", S3, True),
    (".claude", 2, True),
    (".github", 2, True),
    (".cargo", 2, True),
    ("supply-chain", 2, True),
    ("docs/product", 0, True),
    ("docs/architecture", 0, True),
    ("docs/security", 0, True),
    ("docs/spikes", 0, True),
    ("vendor", 2, True),
    ("third_party", 2, True),
    ("experiments", 2, True),
    ("crates/kexat-wire", 3, True),
    ("crates/kexat-log", 2, False),
    ("crates/kexat-ipc", 2, False),
    ("crates/kexat-mcp", 2, False),
    ("extension", 2, False),
    ("fuzz", 2, False),
    ("tests", 2, False),
    ("Fixtures/compat", 2, False),
    ("spikes", 2, False),
)
NAME_FLOOR = (
    ("Cargo.toml", 2, True),
    ("*.entitlements", S3, True),
    ("project.pbxproj", S3, True),
    ("*.xcconfig", S3, True),
)


class CheckError(Exception):
    """A file or path that fails a check; the message names the cause."""


@dataclass(frozen=True)
class Pattern:
    """A path pattern in the grammar shared by the table and CODEOWNERS.

    kind is "anchored" (/a/b or /a/b/), "name" (Cargo.toml), "suffix"
    (*.entitlements) or "all" (*, CODEOWNERS only).
    """

    text: str
    kind: str
    segments: tuple = ()
    is_dir: bool = False
    value: str = ""

    @property
    def key(self):
        """Identity for duplicate detection: /a/b and /a/b/ overlap."""
        return (self.kind, self.segments, self.value)

    def matches(self, segs):
        """Match a split path with gitignore semantics for this grammar."""
        if self.kind == "all":
            return True
        if self.kind == "name":
            return self.value in segs
        if self.kind == "suffix":
            return any(s.endswith(self.value) for s in segs)
        n = len(self.segments)
        if segs[:n] != self.segments:
            return False
        return len(segs) > n if self.is_dir else True

    def exemplar(self):
        """A path segment matched by this unanchored pattern."""
        return self.value if self.kind == "name" else "~" + self.value


@dataclass(frozen=True)
class Rule:
    """One table line: a pattern, its class and whether it needs approval."""

    pattern: Pattern
    cls: int
    approval: bool
    line: int


@dataclass(frozen=True)
class OwnerLine:
    """One CODEOWNERS line: a pattern, gated by OWNER or left with no owner."""

    pattern: Pattern
    owned: bool
    line: int


def _check_text(text, name="input"):
    """Reject control characters, non-ASCII text and over-long lines."""
    for number, line in enumerate(text.split("\n"), 1):
        if len(line) > MAX_LINE_CHARS:
            raise CheckError(f"{name} line {number}: longer than {MAX_LINE_CHARS} characters")
        for ch in line:
            if not " " <= ch <= "~":
                raise CheckError(f"{name} line {number}: character {ord(ch):#04x} is not printable ASCII")


def _read_capped_bytes(path, cap=MAX_FILE_BYTES):
    """Read a regular file of at most cap bytes, following no symlink."""
    path = Path(path)
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    except OSError as err:
        raise CheckError(f"{path}: cannot open ({err.strerror})") from None
    info = os.fstat(fd)
    if not stat.S_ISREG(info.st_mode):
        os.close(fd)
        raise CheckError(f"{path}: not a regular file")
    with os.fdopen(fd, "rb") as handle:
        if info.st_size > cap:
            raise CheckError(f"{path}: larger than {cap} bytes")
        data = handle.read(cap + 1)
    if len(data) > cap:
        raise CheckError(f"{path}: larger than {cap} bytes")
    return data


def read_capped(path):
    """Read a regular file of at most MAX_FILE_BYTES of printable ASCII text."""
    data = _read_capped_bytes(path)
    try:
        text = data.decode("ascii")
    except UnicodeDecodeError:
        raise CheckError(f"{path}: not ASCII text") from None
    _check_text(text, str(path))
    return text


def _content_lines(text, name):
    """Yield (line number, line) for lines that are not blank or comments."""
    _check_text(text, name)
    for number, line in enumerate(text.split("\n"), 1):
        if line and not line.startswith("#"):
            yield number, line


def _literal(segment):
    return LITERAL.fullmatch(segment) is not None and segment not in (".", "..")


def parse_pattern(text, allow_all=False):
    """Parse one pattern; raise CheckError for anything outside the grammar."""
    if allow_all and text == "*":
        return Pattern(text, "all")
    if text.startswith("/"):
        body = text[1:]
        is_dir = body.endswith("/")
        if is_dir:
            body = body[:-1]
        segments = tuple(body.split("/"))
        if not body or not all(_literal(s) for s in segments):
            raise CheckError(f"pattern {text!r} is not /name, /dir/ or /dir/name of letters, digits, '.', '_', '-'")
        return Pattern(text, "anchored", segments, is_dir)
    if text.startswith("*."):
        if not _literal(text[2:]):
            raise CheckError(f"pattern {text!r} is not *.suffix of letters, digits, '.', '_', '-'")
        return Pattern(text, "suffix", value=text[1:])
    if not _literal(text):
        raise CheckError(f"pattern {text!r} is outside the grammar")
    return Pattern(text, "name", value=text)


def _no_duplicates(items, name):
    seen = {}
    unanchored = 0
    for item in items:
        if item.pattern.key in seen:
            raise CheckError(f"{name} line {item.line}: pattern overlaps line {seen[item.pattern.key]}")
        seen[item.pattern.key] = item.line
        unanchored += item.pattern.kind in ("name", "suffix")
    if len(items) > MAX_RULES:
        raise CheckError(f"{name}: more than {MAX_RULES} patterns")
    if unanchored > MAX_UNANCHORED:
        raise CheckError(f"{name}: more than {MAX_UNANCHORED} unanchored patterns")


def parse_table(text):
    """Parse the path-to-class table into rules."""
    name = str(TABLE_PATH)
    rules = []
    for number, line in _content_lines(text, name):
        fields = line.split(" ")
        if len(fields) != 3:
            raise CheckError(f"{name} line {number}: expected 'CLASS APPROVAL PATTERN' separated by single spaces")
        cls_text, approval_text, pattern_text = fields
        if cls_text not in CLASSES:
            raise CheckError(f"{name} line {number}: class {cls_text!r} is not S0, S1, S2 or S3")
        if approval_text not in APPROVAL:
            raise CheckError(f"{name} line {number}: approval {approval_text!r} is not 'maintainer' or '-'")
        cls, approval = CLASSES[cls_text], APPROVAL[approval_text]
        if cls == S3 and not approval:
            raise CheckError(f"{name} line {number}: S3 always needs 'maintainer' approval")
        try:
            pattern = parse_pattern(pattern_text)
        except CheckError as err:
            raise CheckError(f"{name} line {number}: {err}") from None
        rules.append(Rule(pattern, cls, approval, number))
    if not rules:
        raise CheckError(f"{name}: no rules")
    _no_duplicates(rules, name)
    return rules


def parse_codeowners(text):
    """Parse CODEOWNERS; each line has no owner or exactly OWNER."""
    name = str(CODEOWNERS_PATH)
    lines = []
    for number, line in _content_lines(text, name):
        fields = line.split(" ")
        if len(fields) > 2 or (len(fields) == 2 and fields[1] != OWNER):
            raise CheckError(f"{name} line {number}: expected 'PATTERN' or 'PATTERN {OWNER}' separated by one space")
        try:
            pattern = parse_pattern(fields[0], allow_all=True)
        except CheckError as err:
            raise CheckError(f"{name} line {number}: {err}") from None
        lines.append(OwnerLine(pattern, len(fields) == 2, number))
    _no_duplicates(lines, name)
    return lines


def parse_allowlist(text):
    """Parse the reviewer allowlist into GitHub logins."""
    name = str(ALLOWLIST_PATH)
    logins = []
    seen = set()
    for number, line in _content_lines(text, name):
        if LOGIN.fullmatch(line) is None:
            raise CheckError(f"{name} line {number}: {line!r} is not a GitHub login")
        if line.lower() in seen:
            raise CheckError(f"{name} line {number}: duplicate login")
        seen.add(line.lower())
        logins.append(line)
    return logins


def read_paths(path, nul):
    """Read the classify-mode path list: one path per line, or per NUL with -z."""
    data = _read_capped_bytes(path, MAX_PATHS_BYTES)
    try:
        text = data.decode("ascii")
    except UnicodeDecodeError:
        raise CheckError(f"{path}: a path holds a non-ASCII character") from None
    items = text.split("\0" if nul else "\n")
    if items[-1] == "":
        items.pop()
    if not items:
        raise CheckError(f"{path}: no paths")
    for number, item in enumerate(items, 1):
        if len(item) > MAX_LINE_CHARS:
            raise CheckError(f"{path}: path {number} is longer than {MAX_LINE_CHARS} characters")
        if not all(" " <= ch <= "~" for ch in item):
            raise CheckError(f"{path}: path {number} holds a control character")
        split_path(item)
    return items


def split_path(path):
    """Split a repository-relative path; raise CheckError if it is not one."""
    if not path or "\0" in path or path.startswith("/") or path.endswith("/"):
        raise CheckError(f"path {path!r} is not a repository-relative file path")
    segs = tuple(path.split("/"))
    if any(s in ("", ".", "..") for s in segs):
        raise CheckError(f"path {path!r} is not a repository-relative file path")
    return segs


def _classify_segments(rules, segs):
    return _resolve([r for r in rules if r.pattern.matches(segs)])


def _resolve(matched):
    """Class and approval from the rules that match one path."""
    if not any(r.pattern.kind == "anchored" for r in matched):
        # Fail closed: a path no anchored pattern covers is S3 with approval;
        # unanchored patterns only raise a class, never set one alone.
        return S3, True
    return max(r.cls for r in matched), any(r.approval for r in matched)


def classify(rules, path):
    """Return (class, maintainer approval) for a path."""
    return _classify_segments(rules, split_path(path))


def owned(lines, segs):
    """Whether OWNER is a required reviewer: the last matching line decides."""
    result = False
    for line in lines:
        if line.pattern.matches(segs):
            result = line.owned
    return result


def probes(patterns):
    """One probe path per region of paths the grammar can tell apart.

    A path's result depends only on which anchored patterns are prefixes of
    it and which unanchored patterns match one of its segments. Below every
    anchored base, each subset of unanchored exemplars is probed directly
    under the base and one and two levels deeper, under a directory no
    pattern names, so an anchored pattern that happens to share an
    exemplar's name cannot hide the deeper region.
    """
    bases = {()}
    exemplars = []
    for pattern in patterns:
        if pattern.kind == "anchored":
            bases.add(pattern.segments)
        elif pattern.kind in ("name", "suffix") and pattern.exemplar() not in exemplars:
            exemplars.append(pattern.exemplar())
    result = set()
    for base in sorted(bases):
        if base:
            result.add(base)
        for size in range(len(exemplars) + 1):
            for subset in itertools.combinations(exemplars, size):
                result.add(base + subset + (PROBE,))
                for depth in (1, 2):
                    result.add(base + (PROBE,) * depth + subset)
                if subset:
                    result.add(base + subset)
    return sorted(result)


def _render(segs):
    return "/".join(segs)


def check_table(rules):
    """Report rules that never decide the class or approval of any path.

    A rule decides a path when removing it changes the result there, or when
    it is anchored and no other matching rule is at least as strict. The
    second case keeps explicit S3 lines valid where the fail-closed default
    would give the same result.
    """
    errors = []
    matched = [[r for r in rules if r.pattern.matches(segs)] for segs in probes(r.pattern for r in rules)]
    for rule in rules:
        decides = False
        for hits in matched:
            if rule not in hits:
                continue
            rivals = [r for r in hits if r is not rule]
            dominated = any(r.cls >= rule.cls and r.approval >= rule.approval for r in rivals)
            if rule.pattern.kind == "anchored" and not dominated:
                decides = True
            elif _resolve(hits) != _resolve(rivals):
                decides = True
            if decides:
                break
        if not decides:
            errors.append(f"{TABLE_PATH} line {rule.line}: pattern {rule.pattern.text} never decides a class or approval (unreachable)")
    return errors


def _covers(pattern, folder):
    """Whether an anchored pattern matches every path inside a split folder."""
    return pattern.kind == "anchored" and folder[: len(pattern.segments)] == pattern.segments


def check_floor(rules):
    """Report floor paths, folders and file names the table holds too low."""
    errors = []
    for path, minimum, approval in FLOOR:
        cls, needs = classify(rules, path)
        if cls < minimum or (approval and not needs):
            errors.append(
                f"{TABLE_PATH}: floor broken for {path}: needs at least S{minimum}"
                f"{' with maintainer approval' if approval else ''}, table gives S{cls}{' maintainer' if needs else ''}"
            )
    held = [
        (f"folder {folder}/", [r for r in rules if _covers(r.pattern, split_path(folder))], minimum, approval)
        for folder, minimum, approval in FOLDER_FLOOR
    ]
    held += [
        (f"name {name}", [r for r in rules if r.pattern.text == name], minimum, approval)
        for name, minimum, approval in NAME_FLOOR
    ]
    for what, matching, minimum, approval in held:
        if not any(r.cls >= minimum and (r.approval or not approval) for r in matching):
            errors.append(
                f"{TABLE_PATH}: floor broken for {what}: no rule of the table holds all of it at S{minimum} or higher"
                f"{' with maintainer approval' if approval else ''}"
            )
    return errors


def check_codeowners(rules, lines):
    """Report paths where CODEOWNERS and the table disagree on approval, and packages that CODEOWNERS does not list.

    A marked row of a package, or of a place inside one, needs an owned line of its package or of a place inside it that covers the row.
    The catch-all line and a line for all of crates/ gate a package too, so neither shows that the file lists it.
    """
    errors = []
    listed = [line.pattern for line in lines if line.owned and line.pattern.kind == "anchored" and len(line.pattern.segments) > 1]
    for rule in rules:
        pattern = rule.pattern
        if rule.approval and pattern.kind == "anchored" and pattern.segments[0] == "crates" and len(pattern.segments) > 1 and not any(_covers(line, pattern.segments) for line in listed):
            errors.append(f"{CODEOWNERS_PATH}: the table marks {pattern.text} for maintainer approval, so it needs a line of its package")
    patterns = [r.pattern for r in rules] + [line.pattern for line in lines]
    all_probes = probes(patterns)
    for segs in all_probes:
        needs = _classify_segments(rules, segs)[1]
        gated = owned(lines, segs)
        if needs and not gated:
            errors.append(f"{_render(segs)}: the table requires maintainer approval but CODEOWNERS does not require {OWNER} (not gated)")
        elif gated and not needs:
            errors.append(f"{_render(segs)}: CODEOWNERS requires {OWNER} but the table does not require maintainer approval (over-gated)")
    last_matches = set()
    for segs in all_probes:
        hits = [index for index, line in enumerate(lines) if line.pattern.matches(segs)]
        if hits:
            last_matches.add(hits[-1])
    for index, line in enumerate(lines):
        if index not in last_matches:
            errors.append(f"{CODEOWNERS_PATH} line {line.line}: pattern {line.pattern.text} is never the last match for any path")
    if len(errors) > MAX_REPORTED:
        errors = errors[:MAX_REPORTED] + [f"{len(errors) - MAX_REPORTED} more errors not shown"]
    return errors


def validate(root):
    """Run every check on the files under root; return the list of errors."""
    root = Path(root)
    errors = []
    rules = lines = None
    try:
        rules = parse_table(read_capped(root / TABLE_PATH))
    except CheckError as err:
        errors.append(f"{TABLE_PATH}: {err}")
    try:
        lines = parse_codeowners(read_capped(root / CODEOWNERS_PATH))
    except CheckError as err:
        errors.append(f"{CODEOWNERS_PATH}: {err}")
    try:
        parse_allowlist(read_capped(root / ALLOWLIST_PATH))
    except CheckError as err:
        errors.append(f"{ALLOWLIST_PATH}: {err}")
    if rules is not None:
        errors += check_table(rules)
        errors += check_floor(rules)
        if lines is not None:
            errors += check_codeowners(rules, lines)
    return errors


def main(argv=None):
    parser = argparse.ArgumentParser(description="Validate the path-to-class table, CODEOWNERS and the reviewer allowlist.")
    parser.add_argument("--root", default=".", help="repository root (default: current directory)")
    commands = parser.add_subparsers(dest="command")
    classify_parser = commands.add_parser("classify", help="classify the paths listed in a file")
    classify_parser.add_argument("--paths-from", required=True, metavar="FILE", help="file of repository-relative paths")
    classify_parser.add_argument("-z", action="store_true", help="paths are NUL-separated, not newline-separated")
    args = parser.parse_args(argv)
    errors = validate(args.root)
    output = []
    if not errors and args.command == "classify":
        try:
            rules = parse_table(read_capped(Path(args.root) / TABLE_PATH))
            results = [(path, *classify(rules, path)) for path in read_paths(args.paths_from, args.z)]
        except CheckError as err:
            errors.append(str(err))
        else:
            output = [f"S{cls}\t{'maintainer' if needs else '-'}\t{path}" for path, cls, needs in results]
            approval = "maintainer" if any(needs for _, _, needs in results) else "-"
            output.append(f"HIGHEST\tS{max(cls for _, cls, _ in results)}\t{approval}")
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    for line in output:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
