#!/usr/bin/env python3
"""Check that no workflow file of a commit can stand in for a required check (ADR 0047, ADR 0058).

Usage: check_workflows.py COMMIT

The branch ruleset requires the checks `required` and `pr-check / check` from GitHub Actions and
matches them by name and app only, so three rules hold for the tree of COMMIT:

- No workflow file other than `.github/workflows/keel-pr-check.yml` mentions `pr-check`
  outside a full-line comment, in any letter case. A job id `pr-check`, a job named
  `pr-check`, a job named `pr-check / check` and a caller job whose called workflow has a
  job `check` all need that text, so none of them can report the required check from a
  pull request's own head (ADR 0058, Security and operational implications 1).
- Only the job `required` of `.github/workflows/harness.yml` reports a check named `required`,
  in any letter case: no other job there or in another workflow file has that name, or that id
  without a name (ADR 0047, amendment "the review-record check").
- When `.github/workflows/keel-pr-check.yml` exists, its only trigger is
  `pull_request_target`, so it runs as the default branch has it, and its one `uses:` line
  calls `quiet-node/keel/.github/workflows/pr-check.yml` at the commit that
  `.extraKnownMarketplaces.keel.source.ref` of `.claude/settings.json` pins, so the pin of
  the plugin and the pin of the CI check move together (ADR 0058, Security and operational
  implications 2). In that file a quote or a backslash outside a full-line comment, or a
  line that mentions `uses` but is not a plain `uses:` line, fails closed, so a quoted,
  escaped or flow-style key cannot add a call the count misses; so does a `uses:` line that
  is not a direct key of the `pr-check` job, such as one in a block scalar or another job. Without the file both rules
  for it are skipped.

The files are read as git objects of COMMIT, never from the working tree. There is no YAML
library, so the files are read line by line and anything this script does not read with
certainty fails closed: a tab, a carriage return, invalid UTF-8, a document marker, a quoted
or merge key, a flow-style job, or a job name that is an expression, an escape, an alias, a
block scalar or a value over several lines. Every workflow file under `.github/workflows/`,
nested or not, with a `.yml` or `.yaml` name in any case, is read; a symbolic link or
submodule there fails.

Exit codes: 0 when the rules hold, 1 when one is broken, 2 when the check cannot decide
(fail closed).
"""

import json
import os
import re
import subprocess
import sys

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

GIT_TIMEOUT_SECONDS = 120
FILE_CAP_BYTES = 1 << 20
WORKFLOWS = ".github/workflows"
CALLER = ".github/workflows/keel-pr-check.yml"
SETTINGS = ".claude/settings.json"
RESERVED = "pr-check"
HARNESS = ".github/workflows/harness.yml"
AGGREGATOR = "required"
REGULAR_MODES = ("100644", "100755")
CALLER_KEYS = {"name", "run-name", "on", "permissions", "concurrency", "env", "defaults", "jobs"}
FULL_HASH = re.compile(r"[0-9a-f]{40}")
KEY_LINE = re.compile(r"([A-Za-z_][A-Za-z0-9_-]*):(?: +(.*))?")
USES_LINE = re.compile(r" *(?:- +)?uses:(?: +(.*))?")
CALLED = re.compile(r"quiet-node/keel/\.github/workflows/pr-check\.yml@(.*)")
TRIGGER_LIST = re.compile(r"\[ *pull_request_target *\]")
SINGLE_QUOTED = re.compile(r"'((?:[^']|'')*)'(?: +#.*)?")
DOUBLE_QUOTED = re.compile(r'"([^"\\]*)"(?: +#.*)?')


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
        raise CheckError(f"git {args[0]} failed: {quoted(detail)}")
    return result.stdout


def resolve_commit(rev):
    """Return the full hash of a commit, refusing anything git could read as an option."""
    if not rev or rev.startswith("-"):
        raise CheckError(f"not a commit: {json.dumps(rev)}")
    return git("rev-parse", "--verify", "--quiet", "--end-of-options", rev + "^{commit}").decode("ascii").strip()


def tree_entries(commit, path):
    """Return (mode, blob, path) for every entry at or under PATH in COMMIT."""
    out = git("ls-tree", "-r", "-z", "--full-tree", commit, "--", path)
    entries = []
    for record in out.split(b"\0"):
        if not record:
            continue
        meta, _, raw_path = record.partition(b"\t")
        parts = meta.decode("ascii", "replace").split(" ")
        if len(parts) != 3:
            raise CheckError("unexpected output from git ls-tree")
        entries.append((parts[0], parts[2], raw_path.decode("utf-8", "surrogateescape")))
    return entries


