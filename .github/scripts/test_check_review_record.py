"""Tests for check_review_record.py.

No test uses the network: the HTTP layer is replaced by a stand-in opener that serves
pages of reviews. The report step of the workflow runs in a temporary git repository, in bash
with the flags that GitHub Actions uses, but passed with `-c` instead of as a script file.
Every hash and token is a generated throwaway value.

Run: PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .github/scripts -p 'test_*.py'
"""

import contextlib
import http.client
import importlib.util
import io
import json
import os
import re
import subprocess
import tempfile
import textwrap
import unittest
import urllib.error
import urllib.request
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent


def load(name):
    """Load a check script as a module without adding its folder to the import path."""
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


check = load("check_review_record")
path_classes = load("check_path_classes")

HEAD = "a" * 40
OTHER = "b" * 40
MERGE_BASE = "c" * 40
TOKEN = "throwaway-" + "t" * 12
AUTHOR = "change-author"
REVIEWER = "round-reviewer"
PLANTED = "::error::planted"


def keel_config(*owners):
    return "[project]\nowners = " + json.dumps(owners) + "\n"


def marker(number=1, head=HEAD, base=MERGE_BASE, result="clean"):
    base_field = "" if base is None else f" base={base}"
    return f"<!-- keel-review round={number} head={head}{base_field} result={result} -->"


def pull_request(head=HEAD, base="main", author=AUTHOR):
    return {"number": 7, "head": {"sha": head}, "base": {"ref": base}, "user": {"login": author}}


def review(body=None, login=REVIEWER, state="COMMENTED", commit=HEAD, time="2026-12-22T10:00:00Z", **extra):
    item = {
        "user": None if login is None else {"login": login},
        "state": state,
        "commit_id": commit,
        "submitted_at": time,
        "body": marker() if body is None else body,
    }
    item.update(extra)
    return item


class Reply(io.BytesIO):
    """A reply or file that records the size of each read."""

    def __init__(self, data, sizes):
        super().__init__(data)
        self.sizes = sizes

    def read(self, size=-1):
        self.sizes.append(size)
        return super().read(size)


class Opener:
    """Serves the pull request, and one list of reviews per page, then empty pages.

    Records each request, its timeout and the size of each read.
    """

    def __init__(self, *pages, live=None):
        self.pages = list(pages)
        self.live = pull_request() if live is None else live
        self.requests = []
        self.timeouts = []
        self.sizes = []

    def open(self, request, timeout):
        self.timeouts.append(timeout)
        self.requests.append(request)
        if request.full_url == "https://api.github.com/repos/owner/name/pulls/7":
            reply = self.live
        else:
            reply = self.pages.pop(0) if self.pages else []
        if isinstance(reply, Exception):
            raise reply
        return Reply(reply if isinstance(reply, bytes) else json.dumps(reply).encode(), self.sizes)


