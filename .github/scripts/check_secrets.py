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

The scan blocks at least what the advisory local hook (.claude/hooks/commit-checks.sh)
blocks, because this is the binding check. It also applies the hook's two rules that are
not single patterns: a PEM or PuTTY private key header followed, on its line or within the
next 30 lines before an END line, by a base64 run of 40 or more characters that mixes upper
case, lower case and digits (a key written as quoted string pieces); and lines that hold
only base64, joined and checked for a base64-wrapped private key (a key wrapped narrowly).
test_check_secrets.py pins, by digest, the hook's pattern section, its commit-message scan,
its staged-blob scan and every hook line that calls grep, awk or sed or makes a [[ =~ ]]
match, so a change to any of them fails that test until the pin is updated; the update is
the point where this file is checked against the hook. Each hook pattern and rule it knows
is also tested against this file with samples.

The rules that span lines (the PEM header rules and the two hook rules) run on the whole
of each changed file, and on the parents' versions of it: a hit counts when the commit's
version holds it more often than every parent's version. So a commit that assembles a key
only by deleting the lines between its pieces fails, while a key that only moves does not.
Blobs are read through one `git cat-file --batch` process per commit.

A finding prints the commit, the file and line (or the message line), the pattern name and
at most the first 4 characters of the match: never the matched value.

