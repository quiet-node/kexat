#!/usr/bin/env python3
"""Check that a pull request carries a clean Keel round review on its head commit.

Usage: check_review_record.py EVENT_JSON_PATH ALLOWLIST_PATH KEEL_CONFIG_PATH MERGE_BASE

The workflow passes `$GITHUB_EVENT_PATH`, the reviewer allowlist and `.claude/keel.toml` as
the base commit has them, and the merge base of the base branch and the head commit. The
script reads the pull request and its reviews from the GitHub REST API with the read-only
token in `GITHUB_TOKEN`, for the repository named in `GITHUB_REPOSITORY`.

Rules (ADR 0047 item 5 as amended on 2026-12-20, AGENTS.md section 10):

- A round review is a submitted review of type "Comment" whose first line is Keel's marker
  and nothing else. It counts only when an identity on the allowlist submitted it, compared
  without regard to case. The author of the pull request never counts, even when listed.
- Keel counts a round only under a login in `project.owners` of `.claude/keel.toml`, so an
  allowlist that names anyone else is an error and nothing is decided.
- The latest round review that counts decides, so a later round that is not clean overrides
  an earlier clean one. A review without a marker, such as a thread reply, is not a round.
- That round names the full head commit, in its marker and as the commit GitHub recorded,
  and has the result `clean`.
- That round names the merge base given. Keel's review script counts a clean round for its
  head and merge base only: after a retarget the same head is a different change.
- The event must still describe the pull request: a new head, base branch or author login
  since the event means the run is out of date and decides nothing.
- An empty allowlist accepts nothing, whatever the event and the reviews say, so the script
  answers without asking GitHub.

A pass is not proof that an independent round ran: whoever holds the credential of a listed
identity can post a marker (AGENTS.md section 10, "Records"), and the REST reply does not
say whether a review was edited after it was submitted, or by whom.

The event and every reply are hostile input: sizes, pages and types are checked, and no
text from a review is printed, except the result word of a marker, one of the three that
the marker pattern allows. The token goes only to api.github.com: redirects are refused.

Exit codes: 0 when the record is accepted, 1 when there is no accepted record, 2 when the
check cannot decide (fail closed).
"""

import http.client
import json
import os
import re
import sys
import tomllib
import urllib.error
import urllib.request
from typing import NamedTuple

API = "https://api.github.com"
# Also the cap of the pull request reply.
EVENT_CAP_BYTES = 5 << 20
# The caps of the allowlist are those of check_path_classes.py.
ALLOWLIST_CAP_BYTES = 64 << 10
CONFIG_CAP_BYTES = 64 << 10
# A page holds at most 100 reviews, and GitHub caps a review body at 65536 characters.
PAGE_CAP_BYTES = 32 << 20
MAX_PAGES = 30
MAX_LINE_CHARS = 200
TIMEOUT_SECONDS = 30

FULL_HASH = re.compile(r"[0-9a-f]{40}")
LOGIN = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}")
REPOSITORY = re.compile(r"[A-Za-z0-9-]{1,39}/(?!\.{1,2}\Z)[A-Za-z0-9._-]{1,100}")
TOKEN = re.compile(r"[!-~]{1,4096}")
TIME = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z")
# The first line of a round review, as Keel writes it (Keel README, "The round review").
MARKER = re.compile(
    r"<!-- keel-review round=[1-9][0-9]* head=([0-9a-f]{40})(?: base=([0-9a-f]{40}))?"
    r" result=(clean|not_clean|stopped) -->"
)


class CheckError(Exception):
    """The check cannot decide; the script exits 2."""