class DecideTest(unittest.TestCase):
    def reason(self, reviews, allowlist=(REVIEWER,), author=AUTHOR):
        records = check.round_records(reviews, list(allowlist), author)
        return check.rejection(records, HEAD, MERGE_BASE)

    def test_clean_round_on_head_passes(self):
        self.assertIsNone(self.reason([review()]))

    def test_text_after_the_marker_line_is_allowed(self):
        self.assertIsNone(self.reason([review(marker() + "\r\nRound report")]))

    def test_login_case_is_ignored(self):
        self.assertIsNone(self.reason([review(login=REVIEWER.upper())]))
        self.assertIsNone(self.reason([review()], allowlist=(REVIEWER.upper(),)))

    def test_no_review_fails(self):
        self.assertIn("no round review", self.reason([]))

    def test_empty_allowlist_accepts_nothing(self):
        self.assertIsNotNone(self.reason([review()], allowlist=()))

    def test_identity_outside_the_allowlist_counts_for_nothing(self):
        self.assertIsNotNone(self.reason([review(login="stranger")]))

    def test_a_review_without_a_user_counts_for_nothing(self):
        self.assertIsNotNone(self.reason([review(login=None)]))

    def test_author_counts_for_nothing_even_when_listed(self):
        reviews = [review(login=AUTHOR)]
        self.assertIsNotNone(self.reason(reviews, allowlist=(AUTHOR, REVIEWER)))
        self.assertIsNotNone(self.reason(reviews, allowlist=(AUTHOR,), author=AUTHOR.upper()))

    def test_result_other_than_clean_fails(self):
        for result in ("not_clean", "stopped"):
            with self.subTest(result=result):
                self.assertIn(result, self.reason([review(marker(result=result))]))

    def test_round_on_another_head_fails(self):
        self.assertIn("head commit", self.reason([review(marker(head=OTHER), commit=OTHER)]))

    def test_marker_head_must_match_the_reviewed_commit(self):
        for commit in (OTHER, None):
            with self.subTest(commit=commit):
                self.assertIsNotNone(self.reason([review(commit=commit)]))
        self.assertIsNotNone(self.reason([review(marker(head=OTHER), commit=HEAD)]))

    def test_other_or_missing_merge_base_fails(self):
        for base in (OTHER, None):
            with self.subTest(base=base):
                self.assertIn("merge base", self.reason([review(marker(base=base))]))

    def test_latest_round_decides(self):
        early = "2026-12-22T09:00:00Z"
        late = "2026-12-22T11:00:00Z"
        clean_first = [review(time=early), review(marker(2, result="not_clean"), time=late)]
        clean_last = [review(marker(1, result="not_clean"), time=early), review(marker(2), time=late)]
        self.assertIsNotNone(self.reason(clean_first))
        self.assertIsNotNone(self.reason(clean_first[::-1]))
        self.assertIsNone(self.reason(clean_last))
        self.assertIsNone(self.reason(clean_last[::-1]))

    def test_latest_round_decides_when_it_covers_another_head_or_merge_base(self):
        late = "2026-12-22T11:00:00Z"
        for later in (
            review(marker(2, head=OTHER, result="not_clean"), commit=OTHER, time=late),
            review(marker(2, base=OTHER, result="not_clean"), time=late),
            review(marker(2, result="not_clean"), commit=OTHER, time=late),
        ):
            with self.subTest(body=later["body"]):
                self.assertIsNotNone(self.reason([review(), later]))

    def test_a_round_number_of_several_digits_counts(self):
        for number in (10, 100):
            with self.subTest(number=number):
                later = review(marker(number, result="not_clean"), time="2026-12-22T11:00:00Z")
                self.assertIn("not_clean", self.reason([review(marker(number - 1)), later]))

    def test_equal_times_keep_the_order_of_the_list(self):
        self.assertIsNotNone(self.reason([review(), review(marker(2, result="not_clean"))]))
        self.assertIsNone(self.reason([review(marker(1, result="not_clean")), review(marker(2))]))

    def test_later_reviews_without_a_marker_change_nothing(self):
        late = "2026-12-22T11:00:00Z"
        self.assertIsNone(self.reason([review(), review("", time=late), review("Fixed.", time=late)]))

    def test_later_round_of_a_stranger_changes_nothing(self):
        stranger = review(marker(2, result="not_clean"), login="stranger", time="2026-12-22T11:00:00Z")
        self.assertIsNone(self.reason([review(), stranger]))

    def test_only_submitted_comment_reviews_count(self):
        for state in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED", "commented"):
            with self.subTest(state=state):
                self.assertIsNotNone(self.reason([review(state=state)]))
        pending = review(state="PENDING")
        del pending["submitted_at"]
        self.assertIsNotNone(self.reason([pending]))

    def test_marker_must_be_the_whole_first_line(self):
        good = marker()
        for body in (
            "\n" + good,
            " " + good,
            "> " + good,
            good + " ",
            good + good,
            good.replace("round=1", "round=0"),
            good.replace("round=1", "round=\u0661"),
            good.replace(HEAD, HEAD[:7]),
            good.replace(HEAD, HEAD + "a"),
            good.replace(MERGE_BASE, MERGE_BASE[:7]),
            good.replace(MERGE_BASE, MERGE_BASE + "c"),
            good.replace(HEAD, HEAD.upper()),
            good.replace("result=clean", "result=clean result=clean"),
            good.replace("result=clean", "result=CLEAN"),
            good.replace("result=clean", "result=planted"),
            good.replace("keel-review", "keel-revieW"),
            good + "\u2028",
            "```\n" + good + "\n```",
            None,
        ):
            with self.subTest(body=body):
                item = review(time="2026-12-22T11:00:00Z")
                item["body"] = body
                self.assertIsNotNone(self.reason([item]))
                self.assertIsNone(self.reason([review(), item]))

    def test_malformed_review_cannot_be_decided(self):
        cases = [
            "text",
            None,
            review(user="name"),
            review(user={}),
            review(user={"login": 5}),
            review(state=None),
            review(body=5),
            review(commit=5),
            review(submitted_at=None),
            review(submitted_at="yesterday"),
            review(submitted_at="2026-12-22T10:00:00Z\n"),
            review(submitted_at="2026-12-22T10:00:00+02:00"),
        ]
        for item in cases:
            with self.subTest(item=item), self.assertRaises(check.CheckError):
                self.reason([review(), item])


