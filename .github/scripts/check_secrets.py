#!/usr/bin/env python3
"""Scan the lines each commit in BASE..HEAD adds, and every commit message, for secrets.

Usage: check_secrets.py BASE HEAD

AGENTS.md section 3 rule 4 keeps secrets out of commits. This is an in-house scan written
with the Python standard library, so it is not a third-party tool and needs no tool ADR
(ADR 0047 item 9); a third-party scanner may be added later by its own ADR, and GitHub
push protection stays on as a second control.

Every commit in the range is scanned on its own, so a secret added in one commit and
removed in a later one still fails: it stays in the history. For each commit, a line counts
as added when the commit's version of a file holds it more often than the first parent's
version; for a merge commit, a line that any other parent already holds is not new. Root
commits are compared with the empty tree. Files are read as blobs by hash and matched as
bytes, so binary and non-UTF-8 files are scanned too, and `.gitattributes` cannot hide a
file. A file or message larger than the cap fails instead of being skipped.

The patterns (PATTERNS below) match a known key or token prefix followed by key material
of the full length, so a design document that names a format, such as a PEM header line
with prose after it or a token prefix on its own, passes. A PEM private key header fails
when key material follows it on the next line or on the same line. Because a key's header
and body can arrive in different commits, or be split by a blank line, an added line that
is only a base64 run of 40 or more characters also fails when the file, as that commit has
it, holds a PEM or OpenSSH private key header above it. A certificate or public key header
does not count.

A finding prints the commit, the file and line (or the message line), the pattern name and
at most the first 4 characters of the match: never the matched value.

Exit codes: 0 when nothing is found, 1 when a secret is found or a file cannot be scanned,
2 when the scan cannot decide (fail closed), including an empty range.
"""

import json
import re
import subprocess
import sys
from collections import Counter

GIT_TIMEOUT_SECONDS = 120
FILE_CAP_BYTES = 8 << 20
COMMIT_CAP_BYTES = 1 << 20
MAX_COMMITS = 1000
MAX_REPORTED = 200
SHOWN_PREFIX_CHARS = 4
ABSENT_MODE = "000000"
BLOB_MODES = ("100644", "100755", "120000")

BASE64_RUN = rb"[A-Za-z0-9+/=]{40,}"
PEM_HEADER = re.compile(rb"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----")
# Key material after a PEM header on the same line, as in a JSON or YAML string.
PEM_SAME_LINE_MATERIAL = re.compile(rb"(?:\\n|\\r|\s)+" + BASE64_RUN)
PEM_NEXT_LINE_MATERIAL = re.compile(rb"\s*(?:" + BASE64_RUN + rb"|Proc-Type:)")
PEM_BODY_LINE = re.compile(rb"\s*" + BASE64_RUN + rb"\s*")
AGE_DATA = rb"[QPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L]{58}"

PATTERNS = (
    ("base64-wrapped PEM block", re.compile(rb"LS0tLS1CRUdJTi" + BASE64_RUN)),
    ("PuTTY private key", re.compile(rb"PuTTY-User-Key-File-[0-9]+: *[a-z0-9-]+")),
    ("age secret key", re.compile(rb"AGE-SECRET-KEY-1" + AGE_DATA)),
    ("GitHub token", re.compile(rb"\bgh[pousr]_[A-Za-z0-9]{36}")),
    ("GitHub fine-grained token", re.compile(rb"\bgithub_pat_[A-Za-z0-9_]{60,}")),
    ("AWS access key id", re.compile(rb"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b")),
    ("AWS secret access key",
     re.compile(rb"(?i)aws_?secret_?access_?key[\"']?\s*[:=]\s*[\"']?[A-Za-z0-9/+]{40}(?![A-Za-z0-9/+])")),
    ("Slack token", re.compile(rb"\bxox[abprs]-[A-Za-z0-9-]{10,}")),
    ("Slack app token", re.compile(rb"\bxapp-[0-9]+-[A-Za-z0-9-]{10,}")),
    ("Slack webhook", re.compile(rb"https://hooks\.slack\.com/services/T[A-Z0-9]+/B[A-Z0-9]+/[A-Za-z0-9]{20,}")),
    ("sk- API key", re.compile(rb"(?<![A-Za-z0-9_-])sk-[A-Za-z0-9_-]{32,}")),
    ("PyPI token", re.compile(rb"\bpypi-[A-Za-z0-9_-]{40,}")),
    ("Hugging Face token", re.compile(rb"\bhf_[A-Za-z0-9]{34,}")),
    ("Docker Hub token", re.compile(rb"\bdckr_pat_[A-Za-z0-9_-]{27,}")),
    ("SendGrid key", re.compile(rb"\bSG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}")),
)


class CheckError(Exception):
    """The scan cannot decide; the script exits 2."""


def git(*args, input_bytes=None):
    """Run git with literal pathspecs and return its standard output as bytes.

    Standard input is empty, or the given bytes, so git never waits on the caller's input.
    """
    stdin = {"input": input_bytes} if input_bytes is not None else {"stdin": subprocess.DEVNULL}
    try:
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args], capture_output=True, timeout=GIT_TIMEOUT_SECONDS, **stdin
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


def commits_in_range(base, head):
    """List the commits reachable from HEAD and not from BASE, refusing an empty or oversized range."""
    commits = git("rev-list", f"--max-count={MAX_COMMITS + 1}", f"{base}..{head}").decode("ascii").split()
    if not commits:
        raise CheckError("the range holds no commits")
    if len(commits) > MAX_COMMITS:
        raise CheckError(f"the range holds more than {MAX_COMMITS} commits")
    return commits