class Record(NamedTuple):
    """One round review that counts."""

    time: str
    commit: str | None
    head: str
    base: str | None
    result: str


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """Refuse every redirect, so the token reaches no other host."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def read_capped(path, cap):
    """Return the bytes of a file, refusing one longer than cap."""
    try:
        with open(path, "rb") as handle:
            data = handle.read(cap + 1)
    except OSError as err:
        raise CheckError(f"a file could not be read: {err}") from err
    if len(data) > cap:
        raise CheckError(f"{path} is larger than {cap} bytes")
    return data


def parse_json(data, name):
    """Decode JSON from hostile bytes."""
    try:
        return json.loads(data.decode("utf-8"))
    except (ValueError, RecursionError) as err:
        raise CheckError(f"{name} is not valid JSON ({type(err).__name__})") from None


def parse_allowlist(text):
    """Return the logins of the reviewer allowlist.

    The grammar is the one check_path_classes.py enforces. The workflow runs this script
    as a single file, so it cannot import that parser; a test holds the two to the same
    result.
    """
    logins = []
    seen = set()
    for number, line in enumerate(text.split("\n"), 1):
        if len(line) > MAX_LINE_CHARS or not all(" " <= ch <= "~" for ch in line):
            raise CheckError(f"allowlist line {number} is too long or not printable ASCII")
        if not line or line.startswith("#"):
            continue
        if LOGIN.fullmatch(line) is None:
            raise CheckError(f"allowlist line {number} is not a GitHub login")
        if line.lower() in seen:
            raise CheckError(f"allowlist line {number} is a duplicate login")
        seen.add(line.lower())
        logins.append(line)
    return logins


def read_owners(path):
    """Return the logins of project.owners in the Keel config file, in lower case."""
    try:
        config = tomllib.loads(read_capped(path, CONFIG_CAP_BYTES).decode("utf-8"))
    except (ValueError, RecursionError) as err:
        raise CheckError(f"the Keel config is not valid TOML ({type(err).__name__})") from None
    project = config.get("project")
    owners = project.get("owners") if isinstance(project, dict) else None
    if not isinstance(owners, list) or not all(isinstance(owner, str) for owner in owners):
        raise CheckError("the Keel config has no list of owners")
    return {owner.lower() for owner in owners}


def pull_request_facts(pull_request):
    """Return the number, head commit, base branch and author login of a pull request."""
    if not isinstance(pull_request, dict):
        raise CheckError("the pull request is not an object")
    number = pull_request.get("number")
    if type(number) is not int or number < 1:
        raise CheckError("the pull request number is not a positive integer")
    head = pull_request.get("head")
    sha = head.get("sha") if isinstance(head, dict) else None
    if not isinstance(sha, str) or FULL_HASH.fullmatch(sha) is None:
        raise CheckError("the head commit of the pull request is not a full hash")
    base = pull_request.get("base")
    ref = base.get("ref") if isinstance(base, dict) else None
    if not isinstance(ref, str) or not ref:
        raise CheckError("the pull request has no base branch")
    user = pull_request.get("user")
    author = user.get("login") if isinstance(user, dict) else None
    if not isinstance(author, str) or not author:
        raise CheckError("the pull request has no author login")
    return number, sha, ref, author


def read_event(path):
    """Return the facts of the pull request in the event file."""
    event = parse_json(read_capped(path, EVENT_CAP_BYTES), "the event file")
    return pull_request_facts(event.get("pull_request") if isinstance(event, dict) else None)


def fetch(path, cap, name, token, opener):
    """Return the decoded JSON reply of the GitHub REST API for path."""
    request = urllib.request.Request(
        API + path,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "User-Agent": "review-record-check",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    try:
        with opener.open(request, timeout=TIMEOUT_SECONDS) as response:
            data = response.read(cap + 1)
    except urllib.error.HTTPError as err:
        # The error holds the open reply.
        err.close()
        raise CheckError(f"GitHub answered the request for {name} with HTTP status {err.code}") from None
    # urllib raises a plain ValueError for a malformed redirect address.
    except (OSError, ValueError, http.client.HTTPException) as err:
        raise CheckError(f"{name} could not be fetched ({type(err).__name__})") from None
    if len(data) > cap:
        raise CheckError(f"{name} is larger than {cap} bytes")
    return parse_json(data, name)


def fetch_reviews(repository, number, token, opener):
    """Return every review of the pull request, in the order GitHub lists them."""
    reviews = []
    for page in range(1, MAX_PAGES + 1):
        path = f"/repos/{repository}/pulls/{number}/reviews?per_page=100&page={page}"
        items = fetch(path, PAGE_CAP_BYTES, "a page of reviews", token, opener)
        if not isinstance(items, list):
            raise CheckError("a page of reviews is not a list")
        # Only an empty page ends the list: stopping at a short page could miss a later
        # round that is not clean.
        if not items:
            return reviews
        reviews.extend(items)
    raise CheckError(f"the pull request has more than {MAX_PAGES - 1} pages of reviews")


def round_records(reviews, allowlist, author):
    """Return the round reviews that count, oldest first."""
    accepted = {login.lower() for login in allowlist} - {author.lower()}
    records = []
    for item in reviews:
        if not isinstance(item, dict):
            raise CheckError("a review is not an object")
        user, state, body = item.get("user"), item.get("state"), item.get("body")
        commit, time = item.get("commit_id"), item.get("submitted_at")
        # GitHub's API schema allows a review without a user.
        login = user.get("login") if isinstance(user, dict) else None
        if user is not None and not isinstance(login, str):
            raise CheckError("a review has a malformed user")
        if not isinstance(state, str) or not isinstance(body, (str, type(None))):
            raise CheckError("a review has a malformed state or body")
        if state != "COMMENTED":
            continue
        if not isinstance(commit, (str, type(None))) or not isinstance(time, str) or TIME.fullmatch(time) is None:
            raise CheckError("a review has a malformed commit or time")
        marker = MARKER.fullmatch((body or "").split("\n", 1)[0].rstrip("\r"))
        if marker is not None and login is not None and login.lower() in accepted:
            records.append(Record(time, commit, *marker.groups()))
    # The sort is stable: rounds submitted in the same second keep GitHub's order.
    return sorted(records, key=lambda record: record.time)


def rejection(records, head, merge_base):
    """Return why the latest round is not an accepted record, or None when it is one."""
    if not records:
        return "no round review by an identity on the reviewer allowlist other than the author"
    latest = records[-1]
    if latest.head != head or latest.commit != head:
        return f"the latest round review does not cover the head commit {head}"
    if latest.base != merge_base:
        return f"the latest round review does not name the current merge base {merge_base}"
    if latest.result != "clean":
        return f"the latest round review has the result {latest.result}"
    return None


def run(event_path, allowlist_path, config_path, merge_base):
    """Return the reason to reject the pull request, or None."""
    if FULL_HASH.fullmatch(merge_base) is None:
        raise CheckError("the merge base is not one full hash")
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    if REPOSITORY.fullmatch(repository) is None:
        raise CheckError("GITHUB_REPOSITORY is not an owner and a repository name")
    token = os.environ.get("GITHUB_TOKEN", "")
    if TOKEN.fullmatch(token) is None:
        raise CheckError("GITHUB_TOKEN is missing or malformed")
    try:
        allowlist = parse_allowlist(read_capped(allowlist_path, ALLOWLIST_CAP_BYTES).decode("ascii"))
    except UnicodeDecodeError:
        raise CheckError("the reviewer allowlist is not ASCII") from None
    facts = read_event(event_path)
    number, head, _, author = facts
    if not allowlist:
        return "the reviewer allowlist lists no identity, so no round review counts"
    if not {login.lower() for login in allowlist} <= read_owners(config_path):
        raise CheckError("the reviewer allowlist lists an identity that is not in project.owners of the Keel config")
    opener = urllib.request.build_opener(NoRedirect)
    live = fetch(f"/repos/{repository}/pulls/{number}", EVENT_CAP_BYTES, "the pull request", token, opener)
    if pull_request_facts(live) != facts:
        raise CheckError("the head commit, base branch or author of the pull request changed since the event")
    reviews = fetch_reviews(repository, number, token, opener)
    return rejection(round_records(reviews, allowlist, author), head, merge_base)


def main(argv):
    if len(argv) != 4:
        print(
            "usage: check_review_record.py EVENT_JSON_PATH ALLOWLIST_PATH KEEL_CONFIG_PATH MERGE_BASE",
            file=sys.stderr,
        )
        return 2
    try:
        reason = run(*argv)
    except CheckError as err:
        print(f"Review record: cannot decide: {err}.")
        return 2
    # Python exits 1 on an uncaught exception, which would read as "no accepted record".
    except Exception as err:
        print(f"Review record: cannot decide: unexpected {type(err).__name__}.")
        return 2
    if reason is not None:
        print(f"Review record: not accepted: {reason}.")
        return 1
    print("Review record: accepted: a clean round review covers the head commit.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