class AllowlistTest(unittest.TestCase):
    CASES = (
        "",
        "# comment\n\n",
        "one\nTwo-2\n",
        "one\nONE\n",
        "ONE\none\n",
        "# \u00e9\n",
        "# a\tb\n",
        "@one\n",
        "-one\n",
        "one-\n",
        "a--b\n",
        "one # why\n",
        " one\n",
        "one\r\n",
        "\u00e9\n",
        "a" * 39 + "\n",
        "a" * 40 + "\n",
        "one\ttwo\n",
        "# " + "x" * 198 + "\n",
        "# " + "x" * 199 + "\n",
    )

    def test_agrees_with_the_parser_of_the_path_class_check(self):
        for text in self.CASES:
            with self.subTest(text=text[:50]):
                try:
                    expected = path_classes.parse_allowlist(text)
                except path_classes.CheckError:
                    with self.assertRaises(check.CheckError):
                        check.parse_allowlist(text)
                else:
                    self.assertEqual(check.parse_allowlist(text), expected)

    def test_the_committed_allowlist_parses(self):
        text = (HERE.parent / "review-allowlist.txt").read_text(encoding="ascii")
        self.assertEqual(check.parse_allowlist(text), path_classes.parse_allowlist(text))


class FetchTest(unittest.TestCase):
    def fetch(self, opener):
        return check.fetch_reviews("owner/name", 7, TOKEN, opener)

    def test_reads_every_page_until_an_empty_one(self):
        opener = Opener([review()], [review(), review()])
        self.assertEqual(len(self.fetch(opener)), 3)
        self.assertEqual(
            [request.full_url for request in opener.requests],
            [f"https://api.github.com/repos/owner/name/pulls/7/reviews?per_page=100&page={page}" for page in (1, 2, 3)],
        )
        self.assertEqual(opener.requests[0].get_header("Authorization"), "Bearer " + TOKEN)

    def test_too_many_pages_cannot_be_decided(self):
        self.assertEqual(len(self.fetch(Opener(*[[review()]] * (check.MAX_PAGES - 1)))), check.MAX_PAGES - 1)
        with self.assertRaises(check.CheckError):
            self.fetch(Opener(*[[review()]] * check.MAX_PAGES))

    def test_bad_replies_cannot_be_decided(self):
        url = "https://api.github.com/"
        for page in (
            b"{}",
            PLANTED.encode(),
            b"\xff" + PLANTED.encode(),
            b"[" * 200000,
            b"[" + b"1" * 5000 + b"]",
            b"[]" + b" " * check.PAGE_CAP_BYTES,
            urllib.error.HTTPError(url, 404, PLANTED, {}, io.BytesIO(PLANTED.encode())),
            urllib.error.URLError(PLANTED),
            TimeoutError(PLANTED),
            http.client.BadStatusLine(PLANTED),
            ValueError(PLANTED),
        ):
            with self.subTest(page=str(page)[:40]), self.assertRaises(check.CheckError) as caught:
                check.round_records(self.fetch(Opener(page)), [REVIEWER], AUTHOR)
            self.assertNotIn(TOKEN, str(caught.exception))
            self.assertNotIn(PLANTED, str(caught.exception))
            for decoder_message in ("Expecting value", "codec can't decode", "Exceeds the limit"):
                self.assertNotIn(decoder_message, str(caught.exception))

    def test_an_error_reply_is_closed(self):
        # With ResourceWarning shown, as under unittest, Python 3.14 names an unclosed error reply, with its status
        # reason, in a later warning.
        body = io.BytesIO()
        with self.assertRaises(check.CheckError):
            self.fetch(Opener(urllib.error.HTTPError("https://api.github.com/", 404, "Not Found", {}, body)))
        self.assertTrue(body.closed)

    def test_every_request_has_a_timeout(self):
        opener = Opener()
        self.fetch(opener)
        self.assertEqual(opener.timeouts, [check.TIMEOUT_SECONDS])
        self.assertGreater(check.TIMEOUT_SECONDS, 0)

    def test_no_read_exceeds_its_cap_by_more_than_one_byte(self):
        opener = Opener()
        self.fetch(opener)
        self.assertEqual(opener.sizes, [check.PAGE_CAP_BYTES + 1])
        sizes = []
        with mock.patch.object(check, "open", create=True, return_value=Reply(b"text", sizes)):
            self.assertEqual(check.read_capped("name", 4), b"text")
        self.assertEqual(sizes, [5])

    def test_redirect_is_refused(self):
        handler = check.NoRedirect()
        request = urllib.request.Request("https://api.github.com/x", headers={"Authorization": "Bearer " + TOKEN})
        self.assertIsNone(handler.redirect_request(request, None, 302, "Found", {}, "https://example.invalid/"))


