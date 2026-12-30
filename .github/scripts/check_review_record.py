#!/usr/bin/env python3
"""Refuse a pull request whose head commit has no clean review record (ADR 0047 item 5, AGENTS.md section 10).

Usage: check_review_record.py PULL_REQUEST_NUMBER BASE HEAD, in a checkout that holds both commits.

It passes when the newest Keel round is clean for HEAD and its merge base and, for class S3 or once
a cryptography decision was posted, the newest decision names HEAD and leaves no blocking finding
open. A maintainer ruling to merge that names HEAD covers an open blocking finding, and a round that
is not clean when Keel ended it stopped or at least six rounds were posted. Only logins in
review-allowlist.txt count, read from the commit this script comes from.

What it proves: a listed login posted such a record, or a ruling that covers what is not clean, for
this commit. It cannot prove that a review ran or who made the record, because all agent sessions
share one login, and that login may also be the author's. It stops mistakes, not forgery. It does
not notice a decision that is missing below class S3 when none was ever posted (ADR 0047, amendment
"the review-record check").

Exit 0 passes, 1 refuses, 2 cannot decide.
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

import check_path_classes  # noqa: E402
from check_pr_body import CheckError, derive_class, git, resolve_commit  # noqa: E402

ALLOWLIST = Path(__file__).resolve().parents[1] / "review-allowlist.txt"
ROUND_START = "<!-- keel-review"
ROUND = re.compile(r"<!-- keel-review round=[1-9][0-9]* head=([0-9a-f]{40}) base=([0-9a-f]{40}) result=(clean|not_clean|stopped) -->")
STATEMENT, RECORD, RULING = "## Cryptography decision", "## Cryptography review record", "## Maintainer ruling to merge"
NO_CRYPTOGRAPHY = "Decision: the change touches no cryptography."
NO_FINDING = re.compile(r"- Blocking findings: none\.?( A blocking internal finding blocks build and release \(ADR 0042\)\.)?")
COVERS_ROUND, COVERS_CRYPTOGRAPHY = "review round that is not clean", "open blocking cryptography finding"
# From this round on, the maintainers have ruled in advance (ADR 0047, amendment "at most six review rounds").
LAST_ROUND = 6
FIELDS = "{login: .user.login, body: (.body // \"\"), commit: .commit_id, state: .state, at: (.submitted_at // .created_at // \"\")}"


def lines_of(item):
    """Return the lines of a review or comment without trailing white space."""
    return [line.rstrip() for line in item["body"].split("\n")]


def newest(items, wanted):
    """Return the newest item whose first line is wanted, or None. Of two in one second, the later in the API's order counts."""
    return next(reversed(sorted((item for item in items if wanted(lines_of(item)[0])), key=lambda item: item["at"])), None)


def names_head(item, field, head):
    """Return whether the comment has the field exactly once, with the full head commit."""
    return [line for line in lines_of(item) if line.startswith(field)] == [f"{field} `{head}`"]


def problems(head, merge_base, derived, allowed, reviews, comments):
    """Return what keeps the head commit from merging, as a list of sentences."""
    allowed = {login.lower() for login in allowed}
    reviews, comments = ([item for item in items if (item["login"] or "").lower() in allowed] for items in (reviews, comments))

    def ruled(item, subject):
        """Return whether a later maintainer ruling for head covers the subject."""
        return any(lines_of(ruling)[0] == RULING and names_head(ruling, "Head commit:", head) and f"Covers: {subject}" in lines_of(ruling)
                   and ruling["at"] > item["at"] for ruling in comments)

    found = []
    rounds = [item for item in reviews if ROUND.fullmatch(lines_of(item)[0])]
    latest = newest(reviews, lambda line: line.startswith(ROUND_START))
    marker = latest and ROUND.fullmatch(lines_of(latest)[0])
    if latest is None:
        found.append("no Keel round by a listed reviewer")
    elif not marker or latest["state"] != "COMMENTED":
        found.append("the newest Keel round cannot be read or was dismissed")
    elif (marker[1], marker[2], latest["commit"]) != (head, merge_base, head):
        found.append("the newest Keel round is for another head commit or merge base")
    elif marker[3] != "clean" and not ((marker[3] == "stopped" or len(rounds) >= LAST_ROUND) and ruled(latest, COVERS_ROUND)):
        found.append(f"the newest Keel round ended {marker[3]}")

    decision = newest(comments, lambda line: line.lower().startswith("## cryptography"))
    if decision is None:
        if derived == 3:
            found.append("class S3 needs a cryptography decision")
    elif not names_head(decision, "Reviewed commit:", head):
        found.append("the newest cryptography decision is for another head commit")
    elif lines_of(decision)[0] != RECORD and (lines_of(decision)[0] != STATEMENT or NO_CRYPTOGRAPHY not in lines_of(decision)):
        found.append("the newest cryptography decision has no readable result")

    # A statement closes no finding: only a newer record or a ruling does (AGENTS.md section 10).
    record = newest(comments, lambda line: line.lower().startswith(RECORD.lower()))
    results = [line for line in lines_of(record) if line.startswith("- Blocking findings:")] if record else []
    closed = len(results) == 1 and NO_FINDING.fullmatch(results[0])
    if record and not closed and not (results and names_head(record, "Reviewed commit:", head) and ruled(record, COVERS_CRYPTOGRAPHY)):
        found.append("the newest cryptography review record does not say that no blocking finding is open")
    return found


def fetch(path, query):
    """Return every JSON value that gh prints for all pages of an API path."""
    try:
        result = subprocess.run(["gh", "api", "--paginate", "--jq", query, path], stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired) as err:
        raise CheckError(f"gh could not run: {err}") from err
    if result.returncode != 0:
        raise CheckError(f"the GitHub API did not answer for {path}")
    return [json.loads(line) for line in result.stdout.decode("utf-8").split("\n") if line]


def main(argv):
    """Check one pull request and return the exit code."""
    try:
        if len(argv) != 4 or not re.fullmatch(r"[1-9][0-9]{0,9}", argv[1]):
            raise CheckError("usage: check_review_record.py PULL_REQUEST_NUMBER BASE HEAD")
        base, head = resolve_commit(argv[2]), resolve_commit(argv[3])
        merge_base = git("merge-base", base, head).decode("ascii").strip()
        derived, note = derive_class(base, head)
        allowed = check_path_classes.parse_allowlist(check_path_classes.read_capped(ALLOWLIST))
        repository = f"repos/{os.environ['GITHUB_REPOSITORY']}"
        reviews = fetch(f"{repository}/pulls/{argv[1]}/reviews?per_page=100", f".[] | {FIELDS} | tojson")
        comments = fetch(f"{repository}/issues/{argv[1]}/comments?per_page=100", f".[] | {FIELDS} | tojson")
        found = problems(head, merge_base, derived, allowed, reviews, comments)
    except (CheckError, check_path_classes.CheckError, KeyError, ValueError) as err:
        print(f"::error::The review-record check could not decide: {err}")
        return 2
    print(note)
    for problem in found:
        print(f"::error::Review record for {head}: {problem}.")
    if not found:
        print(f"Review record check passed for {head}.")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