def changed_entries(old_tree, new_tree):
    """Return (path, new mode, new blob) for each path that the new tree adds or changes."""
    out = git("diff-tree", "-r", "--no-renames", "--no-abbrev", "-z", old_tree, new_tree)
    fields = out.split(b"\0")
    if fields and fields[-1] == b"":
        fields.pop()
    if len(fields) % 2:
        raise CheckError("unexpected output from git diff-tree")
    entries = []
    for meta, raw_path in zip(fields[0::2], fields[1::2]):
        try:
            parts = meta.decode("ascii").split(" ")
        except UnicodeDecodeError as err:
            raise CheckError("unexpected output from git diff-tree") from err
        if len(parts) != 5 or not parts[0].startswith(":"):
            raise CheckError("unexpected output from git diff-tree")
        if parts[1] in BLOB_MODES:
            entries.append((raw_path, parts[3]))
    return entries


def blob_at(tree, raw_path):
    """Return the blob at a path in a tree, or b"" when the tree has no blob there."""
    out = git("ls-tree", "-z", "--full-tree", tree, "--", raw_path.decode("utf-8", "surrogateescape"))
    meta, _, _ = out.partition(b"\t")
    fields = meta.decode("ascii", "replace").split(" ")
    if len(fields) != 3 or fields[0] not in BLOB_MODES:
        return b""
    if int(git("cat-file", "-s", fields[2]).strip()) > FILE_CAP_BYTES:
        return b""
    return git("cat-file", "blob", fields[2])


def added_line_numbers(old, new):
    """Return the 1-based numbers of the lines of NEW that OLD does not already hold."""
    remaining = Counter(old.split(b"\n"))
    numbers = []
    for number, line in enumerate(new.split(b"\n"), 1):
        if remaining[line] > 0:
            remaining[line] -= 1
        else:
            numbers.append(number)
    return numbers


def first_private_key_header(lines):
    """Return the 1-based number of the first line with a private key header, or None."""
    for number, line in enumerate(lines, 1):
        if PEM_HEADER.search(line):
            return number
    return None


def findings_in(lines, numbers):
    """Return (line number, pattern name, shown prefix) for each secret on the given lines."""
    found = []
    header = first_private_key_header(lines)
    for number in numbers:
        line = lines[number - 1]
        if header is not None and number > header and PEM_BODY_LINE.fullmatch(line):
            found.append((number, "PEM private key body", line.strip()))
        for match in PEM_HEADER.finditer(line):
            following = lines[number] if number < len(lines) else b""
            if PEM_SAME_LINE_MATERIAL.match(line, match.end()) or PEM_NEXT_LINE_MATERIAL.match(following):
                found.append((number, "PEM private key", match.group(0)))
        for name, pattern in PATTERNS:
            for match in pattern.finditer(line):
                found.append((number, name, match.group(0)))
    return [(number, name, value[:SHOWN_PREFIX_CHARS].decode("ascii", "replace")) for number, name, value in found]


def parents_of(sha):
    raw = git("cat-file", "commit", sha)
    header, _, message = raw.partition(b"\n\n")
    parents = [line.split(b" ", 1)[1].decode("ascii") for line in header.split(b"\n") if line.startswith(b"parent ")]
    return parents, message


def empty_tree():
    """Return the hash of the empty tree, written from an empty standard input."""
    return git("hash-object", "-t", "tree", "--stdin", input_bytes=b"").decode("ascii").strip()


def scan_commit(sha, root_tree):
    """Return the problems in one commit's message and added lines."""
    problems = []
    if int(git("cat-file", "-s", sha).strip()) > COMMIT_CAP_BYTES:
        return [f"commit {sha}: the commit object is larger than {COMMIT_CAP_BYTES} bytes, so it cannot be scanned"]
    parents, message = parents_of(sha)
    lines = message.split(b"\n")
    for number, name, shown in findings_in(lines, range(1, len(lines) + 1)):
        problems.append(f"commit {sha} message line {number}: {name} (starts {json.dumps(shown)})")
    first = parents[0] if parents else root_tree
    for raw_path, blob in changed_entries(first, sha):
        path = json.dumps(raw_path.decode("utf-8", "surrogateescape"))
        if int(git("cat-file", "-s", blob).strip()) > FILE_CAP_BYTES:
            problems.append(f"commit {sha} {path}: larger than {FILE_CAP_BYTES} bytes, so it cannot be scanned")
            continue
        new = git("cat-file", "blob", blob)
        new_lines = new.split(b"\n")
        numbers = added_line_numbers(blob_at(first, raw_path), new)
        for other in parents[1:]:
            if numbers:
                kept = set(added_line_numbers(blob_at(other, raw_path), new))
                numbers = [number for number in numbers if number in kept]
        for number, name, shown in findings_in(new_lines, numbers):
            problems.append(f"commit {sha} {path}:{number}: {name} (starts {json.dumps(shown)})")
    return problems


def main(argv):
    if len(argv) != 3:
        print("::error::usage: check_secrets.py BASE HEAD")
        return 2
    problems = []
    try:
        base = resolve_commit(argv[1])
        head = resolve_commit(argv[2])
        root_tree = empty_tree()
        commits = commits_in_range(base, head)
        for sha in commits:
            problems += scan_commit(sha, root_tree)
    except (CheckError, ValueError, IndexError) as err:
        print(f"::error::The secret scan could not decide: {err}")
        return 2
    for problem in problems[:MAX_REPORTED]:
        print(f"::error::{problem}")
    if len(problems) > MAX_REPORTED:
        print(f"::error::{len(problems) - MAX_REPORTED} more findings not shown.")
    if problems:
        print(
            "Secret scan failed. Remove the value from every commit (rewrite the branch), and revoke it "
            "if it is real (AGENTS.md section 3 rule 4)."
        )
        return 1
    print(f"Secret scan passed for {len(commits)} commits.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