class CapTest(unittest.TestCase):
    def test_the_caps_have_their_intended_values(self):
        self.assertEqual(check.EVENT_CAP_BYTES, 5 * 1024 * 1024)
        self.assertEqual(check.PAGE_CAP_BYTES, 32 * 1024 * 1024)
        self.assertEqual(check.ALLOWLIST_CAP_BYTES, 64 * 1024)
        self.assertEqual(check.CONFIG_CAP_BYTES, 64 * 1024)
        self.assertEqual(check.MAX_PAGES, 30)


class MainTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.event = {"pull_request": pull_request()}
        self.allowlist = REVIEWER + "\n"
        self.config = keel_config("someone", REVIEWER.upper())
        self.env = {"GITHUB_REPOSITORY": "owner/name", "GITHUB_TOKEN": TOKEN}

    def run_main(self, opener, merge_base=MERGE_BASE, missing=None):
        event = self.root / "event.json"
        event.write_text(self.event if isinstance(self.event, str) else json.dumps(self.event), encoding="utf-8")
        allowlist = self.root / "allowlist.txt"
        allowlist.write_text(self.allowlist, encoding="utf-8")
        config = self.root / "keel.toml"
        config.write_text(self.config, encoding="utf-8")
        if missing is not None:
            (self.root / missing).unlink()
        out = io.StringIO()
        with (
            mock.patch.dict(os.environ, self.env, clear=True),
            mock.patch.object(check.urllib.request, "build_opener", return_value=opener) as build,
            contextlib.redirect_stdout(out),
            contextlib.redirect_stderr(out),
        ):
            code = check.main([str(event), str(allowlist), str(config), merge_base])
        self.assertNotIn(TOKEN, out.getvalue())
        if build.called:
            self.assertEqual(build.call_args.args, (check.NoRedirect,))
        return code, out.getvalue()

    def test_logins_are_compared_without_regard_to_case(self):
        self.allowlist = REVIEWER.title() + "\n"
        self.assertEqual(self.run_main(Opener([review()]))[0], 0)

    def test_exit_codes(self):
        self.assertEqual(self.run_main(Opener([review()]))[0], 0)
        self.assertEqual(self.run_main(Opener([]))[0], 1)
        self.assertEqual(self.run_main(Opener(b"{}"))[0], 2)

    def test_a_round_by_the_author_is_not_accepted(self):
        self.event = {"pull_request": pull_request(author=REVIEWER)}
        code, out = self.run_main(Opener([review()], live=pull_request(author=REVIEWER)))
        self.assertEqual(code, 1)
        self.assertIn("other than the author", out)

    def test_an_allowlist_equal_to_the_keel_owners_is_accepted(self):
        self.config = keel_config(REVIEWER)
        self.assertEqual(self.run_main(Opener([review()]))[0], 0)

    def test_empty_allowlist_fails_and_says_so(self):
        self.allowlist = "# nobody\n"
        opener = Opener([review()], live=pull_request(head=OTHER))
        code, out = self.run_main(opener)
        self.assertEqual(code, 1)
        self.assertIn("lists no identity", out)
        # Nothing on GitHub can change this answer, so nothing is asked.
        self.assertEqual(opener.requests, [])

    def test_a_listed_identity_that_is_not_a_keel_owner_cannot_be_decided(self):
        self.allowlist = f"{REVIEWER}\noutsider\n"
        opener = Opener([review()])
        code, out = self.run_main(opener)
        self.assertEqual(code, 2)
        self.assertIn("not in project.owners", out)
        self.assertEqual(opener.requests, [])

    def test_bad_keel_config_cannot_be_decided(self):
        for config, reason in (
            (PLANTED, "not valid TOML"),
            ("a = " + "[" * 50000, "not valid TOML"),
            ("", "no list of owners"),
            ("project = 5\n", "no list of owners"),
            ("[project]\nowners = 5\n", "no list of owners"),
            (f'[project]\nowners = "{REVIEWER}"\n', "no list of owners"),
            (f'[project]\nowners = ["{REVIEWER}", 5]\n', "no list of owners"),
            (self.config + "#" * check.CONFIG_CAP_BYTES, "is larger than"),
        ):
            with self.subTest(config=config[:40]):
                self.config = config
                code, out = self.run_main(Opener([review()]))
                self.assertEqual(code, 2)
                self.assertIn(reason, out)
                self.assertNotIn(PLANTED, out)

    def test_bad_input_cannot_be_decided(self):
        good = self.event["pull_request"]
        number, commit = "number is not a positive integer", "head commit of the pull request is not a full hash"
        for event, reason in (
            (PLANTED, "not valid JSON"),
            ("[]", "is not an object"),
            ({}, "is not an object"),
            ({"pull_request": {**good, "number": "7"}}, number),
            ({"pull_request": {**good, "number": True}}, number),
            ({"pull_request": {**good, "number": 0}}, number),
            ({"pull_request": {**good, "head": None}}, commit),
            ({"pull_request": {**good, "head": {"sha": 5}}}, commit),
            ({"pull_request": {**good, "head": {"sha": "main"}}}, commit),
            ({"pull_request": {**good, "head": {"sha": HEAD[:7]}}}, commit),
            ({"pull_request": {**good, "head": {"sha": HEAD + "a"}}}, commit),
            ({"pull_request": {**good, "base": None}}, "no base branch"),
            ({"pull_request": {**good, "base": {"ref": 5}}}, "no base branch"),
            ({"pull_request": {**good, "base": {"ref": ""}}}, "no base branch"),
            ({"pull_request": {**good, "user": None}}, "no author login"),
            ({"pull_request": {**good, "user": {"login": 5}}}, "no author login"),
            ({"pull_request": {**good, "user": {"login": ""}}}, "no author login"),
            (json.dumps(self.event) + " " * check.EVENT_CAP_BYTES, "is larger than"),
        ):
            with self.subTest(event=str(event)[:200]):
                self.event = event
                code, out = self.run_main(Opener([review()]))
                self.assertEqual(code, 2)
                self.assertIn(reason, out)
                self.assertNotIn(PLANTED, out)

    def test_event_that_is_out_of_date_cannot_be_decided(self):
        for live in (pull_request(head=OTHER), pull_request(base="release"), pull_request(author="new-name")):
            with self.subTest(live=live):
                code, out = self.run_main(Opener([review()], live=live))
                self.assertEqual(code, 2)
                self.assertIn("changed since", out)

    def test_bad_pull_request_reply_cannot_be_decided(self):
        missing = urllib.error.HTTPError("https://api.github.com/", 404, "Not Found", {}, io.BytesIO())
        padded = json.dumps(pull_request()).encode() + b" " * check.EVENT_CAP_BYTES
        for live in (b"not json", [], {}, {**pull_request(), "user": None}, padded, missing):
            with self.subTest(live=str(live)[:40]):
                self.assertEqual(self.run_main(Opener([review()], live=live))[0], 2)

    def test_bad_arguments_and_environment_cannot_be_decided(self):
        for merge_base in ("main", MERGE_BASE + "c", MERGE_BASE + "\n" + OTHER):
            code, out = self.run_main(Opener([review()]), merge_base=merge_base)
            self.assertEqual(code, 2)
            self.assertIn("not one full hash", out)
        for allowlist, reason in (
            ("@bad\n", "not a GitHub login"),
            ("\u00e9\n", "not ASCII"),
            ("#\n" * check.ALLOWLIST_CAP_BYTES, "is larger than"),
        ):
            with self.subTest(allowlist=allowlist[:10]):
                self.allowlist = allowlist
                code, out = self.run_main(Opener([review()]))
                self.assertEqual(code, 2)
                self.assertIn(reason, out)
        self.allowlist = REVIEWER + "\n"
        for name, value in (
            ("GITHUB_REPOSITORY", ""),
            ("GITHUB_REPOSITORY", "owner/name/../x"),
            ("GITHUB_REPOSITORY", "owner/.."),
            ("GITHUB_TOKEN", ""),
            ("GITHUB_TOKEN", "a\nb"),
        ):
            with self.subTest(name=name, value=value), mock.patch.dict(self.env, {name: value}):
                code, out = self.run_main(Opener([review()]))
                self.assertEqual(code, 2)
                self.assertIn(f"{name} is ", out)
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(check.main([]), 2)
        self.assertIn("usage: ", err.getvalue())

    def test_missing_file_cannot_be_decided(self):
        for name in ("event.json", "allowlist.txt", "keel.toml"):
            with self.subTest(name=name):
                code, out = self.run_main(Opener([review()]), missing=name)
                self.assertEqual(code, 2)
                self.assertIn("a file could not be read", out)

    def test_unexpected_error_cannot_be_decided(self):
        code, out = self.run_main(Opener(RuntimeError(PLANTED)))
        self.assertEqual(code, 2)
        self.assertNotIn(PLANTED, out)

    def test_untrusted_text_is_not_printed(self):
        self.event["pull_request"]["body"] = PLANTED
        body = marker(result="not_clean") + "\n" + PLANTED
        _, out = self.run_main(Opener([review(body), review(PLANTED, login="stranger")]))
        self.assertNotIn(PLANTED, out)