Exit codes: 0 when nothing is found, 1 when a secret is found or a file cannot be scanned,
2 when the scan cannot decide (fail closed), including an empty range.
"""

import json
import os
import re
import subprocess
import sys
import threading
from collections import Counter

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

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
BASE64_PEM = re.compile(rb"LS0tLS1CRUdJTi" + BASE64_RUN)
AGE_DATA = rb"[QPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L]{58}"

# The local hook's rule for a private key header (PEM or PuTTY), mirrored so that this scan blocks whatever
# the hook blocks: a run of 40 or more base64 characters that mixes upper case, lower case and digits, after
# the header on its line or on one of the next 30 lines before an END line, finds key material that is not
# a line of its own, such as a key written as quoted string pieces. The mix keeps a URL path or a hex digest
# in nearby prose from reading as key material.
KEY_HEADER = re.compile(rb"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----|PuTTY-User-Key-File-[0-9]+:")
KEY_BODY_RUN = re.compile(rb"[A-Za-z0-9+/]{40,}")
KEY_BODY_CLASSES = (re.compile(rb"[A-Z]"), re.compile(rb"[a-z]"), re.compile(rb"[0-9]"))
KEY_BODY_WINDOW = 30
PEM_END = b"-----END "
# A line that holds only base64. The hook joins runs of such lines and blocks when the joined text holds the
# base64 of "-----BEGIN" with the base64 of "PRIVATE KEY" (at any of the three byte alignments) within the
# next 140 characters, in a base64 run of at least 100 characters; so does this scan, which finds a key
# wrapped narrower than one line of BASE64_PEM, while a wrapped base64 certificate, which is public, passes.
BASE64_ONLY_LINE = re.compile(rb"\s*[A-Za-z0-9+/]+=*\s*")
BASE64_BEGIN = b"LS0tLS1CRUdJTi"
BASE64_PRIVATE_KEY_MARKERS = (b"UFJJVkFURSBL", b"SVZBVEUgS0VZ", b"UklWQVRFIEtF")
BASE64_MARKER_WINDOW = 140
BASE64_WRAPPED_MIN_RUN = 100
BASE64_CHARS = re.compile(rb"[A-Za-z0-9+/]+")
OBJECT_ID = re.compile(rb"[0-9a-f]{40}(?:[0-9a-f]{24})?")

# Each pattern is a known prefix followed by the full length of key material in that format's alphabet, so a
# format named in prose passes and a value of real length fails. Every key type the local hook detects is
# here with the same prefix and the same or a shorter minimum length, and a boundary no narrower than the
# hook's: the hook is advisory and this scan is the binding check (ADR 0047), so it must block at least as
# much. A length marked UNVERIFIED is the hook's and is not confirmed by the vendor's documentation.
PATTERNS = (
    # A private key in base64, as in a Kubernetes secret: the base64 of "-----BEGIN" and 40 or more base64
    # characters. The hook also needs "PRIVATE KEY" in the header; this one does not, so it blocks more.
    ("base64-wrapped PEM block", BASE64_PEM),
    # A PuTTY key file header with its algorithm name.
    ("PuTTY private key", re.compile(rb"PuTTY-User-Key-File-[0-9]+: *[a-z0-9-]+")),
    # An age identity: Bech32 with the HRP AGE-SECRET-KEY- (X25519) or AGE-SECRET-KEY-PQ- (ML-KEM-768 and
    # X25519) and 32 bytes of data, 58 characters after the separator 1; Bech32 is all upper or all lower
    # case. VERIFIED against the C2SP age specification on 2026-12-13.
    ("age secret key",
     re.compile(rb"AGE-SECRET-KEY-(?:PQ-)?1" + AGE_DATA + rb"|age-secret-key-(?:pq-)?1" + AGE_DATA.lower())),
    # A GitHub personal, OAuth, user-to-server, server-to-server or refresh token: prefixes VERIFIED against
    # the GitHub engineering blog post on the token formats on 2026-12-13. The 36 characters after the prefix
    # are UNVERIFIED: they are derived from that post's statement that the length stayed at 40 characters.
    ("GitHub token", re.compile(rb"(?<![A-Za-z0-9])gh[pousr]_[A-Za-z0-9]{36}")),
    # A GitHub fine-grained token: the hook's 22 characters, an underscore and 59 characters are 82, so 60
    # or more from the same alphabet covers it. Length UNVERIFIED.
    ("GitHub fine-grained token", re.compile(rb"github_pat_[A-Za-z0-9_]{60,}")),
    # An AWS access key id: AKIA or ASIA and 16 upper-case letters or digits. Length UNVERIFIED.
    ("AWS access key id", re.compile(rb"(?<![A-Za-z0-9])(?:AKIA|ASIA)[A-Z0-9]{16}(?![A-Za-z0-9])")),
    # An AWS secret access key assigned to its usual name, with or without "access" and with = => or :,
    # as 40 base64 characters. Length UNVERIFIED.
    ("AWS secret access key",
     re.compile(rb"(?i)aws_?secret_?(?:access_?)?key[\"']?\s*[:=]>?\s*[\"']?[A-Za-z0-9/+]{40}(?![A-Za-z0-9/+])")),
    # A Slack token of the xoxa, xoxb, xoxo, xoxp, xoxr or xoxs kinds: 10 or more characters. Length UNVERIFIED.
    ("Slack token", re.compile(rb"(?<![A-Za-z0-9])xox[abposr]-[A-Za-z0-9-]{10,}")),
    # A Slack app-level token: the hook's four parts end in 40 or more characters, so 10 or more after the
    # first number covers it. Length UNVERIFIED.
    ("Slack app token", re.compile(rb"xapp-[0-9]+-[A-Za-z0-9-]{10,}")),
    # A Slack incoming webhook, with or without the scheme: its last part is 20 or more characters.
    # Length UNVERIFIED.
    ("Slack webhook", re.compile(rb"hooks\.slack\.com/services/T[A-Za-z0-9_]+/B[A-Za-z0-9_]+/[A-Za-z0-9_]{20,}")),
    # A Stripe live secret (sk_live_) or restricted (rk_live_) key: prefixes VERIFIED against the Stripe API
    # keys documentation on 2026-12-13; the minimum of 24 characters is UNVERIFIED (the page states none).
    ("Stripe live key", re.compile(rb"(?<![A-Za-z0-9])[rs]k_live_[A-Za-z0-9]{24,}")),
    # An sk- API key, such as an OpenAI or Anthropic key: 32 or more characters, which covers the sk-ant-
    # and sk-proj- forms. Length UNVERIFIED.
    ("sk- API key", re.compile(rb"(?<![A-Za-z0-9_-])sk-[A-Za-z0-9_-]{32,}")),
    # A Google API key: AIza and 35 characters. Length UNVERIFIED: no Google page states it.
    ("Google API key", re.compile(rb"AIza[0-9A-Za-z_-]{35}")),
    # A GitLab personal access token: prefix VERIFIED against the GitLab token documentation on 2026-12-13;
    # the minimum of 20 characters is UNVERIFIED (the page states none).
    ("GitLab personal access token", re.compile(rb"glpat-[A-Za-z0-9_-]{20}")),
    # An npm access token: prefix VERIFIED against the GitHub changelog of 2021-09-23 on 2026-12-13; the 36
    # characters are UNVERIFIED (the changelog states only a 6-character checksum at the end).
    ("npm token", re.compile(rb"(?<![A-Za-z0-9_])npm_[A-Za-z0-9]{36}")),
    # A PyPI token: the hook needs the fixed macaroon header and 50 characters after it, so 40 or more
    # characters after the prefix covers it. Length UNVERIFIED.
    ("PyPI token", re.compile(rb"pypi-[A-Za-z0-9_-]{40,}")),
    # A Hugging Face token: 34 or more characters. Length UNVERIFIED.
    ("Hugging Face token", re.compile(rb"\bhf_[A-Za-z0-9]{34,}")),
    # A Docker Hub personal access token: 27 or more characters. Length UNVERIFIED.
    ("Docker Hub token", re.compile(rb"dckr_pat_[A-Za-z0-9_-]{27,}")),
    # A SendGrid key: SG., 22 characters, a dot and 43 characters. Length UNVERIFIED.
    ("SendGrid key", re.compile(rb"(?<![A-Za-z0-9])SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}")),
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
        raise CheckError(f"git {args[0]} failed: {quoted(detail)}")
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
    """Return (path, old blob or None, new blob) for each path whose new version in NEW_TREE is a blob."""
    out = git("diff-tree", "-r", "--no-renames", "--ignore-submodules=none", "--no-abbrev", "-z", old_tree, new_tree)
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
            entries.append((raw_path, parts[2] if parts[0][1:] in BLOB_MODES else None, parts[3]))
    return entries


class BlobReader:
    """Read blobs through one `git cat-file --batch` process, fed one object id at a time.

    Its standard input is a pipe this reader writes and closes, so it never inherits the caller's input. A
    timer kills git when the reads take longer than the git timeout, so the scan cannot hang. A blob larger
    than the cap is read past and returned as None, never kept in memory.
    """

    def __enter__(self):
        try:
            self.proc = subprocess.Popen(
                ["git", "--literal-pathspecs", "cat-file", "--batch"],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            )
        except OSError as err:
            raise CheckError(f"git could not run: {err}") from err
        self.timer = threading.Timer(GIT_TIMEOUT_SECONDS, self.proc.kill)
        self.timer.start()
        return self

    def __exit__(self, exc_type, exc, tb):
        self.timer.cancel()
        # On an error git may still be writing output nobody will read, so it is killed rather than waited for.
        if exc_type is not None:
            self.proc.kill()
        try:
            self.proc.stdin.close()
        except OSError:
            pass
        try:
            code = self.proc.wait(timeout=GIT_TIMEOUT_SECONDS)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            code = self.proc.wait()
        self.proc.stdout.close()
        if exc_type is None and code != 0:
            raise CheckError("git cat-file --batch failed")

    def read_exact(self, size):
        data = self.proc.stdout.read(size)
        if data is None or len(data) != size:
            raise CheckError("git cat-file --batch ended early")
        return data

    def read(self, oid):
        """Return the bytes of a blob, or None when it is larger than FILE_CAP_BYTES."""
        name = oid.encode("ascii")
        if not OBJECT_ID.fullmatch(name):
            raise CheckError(f"not an object id: {json.dumps(oid)}")
        try:
            self.proc.stdin.write(name + b"\n")
            self.proc.stdin.flush()
        except OSError as err:
            raise CheckError(f"git cat-file --batch could not be written: {err}") from err
        fields = self.proc.stdout.readline(256).split()
        if len(fields) != 3 or fields[0] != name or fields[1] != b"blob" or not fields[2].isdigit():
            raise CheckError(f"git cat-file --batch did not return the blob {oid}")
        size = int(fields[2])
        if size > FILE_CAP_BYTES:
            left = size
            while left:
                left -= len(self.read_exact(min(left, 1 << 20)))
            data = None
        else:
            data = self.read_exact(size)
        if self.read_exact(1) != b"\n":
            raise CheckError("unexpected output from git cat-file --batch")
        return data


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


def is_key_body(text):
    """Return whether TEXT holds a base64 run of key length that mixes upper case, lower case and digits."""
    return any(all(cls.search(run) for cls in KEY_BODY_CLASSES) for run in KEY_BODY_RUN.findall(text))


def key_bodies(lines):
    """Return (header line, body line) for each key body the local hook's header rule finds (KEY_HEADER)."""
    pairs = []
    header, left = 0, 0
    for number, line in enumerate(lines, 1):
        if left > 0:
            if PEM_END in line:
                left = 0
            else:
                if is_key_body(line):
                    pairs.append((header, number))
                left -= 1
        match = KEY_HEADER.search(line)
        if match:
            if is_key_body(line[match.end():]):
                pairs.append((number, number))
            header, left = number, KEY_BODY_WINDOW
    return pairs


