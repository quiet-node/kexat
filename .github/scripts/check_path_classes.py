#!/usr/bin/env python3
"""Validate the path-to-class table, CODEOWNERS and the reviewer allowlist.

Usage: check_path_classes.py [--root DIR] [PATH ...]

With no PATH, checks that the three files under .github/ parse, that every
table pattern decides the class or approval of some path, that the table meets
the floor set by ADR 0047 and AGENTS.md section 8, and that CODEOWNERS gates
exactly the paths the table sends to maintainer approval (ADR 0047 item 6).
Each PATH given is also classified, and the highest class is printed.

Exit status: 0 when every check passes, 1 on any error, 2 on a usage error.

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

# Minimum class and required approval for paths named by ADR 0047 (items 2, 6
# and 7) and AGENTS.md section 8. The table may be stricter, never weaker.
FLOOR = (
    # Harness paths (ADR 0047 item 7, AGENTS.md section 12).
    ("AGENTS.md", 0, True),
    (".claude/settings.json", 0, True),
    (".github/CODEOWNERS", 0, True),
    (".github/path-classes.txt", 0, True),
    (".github/review-allowlist.txt", 0, True),
    (".github/scripts/check_path_classes.py", 0, True),
    (".github/workflows/ci.yml", 0, True),
    (".cargo/config.toml", 0, True),
    ("scripts/build", 0, True),
    ("deny.toml", 0, True),
    ("supply-chain/audits.toml", 0, True),
    ("third_party/ALLOWLIST.md", 0, True),
    ("rust-toolchain.toml", 0, True),
    ("clippy.toml", 0, True),
    ("Cargo.toml", 0, True),
    ("crates/kexat-wire/Cargo.toml", 0, True),
    ("docs/adr/0047-engineering-process-and-harness.md", 0, True),
    # Files that define or evidence a gate (ADR 0047 item 6).
    ("docs/adr/README.md", 0, True),
    ("docs/product/PRD.md", 0, True),
    ("docs/architecture/IMPLEMENTATION_PLAN.md", 0, True),
    ("docs/security/SECURITY_ARCHITECTURE.md", 0, True),
    ("docs/spikes/report.md", 0, True),
    ("Vectors/statement/format1.json", 0, True),
    ("vendor/zeroize/src/lib.rs", 0, True),
    ("third_party/age/main.go", 0, True),
    # Derived S3 (ADR 0047 item 2, AGENTS.md section 8).
    ("Packaging/scripts/postinstall", S3, True),
    ("app/Kexat/Kexat.entitlements", S3, True),
    ("app/DeviceKeysSecureEnclave/Keys.swift", S3, True),
    ("app/Kexat.xcodeproj/project.pbxproj", S3, True),
    ("spikes/example/example.entitlements", S3, True),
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
    # Derived at least S2 (AGENTS.md section 8: parsers, socket code, logging,
    # storage layout; guard-carrying code).
    ("crates/kexat-types/src/lib.rs", 2, False),
    ("crates/kexat-wire/src/lib.rs", 2, False),
    ("crates/kexat-parsers/src/lib.rs", 2, False),
    ("crates/kexat-ssh-rules/src/lib.rs", 2, False),
    ("crates/kexat-import/src/lib.rs", 2, False),
    ("crates/kexat-store/src/lib.rs", 2, False),
    ("crates/kexat-log/src/lib.rs", 2, False),
    ("crates/kexat-bridge/src/lib.rs", 2, False),
    ("crates/kexat-ipc/src/lib.rs", 2, False),
    ("crates/kexat-ipc-client/src/lib.rs", 2, False),
    ("crates/kexat-mcp/src/lib.rs", 2, False),
    ("extension/content/fill.js", 2, False),
    # Fail closed: an unplanned crate or top-level path stays S3.
    ("crates/kexat-unplanned/src/lib.rs", S3, True),
    ("unplanned/file", S3, True),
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


def read_capped(path):
    """Read a regular file of at most MAX_FILE_BYTES of printable ASCII text."""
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
        if info.st_size > MAX_FILE_BYTES:
            raise CheckError(f"{path}: larger than {MAX_FILE_BYTES} bytes")
        data = handle.read(MAX_FILE_BYTES + 1)
    if len(data) > MAX_FILE_BYTES:
        raise CheckError(f"{path}: larger than {MAX_FILE_BYTES} bytes")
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


def split_path(path):
    """Split a repository-relative path; raise CheckError if it is not one."""
    if not path or "\0" in path or path.startswith("/") or path.endswith("/"):
        raise CheckError(f"path {path!r} is not a repository-relative file path")
    segs = tuple(path.split("/"))
    if any(s in ("", ".", "..") for s in segs):
        raise CheckError(f"path {path!r} is not a repository-relative file path")
    return segs


def _classify_segments(rules, segs):
    matched = [r for r in rules if r.pattern.matches(segs)]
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
    it and which unanchored patterns match one of its segments, so probing
    every anchored base, and below it every subset of unanchored exemplars,
    covers every case.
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
    all_probes = probes(r.pattern for r in rules)
    for rule in rules:
        others = [r for r in rules if r is not rule]
        decides = False
        for segs in all_probes:
            if not rule.pattern.matches(segs):
                continue
            rivals = [r for r in others if r.pattern.matches(segs)]
            dominated = any(r.cls >= rule.cls and r.approval >= rule.approval for r in rivals)
            if rule.pattern.kind == "anchored" and not dominated:
                decides = True
            elif _classify_segments(rules, segs) != _classify_segments(others, segs):
                decides = True
            if decides:
                break
        if not decides:
            errors.append(f"{TABLE_PATH} line {rule.line}: pattern {rule.pattern.text} never decides a class or approval (unreachable)")
    return errors


def check_floor(rules):
    """Report floor paths the table classifies below their minimum."""
    errors = []
    for path, minimum, approval in FLOOR:
        cls, needs = classify(rules, path)
        if cls < minimum or (approval and not needs):
            errors.append(
                f"{TABLE_PATH}: floor broken for {path}: needs at least S{minimum}"
                f"{' with maintainer approval' if approval else ''}, table gives S{cls}{' maintainer' if needs else ''}"
            )
    return errors


def check_codeowners(rules, lines):
    """Report paths where CODEOWNERS and the table disagree on approval."""
    errors = []
    patterns = [r.pattern for r in rules] + [line.pattern for line in lines]
    all_probes = probes(patterns)
    for segs in all_probes:
        needs = _classify_segments(rules, segs)[1]
        gated = owned(lines, segs)
        if needs and not gated:
            errors.append(f"{_render(segs)}: the table requires maintainer approval but CODEOWNERS does not require {OWNER} (not gated)")
        elif gated and not needs:
            errors.append(f"{_render(segs)}: CODEOWNERS requires {OWNER} but the table does not require maintainer approval (over-gated)")
    for index, line in enumerate(lines):
        later = lines[index + 1:]
        if not any(line.pattern.matches(s) and not any(o.pattern.matches(s) for o in later) for s in all_probes):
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
    parser.add_argument("paths", nargs="*", help="repository-relative paths to classify")
    args = parser.parse_args(argv)
    errors = validate(args.root)
    if not errors and args.paths:
        rules = parse_table(read_capped(Path(args.root) / TABLE_PATH))
        try:
            results = [(path, *classify(rules, path)) for path in args.paths]
        except CheckError as err:
            errors.append(str(err))
        else:
            for path, cls, needs in results:
                print(f"S{cls} {'maintainer' if needs else '-'} {path}")
            top = max(cls for _, cls, _ in results)
            needs_any = any(needs for _, _, needs in results)
            print(f"derived S{top}{' maintainer' if needs_any else ''}")
    for error in errors:
        print(f"error: {error}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