class WorkflowTest(unittest.TestCase):
    """The settings of review-record.yml and its report step.

    For the step: which commit the script and its lists come from, which merge base the script
    is given, and what each ending of the script does to the job.
    """

    WORKFLOW = HERE.parent / "workflows" / "review-record.yml"
    ACCEPTED = 'print("Review record: accepted.")\n'
    NOT_ACCEPTED = 'import sys\nprint("Review record: not accepted.")\nsys.exit(1)\n'
    UNDECIDED = 'import sys\nprint("Review record: cannot decide.")\nsys.exit(2)\n'
    UNKNOWN_CODE = 'import sys\nprint("Review record: unknown.")\nsys.exit(3)\n'
    # The text before the script of the report step, without its `run: |` line, comments and the pinned commit of the
    # checkout action.
    SETTINGS = """
name: Review record

on:
  pull_request:
    types: [opened, synchronize, reopened, edited]
  pull_request_review:
    types: [submitted, edited, dismissed]

permissions:
  contents: read
  pull-requests: read

concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number }}
  cancel-in-progress: true

env:
  PYTHONDONTWRITEBYTECODE: "1"
  PYTHON_MIN: "3.11"

defaults:
  run:
    shell: bash

jobs:
  review-record:
    name: review record (report only)
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - uses: actions/checkout
        with:
          persist-credentials: false
          fetch-depth: 0
          ref: ${{ github.event.pull_request.head.sha }}
      - name: Assert the python3 version
        run: |
          python3 -I -c 'import os, re, sys
          expected = re.fullmatch(r"([0-9]+)[.]([0-9]+)", os.environ.get("PYTHON_MIN", ""))
          if expected is None:
              print("::error::PYTHON_MIN is not a MAJOR.MINOR version.")
              sys.exit(1)
          major, minor = int(expected[1]), int(expected[2])
          print("python3", sys.version.split()[0], "minimum", f"{major}.{minor}")
          if sys.version_info[:2] < (major, minor):
              print("::error::python3 is older than the minimum the harness scripts need.")
              sys.exit(1)'
      - name: Report the review record
        env:
          BASE_REF: ${{ github.event.pull_request.base.ref }}
          HEAD: ${{ github.event.pull_request.head.sha }}
          SCRIPT: .github/scripts/check_review_record.py
          ALLOWLIST: .github/review-allowlist.txt
          KEEL_CONFIG: .claude/keel.toml
          GITHUB_TOKEN: ${{ github.token }}
"""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("GIT")}
        self.env.update(
            GIT_CONFIG_GLOBAL=os.devnull,
            GIT_CONFIG_NOSYSTEM="1",
            GIT_AUTHOR_NAME="Test Author",
            GIT_AUTHOR_EMAIL="author@example.invalid",
            GIT_COMMITTER_NAME="Test Author",
            GIT_COMMITTER_EMAIL="author@example.invalid",
        )
        self.git("init", "-q", "-b", "main")
        text = self.WORKFLOW.read_text(encoding="utf-8")
        _, found, step = text.partition("      - name: Report the review record\n")
        self.assertTrue(found)
        # The step is the last of the file, so its script is all the text after this key.
        settings, found, script = step.partition("        run: |\n")
        self.assertTrue(found)
        self.paths = dict(re.findall(r"^ +(SCRIPT|ALLOWLIST|KEEL_CONFIG): (\S+)$", settings, re.MULTILINE))
        self.assertEqual(set(self.paths), {"SCRIPT", "ALLOWLIST", "KEEL_CONFIG"})
        self.step = textwrap.dedent(script)

    def git(self, *args, stdin=b""):
        done = subprocess.run(["git", *args], cwd=self.repo, env=self.env, input=stdin, capture_output=True, check=True)
        return done.stdout.decode().strip()

    def commit(self, *parents, script=None, allowlist="# nobody\n", config=keel_config(REVIEWER)):
        """Return a new commit that holds the script and its two lists, without those that are None."""
        self.git("read-tree", "--empty")
        texts = {"SCRIPT": script, "ALLOWLIST": allowlist, "KEEL_CONFIG": config}
        for key, text in texts.items():
            path = self.paths[key]
            if text is not None:
                blob = self.git("hash-object", "-w", "--stdin", stdin=text.encode())
                self.git("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}")
        links = [word for parent in parents for word in ("-p", parent)]
        return self.git("commit-tree", self.git("write-tree"), "-m", f"commit {len(parents)}", *links)

    def report(self, base, head, base_ref="main"):
        """Run the step for a pull request from head into base; return its exit code and output."""
        self.git("update-ref", "refs/remotes/origin/main", base)
        event = {"pull_request": pull_request(head=head)}
        (self.root / "event.json").write_text(json.dumps(event), encoding="utf-8")
        done = subprocess.run(
            ["bash", "--noprofile", "--norc", "-e", "-o", "pipefail", "-c", self.step],
            cwd=self.repo,
            env={
                **self.env,
                **self.paths,
                "BASE_REF": base_ref,
                "HEAD": head,
                "GITHUB_EVENT_PATH": str(self.root / "event.json"),
                "GITHUB_REPOSITORY": "owner/name",
                "GITHUB_STEP_SUMMARY": str(self.root / "summary.md"),
                "GITHUB_TOKEN": TOKEN,
                "RUNNER_TEMP": str(self.root),
            },
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotIn(TOKEN, done.stdout + done.stderr)
        return done.returncode, done.stdout

    def test_the_settings_of_the_workflow(self):
        """The triggers, permissions, values and steps that the other tests do not run."""
        lines = self.WORKFLOW.read_text(encoding="utf-8").splitlines()
        text = "\n".join(line for line in lines if not line.lstrip().startswith("#"))
        before, name, step = text.partition("      - name: Report the review record\n")
        settings = before + name + step.partition("        run: |\n")[0]
        settings = re.sub(r"(actions/checkout)@[0-9a-f]{40} # \S+", r"\1", settings)
        self.assertEqual(settings.strip(), self.SETTINGS.strip())

    def test_an_accepted_record_passes_without_a_warning(self):
        base = self.commit(script=self.ACCEPTED)
        code, out = self.report(base, self.commit(base))
        self.assertEqual(code, 0)
        self.assertNotIn("::", out)

    def test_a_missing_record_passes_with_a_warning(self):
        base = self.commit(script=self.NOT_ACCEPTED)
        code, out = self.report(base, self.commit(base))
        self.assertEqual(code, 0)
        self.assertIn("::warning::Review record: not accepted.", out)
        self.assertEqual((self.root / "summary.md").read_text(encoding="utf-8"), "Review record: not accepted.\n")

    def test_a_script_that_cannot_decide_or_crashes_fails_the_job(self):
        crashes = ("raise SystemExit(1)\n", "raise RuntimeError\n", "not python\n", "")
        for script in (self.UNDECIDED, self.UNKNOWN_CODE, *crashes):
            with self.subTest(script=script):
                base = self.commit(script=script)
                code, out = self.report(base, self.commit(base))
                self.assertNotEqual(code, 0)
                self.assertIn("::error::", out)
                self.assertNotIn("::warning::", out)

    def test_the_real_script_with_an_empty_allowlist_warns(self):
        base = self.commit(script=(HERE / "check_review_record.py").read_text(encoding="utf-8"))
        code, out = self.report(base, self.commit(base))
        self.assertEqual(code, 0)
        self.assertIn("::warning::Review record: not accepted: the reviewer allowlist lists no identity", out)

    def test_the_script_and_its_lists_come_from_the_base_commit(self):
        show = 'import sys\nprint("base", sys.flags.isolated, *(open(path).read().strip() for path in sys.argv[2:4]))\n'
        base = self.commit(script=show, allowlist="# base list\n", config="# base owners\n")
        head = self.commit(base, script=self.UNDECIDED, allowlist="# head list\n", config="# head owners\n")
        code, out = self.report(base, head)
        self.assertEqual(code, 0)
        self.assertIn("base 1 # base list # base owners", out)

    def test_the_script_and_its_lists_come_from_the_tip_when_it_is_ahead_of_the_merge_base(self):
        show = 'import sys\nprint("tip", *(open(path).read().strip() for path in sys.argv[2:4]), sys.argv[4])\n'
        for old_script in (self.UNDECIDED, None):
            with self.subTest(old_script=old_script):
                old = self.commit(script=old_script, allowlist="# old list\n", config="# old owners\n")
                tip = self.commit(old, script=show, allowlist="# tip list\n", config="# tip owners\n")
                head = self.commit(old, script=self.UNDECIDED, allowlist="# head list\n", config="# head owners\n")
                code, out = self.report(tip, head)
                self.assertEqual(code, 0)
                self.assertIn(f"tip # tip list # tip owners {old}\n", out)

    def test_the_script_of_the_head_runs_when_the_base_has_none(self):
        base = self.commit()
        code, out = self.report(base, self.commit(base, script=self.ACCEPTED))
        self.assertEqual(code, 0)
        self.assertIn("Review record: accepted.", out)

    def test_a_base_without_one_of_the_lists_fails_the_job(self):
        for missing in ("allowlist", "config"):
            with self.subTest(missing=missing):
                base = self.commit(script=self.ACCEPTED, **{missing: None})
                self.assertNotEqual(self.report(base, self.commit(base))[0], 0)

    def test_a_base_branch_name_that_is_not_one_fails_the_job(self):
        base = self.commit(script=self.ACCEPTED)
        head = self.commit(base)
        invalid, gone = "name is not valid", "not in the checkout"
        for name, reason in (("main~0", invalid), ("", invalid), ("gone", gone)):
            with self.subTest(name=name):
                code, out = self.report(base, head, base_ref=name)
                self.assertNotEqual(code, 0)
                self.assertIn(reason, out)

    def test_no_or_several_merge_bases_fail_the_job(self):
        # Keel's review script refuses a pull request without exactly one merge base.
        script = (HERE / "check_review_record.py").read_text(encoding="utf-8")
        root = self.commit(script=script)
        one, two = self.commit(root, script=script), self.commit(root, script=script, allowlist="# two\n")
        cases = {
            "several": (self.commit(one, two, script=script), self.commit(two, one, script=script)),
            "none": (root, self.commit(allowlist="# unrelated\n")),
        }
        for name, (base, head) in cases.items():
            with self.subTest(merge_bases=name):
                self.assertNotEqual(self.report(base, head)[0], 0)


if __name__ == "__main__":
    unittest.main()