def read_blob(commit, path):
    """Return the bytes of the regular file PATH in COMMIT, or None when it is absent."""
    entries = [entry for entry in tree_entries(commit, path) if entry[2] == path]
    if not entries:
        return None
    mode, blob, _ = entries[0]
    if mode not in REGULAR_MODES:
        raise CheckError(f"{json.dumps(path)} is not a regular file")
    if int(git("cat-file", "-s", blob).strip()) > FILE_CAP_BYTES:
        raise CheckError(f"{json.dumps(path)} is larger than {FILE_CAP_BYTES} bytes")
    return git("cat-file", "blob", blob)


def text_lines(path, data):
    """Decode a workflow file into lines, refusing what a line reader could misread."""
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as err:
        raise CheckError(f"{json.dumps(path)} is not valid UTF-8") from err
    for char, name in (("\0", "a NUL byte"), ("\r", "a carriage return"), ("\t", "a tab"), ("\ufeff", "a byte order mark")):
        if char in text:
            raise CheckError(f"{json.dumps(path)} holds {name}")
    # Any other character a reader may take as a line break (U+0085, U+2028, U+2029 and the
    # ASCII separators str.splitlines honours) could move text out of a comment, so refuse it.
    for char in "\x0b\x0c\x1c\x1d\x1e\x85\u2028\u2029":
        if char in text:
            raise CheckError(f"{json.dumps(path)} holds the line break U+{ord(char):04X}")
    return text.split("\n")


def indent(line):
    return len(line) - len(line.lstrip(" "))


def significant(lines):
    """Return the indexes of the lines that are neither blank nor full-line comments."""
    return [i for i, line in enumerate(lines) if line.strip() and not line.lstrip(" ").startswith("#")]


def plain_value(value):
    """Return a plain scalar value without its trailing comment."""
    value = value or ""
    cut = value.find(" #")
    if cut >= 0:
        value = value[:cut]
    return "" if value.startswith("#") else value.strip()


def key_line(path, lines, i):
    """Return (key, raw value) of a block mapping line, or fail closed."""
    match = KEY_LINE.fullmatch(lines[i][indent(lines[i]):])
    if not match:
        raise CheckError(f"{json.dumps(path)}:{i + 1}: not a plain key line this check can read")
    return match.group(1), match.group(2)


def children(sig, lines, at, parent_indent):
    """Return the significant line indexes nested under the line AT."""
    found = []
    for i in sig:
        if i <= at:
            continue
        if indent(lines[i]) <= parent_indent:
            break
        found.append(i)
    return found


def direct_keys(path, lines, nested):
    """Return [(key, raw value, index)] of the first nesting level of NESTED, failing closed on uneven indentation."""
    if not nested:
        return []
    level = indent(lines[nested[0]])
    keys = []
    for i in nested:
        if indent(lines[i]) < level:
            raise CheckError(f"{json.dumps(path)}:{i + 1}: uneven indentation")
        if indent(lines[i]) == level:
            keys.append((*key_line(path, lines, i), i))
    return keys


def job_name(path, lines, sig, i, level):
    """Read the literal text of a job's name, failing closed on anything that is not literal."""
    where = f"{json.dumps(path)}:{i + 1}"
    raw = (KEY_LINE.fullmatch(lines[i][level:]).group(2) or "").strip()
    later = [j for j in sig if j > i]
    if later and indent(lines[later[0]]) > level:
        raise CheckError(f"{where}: a job name over several lines")
    if raw.startswith("'"):
        match = SINGLE_QUOTED.fullmatch(raw)
        text = match and match.group(1).replace("''", "'")
    elif raw.startswith('"'):
        match = DOUBLE_QUOTED.fullmatch(raw)
        text = match and match.group(1)
    else:
        text = plain_value(raw)
        if not text or text[0] in "&*!|>%@`{[-?:,#" or ": " in text:
            text = None
    if text is None or "${{" in text:
        raise CheckError(f"{where}: a job name this check cannot read as literal text")
    return text