def base64_line_runs(lines):
    """Yield the line numbers of each run of two or more consecutive lines that hold only base64."""
    run = []
    for number, line in enumerate(lines, 1):
        if BASE64_ONLY_LINE.fullmatch(line):
            run.append(number)
            continue
        if len(run) > 1:
            yield run
        run = []
    if len(run) > 1:
        yield run


def wrapped_private_key(joined):
    """Return the base64 run of a private key in joined base64 lines, by the hook's rule, or None."""
    # One pass: each prefix is tested for the markers in its bounded window first, and the base64 run that
    # holds it is matched once and reused for every later prefix inside it, so the time is linear in the
    # length of JOINED however many prefixes it holds.
    run_end = -1
    start = joined.find(BASE64_BEGIN)
    while start >= 0:
        window = joined[start:start + BASE64_MARKER_WINDOW]
        if any(marker in window for marker in BASE64_PRIVATE_KEY_MARKERS):
            if start >= run_end:
                run_end = BASE64_CHARS.match(joined, start).end()
            if run_end - start >= BASE64_WRAPPED_MIN_RUN:
                return joined[start:run_end]
        start = joined.find(BASE64_BEGIN, start + 1)
    return None


def multiline_hits(lines):
    """Return (identity, line number, rule name, shown text) for each match of a rule that spans lines.

    The identity holds the lines the match is made of, not their numbers, so a hit that only moves is the
    same hit, while a hit that a change assembles, for example by deleting the line that kept a header from
    its body, is new.
    """
    hits = []
    for header_number, body_number in key_bodies(lines):
        header_line = lines[header_number - 1]
        hits.append(((b"key", header_line, lines[body_number - 1]), body_number,
                     "private key header with key material", KEY_HEADER.search(header_line).group(0)))
    for run in base64_line_runs(lines):
        material = wrapped_private_key(b"".join(lines[number - 1].strip() for number in run))
        if material is not None:
            hits.append(((b"b64", material), run[0], "base64-wrapped PEM block over several lines", material))
    header = first_private_key_header(lines)
    for number, line in enumerate(lines, 1):
        if header is not None and number > header and PEM_BODY_LINE.fullmatch(line):
            hits.append(((b"body", line), number, "PEM private key body", line.strip()))
        following = lines[number] if number < len(lines) else b""
        for match in PEM_HEADER.finditer(line):
            if PEM_SAME_LINE_MATERIAL.match(line, match.end()) or PEM_NEXT_LINE_MATERIAL.match(following):
                hits.append(((b"pem", line, following), number, "PEM private key", match.group(0)))
    return hits