def read_workflow(path, data):
    """Parse the top-level keys and check the jobs block can be read; return (lines, top keys)."""
    lines = text_lines(path, data)
    sig = significant(lines)
    top = {}
    for i in sig:
        if indent(lines[i]) == 0:
            key, value = key_line(path, lines, i)
            if key in top:
                raise CheckError(f"{json.dumps(path)}:{i + 1}: duplicate top-level key {json.dumps(key)}")
            top[key] = (plain_value(value), i)
        elif not top:
            raise CheckError(f"{json.dumps(path)}:{i + 1}: indented text before the first key")
    if "jobs" not in top:
        raise CheckError(f"{json.dumps(path)} has no jobs key")
    value, at = top["jobs"]
    if value:
        raise CheckError(f"{json.dumps(path)}:{at + 1}: jobs is not a block mapping")
    jobs = direct_keys(path, lines, children(sig, lines, at, 0))
    seen = set()
    for job, raw, i in jobs:
        if job in seen:
            raise CheckError(f"{json.dumps(path)}:{i + 1}: duplicate job id {json.dumps(job)}")
        seen.add(job)
        if plain_value(raw):
            raise CheckError(f"{json.dumps(path)}:{i + 1}: job {json.dumps(job)} is not a block mapping")
        body = children(sig, lines, i, indent(lines[i]))
        for key, _, j in direct_keys(path, lines, body):
            if key == "name":
                job_name(path, lines, sig, j, indent(lines[j]))
    return lines, top


def reserved_mentions(path, lines):
    """Return a problem for each line that mentions the reserved check name."""
    return [
        f"{json.dumps(path)}:{i + 1}: mentions {RESERVED}; only {CALLER} may define the job that reports {RESERVED} / check"
        for i in significant(lines)
        if RESERVED in lines[i].casefold()
    ]


def aggregator_copies(path, lines, top):
    """Return a problem for each job that reports the aggregator's check name and is not the aggregator."""
    sig = significant(lines)
    problems = []
    for job, _, i in direct_keys(path, lines, children(sig, lines, top["jobs"][1], 0)):
        keys = direct_keys(path, lines, children(sig, lines, i, indent(lines[i])))
        name = next((job_name(path, lines, sig, j, indent(lines[j])) for key, _, j in keys if key == "name"), job)
        if name.strip().casefold() == AGGREGATOR and (path, job) != (HARNESS, AGGREGATOR):
            problems.append(f"{json.dumps(path)}:{i + 1}: reports the check {AGGREGATOR}; only the job {AGGREGATOR} of {HARNESS} may")
    return problems


def settings_ref(commit):
    """Return the Keel ref that .claude/settings.json pins."""
    data = read_blob(commit, SETTINGS)
    if data is None:
        raise CheckError(f"{CALLER} exists but {SETTINGS} does not")

    def unique(pairs):
        keys = [key for key, _ in pairs]
        if len(keys) != len(set(keys)):
            raise CheckError(f"{SETTINGS} has a duplicate key")
        return dict(pairs)

    try:
        ref = json.loads(data.decode("utf-8"), object_pairs_hook=unique)["extraKnownMarketplaces"]["keel"]["source"]["ref"]
    except (UnicodeDecodeError, ValueError, KeyError, TypeError) as err:
        raise CheckError(f"{SETTINGS} has no readable .extraKnownMarketplaces.keel.source.ref") from err
    if not isinstance(ref, str) or not FULL_HASH.fullmatch(ref):
        raise CheckError(f"the ref in {SETTINGS} is not a full lower-case commit hash")
    return ref


def pr_check_uses(lines, sig, top):
    """Return the indexes of the uses keys directly in the body of the caller's pr-check job."""
    jobs = direct_keys(CALLER, lines, children(sig, lines, top["jobs"][1], 0))
    found = set()
    for key, _, at in jobs:
        if key == RESERVED:
            body = direct_keys(CALLER, lines, children(sig, lines, at, indent(lines[at])))
            found.update(i for name, _, i in body if name == "uses")
    return found


def caller_problems(lines, top, ref):
    """Return the problems of the caller's trigger and its call of the Keel workflow."""
    problems = [f"{CALLER}: top-level key {json.dumps(key)} is not one a caller uses" for key in sorted(set(top) - CALLER_KEYS)]
    if "on" not in top:
        problems.append(f"{CALLER}: no on key; the only trigger must be pull_request_target")
    else:
        value, at = top["on"]
        if value:
            only_target = value == "pull_request_target" or bool(TRIGGER_LIST.fullmatch(value))
        else:
            events = [key for key, _, _ in direct_keys(CALLER, lines, children(significant(lines), lines, at, 0))]
            only_target = events == ["pull_request_target"]
        if not only_target:
            problems.append(f"{CALLER}:{at + 1}: the only trigger must be pull_request_target")
    sig = significant(lines)
    call_at = pr_check_uses(lines, sig, top)
    uses = []
    for i in sig:
        line = lines[i]
        if any(char in line for char in "\"'\\"):
            raise CheckError(f"{CALLER}:{i + 1}: holds a quote or a backslash; this check reads no quoted text or escape in the caller")
        match = USES_LINE.fullmatch(line)
        if match and i not in call_at:
            # A uses line in a block scalar, a mapping or another job is not the call, and this
            # check cannot tell what it does, so it fails closed.
            raise CheckError(f"{CALLER}:{i + 1}: a uses line that is not a direct key of the pr-check job")
        if match:
            uses.append(plain_value(match.group(1)))
        elif "uses" in line.casefold():
            raise CheckError(f"{CALLER}:{i + 1}: mentions uses outside a plain uses: line")
    if len(uses) != 1:
        problems.append(f"{CALLER}: {len(uses)} uses lines; exactly one must call the Keel workflow")
    else:
        called = CALLED.fullmatch(uses[0])
        if not called or not FULL_HASH.fullmatch(called.group(1)):
            problems.append(f"{CALLER}: uses {json.dumps(uses[0])}, not quiet-node/keel/.github/workflows/pr-check.yml at a full commit hash")
        elif called.group(1) != ref:
            problems.append(f"{CALLER}: calls Keel at {called.group(1)}, but {SETTINGS} pins {ref}; move both together")
    return problems + job_shape_problems(lines, sig, top)


def job_shape_problems(lines, sig, top):
    """Return why the caller's jobs are not exactly the one pr-check job of Keel's template.

    Any other job could report a check of its own name, and any other key of the pr-check job,
    such as `if`, `secrets` or `with`, changes what runs, so only the template's shape passes.
    """
    jobs = direct_keys(CALLER, lines, children(sig, lines, top["jobs"][1], 0))
    if [key for key, _, _ in jobs] != [RESERVED]:
        return [f"{CALLER}: the only job must be {RESERVED}"]
    at = jobs[0][2]
    body = direct_keys(CALLER, lines, children(sig, lines, at, indent(lines[at])))
    problems = []
    if sorted(key for key, _, _ in body) != ["permissions", "uses"]:
        problems.append(f"{CALLER}:{at + 1}: the {RESERVED} job must hold only permissions and uses")
    for key, value, i in body:
        if key == "permissions":
            grants = direct_keys(CALLER, lines, children(sig, lines, i, indent(lines[i])))
            if value or sorted((name, plain_value(raw)) for name, raw, _ in grants) != [("contents", "read"), ("issues", "read")]:
                problems.append(f"{CALLER}:{i + 1}: the {RESERVED} job permissions must be exactly contents: read and issues: read")
    return problems


def check(commit):
    """Return the problems in the workflows of COMMIT."""
    problems = []
    for mode, blob, path in tree_entries(commit, WORKFLOWS):
        if mode not in REGULAR_MODES:
            raise CheckError(f"{json.dumps(path)} is a symbolic link or submodule")
        if not path.casefold().endswith((".yml", ".yaml")):
            continue
        lines, top = read_workflow(path, read_blob(commit, path))
        if path == CALLER:
            problems += caller_problems(lines, top, settings_ref(commit))
        else:
            problems += reserved_mentions(path, lines) + aggregator_copies(path, lines, top)
    return problems


def main(argv):
    if len(argv) != 2:
        print("::error::usage: check_workflows.py COMMIT")
        return 2
    try:
        problems = check(resolve_commit(argv[1]))
    except (CheckError, ValueError) as err:
        print(f"::error::The workflow check could not decide: {err}")
        return 2
    for problem in problems:
        print(f"::error::{problem}")
    if problems:
        print(f"Workflow check failed with {len(problems)} problem{'' if len(problems) == 1 else 's'}.")
        return 1
    print("Workflow check passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