def findings_in(lines, numbers, old_versions=()):
    """Return (line number, pattern name, shown prefix) for each secret in LINES.

    The single-line patterns run on the given line numbers (the added lines). The rules that span lines run
    on the whole of LINES and count a hit only when LINES holds it more often than every old version (the
    parents' versions of the file, as lists of lines), so a change that assembles a key by deleting lines
    fails, as does a key split across commits, while a key that was already there and only moved does not.
    """
    old_counts = [Counter(identity for identity, *_ in multiline_hits(old)) for old in old_versions]
    seen = Counter()
    found = []
    for identity, number, name, shown in multiline_hits(lines):
        seen[identity] += 1
        if seen[identity] > max((counts[identity] for counts in old_counts), default=0):
            found.append((number, name, shown))
    for number in numbers:
        for name, pattern in PATTERNS:
            for match in pattern.finditer(lines[number - 1]):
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
    """Return the problems in one commit's message and changed files."""
    problems = []
    if int(git("cat-file", "-s", sha).strip()) > COMMIT_CAP_BYTES:
        return [f"commit {sha}: the commit object is larger than {COMMIT_CAP_BYTES} bytes, so it cannot be scanned"]
    parents, message = parents_of(sha)
    lines = message.split(b"\n")
    for number, name, shown in findings_in(lines, range(1, len(lines) + 1)):
        problems.append(f"commit {sha} message line {number}: {name} (starts {json.dumps(shown)})")
    first = parents[0] if parents else root_tree
    # For a merge, a path that another parent already has as the commit does is not new, and a path that
    # another parent has differently is compared with that parent's version too.
    others = [{path: old for path, old, _ in changed_entries(other, sha)} for other in parents[1:]]
    with BlobReader() as reader:
        for raw_path, old_blob, new_blob in changed_entries(first, sha):
            if any(raw_path not in other for other in others):
                continue
            path = json.dumps(raw_path.decode("utf-8", "surrogateescape"))
            new = reader.read(new_blob)
            if new is None:
                problems.append(f"commit {sha} {path}: larger than {FILE_CAP_BYTES} bytes, so it cannot be scanned")
                continue
            # An old version over the cap, or a path the parent does not have as a blob, counts as empty, so
            # every line of the new version is scanned (fail closed).
            olds = [reader.read(blob) if blob else None for blob in [old_blob] + [other[raw_path] for other in others]]
            olds = [old or b"" for old in olds]
            numbers = added_line_numbers(olds[0], new)
            for old in olds[1:]:
                kept = set(added_line_numbers(old, new))
                numbers = [number for number in numbers if number in kept]
            new_lines = new.split(b"\n")
            for number, name, shown in findings_in(new_lines, numbers, [old.split(b"\n") for old in olds]):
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
