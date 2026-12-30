"""Tests for check_review_record.py: the decision on built records, and whole runs against a stand-in for gh."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_review_record as check  # noqa: E402

SCRIPT = Path(check.__file__).resolve()
HEAD, OTHER, BASE = "a" * 40, "b" * 40, "c" * 40
ALLOWED = ["Reviewer"]
STATEMENT = "Decision: the change touches no cryptography."
NO_FINDING = "- Blocking findings: none. A blocking internal finding blocks build and release (ADR 0042)."


def marker(result="clean", head=HEAD, base=BASE, number=1):
    return f"<!-- keel-review round={number} head={head} base={base} result={result} -->"


def review(body=None, login="reviewer", commit=HEAD, state="COMMENTED", at="2026-01-01T10:00:00Z"):
    return {"login": login, "body": marker() + "\nText" if body is None else body, "commit": commit, "state": state, "at": at}


def comment(body, login="reviewer", at="2026-01-01T11:00:00Z"):
    return {"login": login, "body": body, "at": at}


def decision(head=HEAD, line=STATEMENT, heading="## Cryptography decision", **kwargs):
    return comment(f"{heading}\n\nPull request: #1\nReviewed commit: `{head}`\n\n{line}\nReason: none.", **kwargs)


def record(line=NO_FINDING, **kwargs):
    return decision(line=line, heading="## Cryptography review record", **kwargs)


def ruling(covers, head=HEAD, at="2026-01-01T12:00:00Z", **kwargs):
    lines = "\n".join(f"Covers: {item}" for item in covers)
    return comment(f"## Maintainer ruling to merge\n\nHead commit: `{head}`\n{lines}\n", at=at, **kwargs)


def problems(reviews=(), comments=(), derived=0):
    return check.problems(HEAD, BASE, derived, ALLOWED, list(reviews), list(comments))


class Round(unittest.TestCase):
    def test_a_clean_round_on_the_head_passes(self):
        self.assertEqual(problems([review()]), [])
        self.assertEqual(problems([review(marker() + "\r\nText")]), [])
        self.assertEqual(problems([review(marker("not_clean"), at="2026-01-01T09:00:00Z"), review()]), [])

    def test_no_counted_round_fails(self):
        cases = {
            "no review": [],
            "another login": [review(login="stranger")],
            "no login": [review(login=None)],
            "marker quoted": [review("> " + marker())],
            "marker below the first line": [review("Text\n" + marker())],
            "no body": [review(body="")],
        }
        for name, reviews in cases.items():
            with self.subTest(name):
                self.assertEqual(len(problems(reviews)), 1)

    def test_a_round_that_does_not_match_fails(self):
        cases = {
            "not clean": review(marker("not_clean")),
            "stopped with no ruling": review(marker("stopped")),
            "marker of another head": review(marker(head=OTHER)),
            "review on another commit": review(commit=OTHER),
            "another merge base": review(marker(base=OTHER)),
            "no merge base": review(f"<!-- keel-review round=1 head={HEAD} result=clean -->"),
            "text after the marker": review(marker() + " clean"),
            "unknown result": review(marker("passed")),
            "dismissed": review(state="DISMISSED"),
            "pending": review(state="PENDING"),
        }
        for name, item in cases.items():
            with self.subTest(name):
                self.assertEqual(len(problems([item])), 1)

    def test_the_newest_round_decides(self):
        late = "2026-01-01T10:30:00Z"
        for body in (marker("not_clean", number=2), marker("stopped", number=2), marker(head=OTHER), "<!-- keel-review broken -->"):
            with self.subTest(body):
                self.assertEqual(len(problems([review(body, at=late), review()])), 1)

    def test_of_two_rounds_in_one_second_the_later_one_decides(self):
        self.assertEqual(len(problems([review(), review(marker("not_clean", number=2))])), 1)

    def test_other_reviews_after_the_round_change_nothing(self):
        late = "2026-01-01T10:30:00Z"
        self.assertEqual(problems([review(), review("Thanks", at=late), review(marker("not_clean"), login="stranger", at=late)]), [])

    def test_a_comment_is_no_round(self):
        self.assertEqual(len(problems(comments=[comment(marker())])), 1)


class Cryptography(unittest.TestCase):
    def with_round(self, *comments, derived=3):
        return problems([review()], comments, derived)

    def test_only_class_s3_needs_a_decision(self):
        for derived in (0, 1, 2):
            self.assertEqual(self.with_round(derived=derived), [])
        self.assertEqual(len(self.with_round()), 1)

    def test_a_statement_or_a_record_with_no_blocking_finding_passes(self):
        for item in (decision(), record(), record(line="- Blocking findings: none.")):
            self.assertEqual(self.with_round(item), [])

    def test_a_decision_that_does_not_count_fails(self):
        cases = {
            "another login": decision(login="stranger"),
            "another head": decision(head=OTHER),
            "short head": decision(head=HEAD[:12]),
            "heading quoted": comment("> " + decision()["body"]),
            "two heads": decision(line=f"{STATEMENT}\nReviewed commit: `{OTHER}`"),
            "statement without its sentence": decision(line="Decision: unclear."),
            "statement in a record": record(line=STATEMENT),
            "blocking finding": record(line="- Blocking findings: F1, a nonce can repeat."),
            "words after none": record(line="- Blocking findings: none of them is closed."),
            "two lines on findings": record(line=NO_FINDING + "\n- Blocking findings: F1."),
        }
        for name, item in cases.items():
            with self.subTest(name):
                self.assertEqual(len(self.with_round(item)), 1)

    def test_the_newest_decision_decides(self):
        late = "2026-01-01T11:30:00Z"
        self.assertEqual(len(self.with_round(record(line="- Blocking findings: F1.", at=late), decision())), 1)
        self.assertEqual(self.with_round(record(line="- Blocking findings: F1."), record(at=late)), [])

    def test_a_statement_closes_no_blocking_finding(self):
        blocked = record(head=OTHER, line="- Blocking findings: F1.")
        late = decision(at="2026-01-01T11:30:00Z")
        self.assertEqual(len(self.with_round(blocked, late)), 1)
        other_heading = decision(line="- Blocking findings: F1.", heading="## Cryptography review record (round 2)")
        self.assertEqual(len(self.with_round(other_heading, late)), 1)
        ruled = ruling([check.COVERS_CRYPTOGRAPHY])
        self.assertEqual(self.with_round(record(line="- Blocking findings: F1."), late, ruled), [])
        self.assertEqual(len(self.with_round(blocked, late, ruled)), 1, "a ruling covers no record of another head")

    def test_a_newer_decision_with_another_heading_fails(self):
        for heading in ("## Cryptography review record (round 2)", "## cryptography review record"):
            with self.subTest(heading):
                self.assertEqual(len(self.with_round(record(), decision(line=NO_FINDING, heading=heading, at="2026-01-01T11:30:00Z"))), 1)

    def test_a_decision_once_posted_is_needed_for_every_later_head(self):
        self.assertEqual(len(self.with_round(decision(head=OTHER), derived=0)), 1)
        self.assertEqual(self.with_round(decision(), derived=0), [])


class Ruling(unittest.TestCase):
    stopped = review(marker("stopped"))
    blocked = record(line="- Blocking findings: F1.")

    def test_a_ruling_covers_only_what_it_names(self):
        both = [check.COVERS_ROUND, check.COVERS_CRYPTOGRAPHY]
        self.assertEqual(problems([self.stopped], [ruling(both[:1])]), [])
        self.assertEqual(problems([review()], [self.blocked, ruling(both[1:])], 3), [])
        self.assertEqual(problems([self.stopped], [self.blocked, ruling(both)], 3), [])
        self.assertEqual(len(problems([self.stopped], [self.blocked, ruling(both[:1])], 3)), 1)
        self.assertEqual(len(problems([self.stopped], [self.blocked, ruling(both[1:])], 3)), 1)
        self.assertEqual(len(problems([self.stopped], [ruling([])])), 1)

    def test_a_ruling_that_does_not_count_fails(self):
        covers = [check.COVERS_ROUND]
        cases = {
            "another login": ruling(covers, login="stranger"),
            "another head": ruling(covers, head=OTHER),
            "older than the round": ruling(covers, at="2026-01-01T09:00:00Z"),
            "quoted": comment("> " + ruling(covers)["body"], at="2026-01-01T12:00:00Z"),
        }
        for name, item in cases.items():
            with self.subTest(name):
                self.assertEqual(len(problems([self.stopped], [item])), 1)

    def test_a_ruling_covers_a_sixth_round_that_ended_not_clean(self):
        """Keel starts at round 1 again after a clean round, so the sixth round of a pull request can end not_clean."""
        rounds = [review(marker("not_clean" if number != 3 else "clean", number=number)) for number in (1, 2, 3, 1, 2, 3)]
        rounds[-1] = review(marker("not_clean", number=3))
        ruled = ruling([check.COVERS_ROUND])
        self.assertEqual(problems(rounds, [ruled]), [])
        self.assertEqual(len(problems(rounds)), 1)
        self.assertEqual(len(problems(rounds[1:], [ruled])), 1)
        self.assertEqual(len(problems([review(marker(), login="stranger")] + rounds[1:], [ruled])), 1)

    def test_a_ruling_replaces_no_missing_record(self):
        item = ruling([check.COVERS_ROUND, check.COVERS_CRYPTOGRAPHY])
        self.assertEqual(len(problems([], [item])), 1)
        self.assertEqual(len(problems([review(marker("not_clean"))], [item])), 1)
        self.assertEqual(len(problems([review()], [item], 3)), 1)
        self.assertEqual(len(problems([review()], [decision(head=OTHER), item], 3)), 1)


GH = """#!{python}
import json, sys
from pathlib import Path
path = sys.argv[-1]
data = json.loads(Path({data!r}).read_text())
if path not in data:
    sys.exit(1)
print(data[path])
"""


class WholeRun(unittest.TestCase):
    """The script as CI starts it, in a temporary repository, with a stand-in for gh first in PATH."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.repo = self.root / "repo"
        (self.repo / ".github/scripts").mkdir(parents=True)
        for path in SCRIPT.parent.glob("*.py"):
            if not path.name.startswith("test_"):
                (self.repo / ".github/scripts" / path.name).write_bytes(path.read_bytes())
        for name in ("path-classes.txt", "CODEOWNERS"):
            (self.repo / ".github" / name).write_bytes((SCRIPT.parents[1] / name).read_bytes())
        (self.repo / ".github/review-allowlist.txt").write_text("# Reviewers\nreviewer\n")
        self.git("init", "-q", "-b", "main")
        self.base = self.commit("base")
        (self.repo / "README.md").write_text("changed\n")
        self.head = self.commit("head")
        gh = self.root / "bin/gh"
        gh.parent.mkdir()
        gh.write_text(GH.format(python=sys.executable, data=str(self.root / "data.json")))
        gh.chmod(0o755)

    def git(self, *args):
        env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1", GIT_AUTHOR_NAME="T", GIT_AUTHOR_EMAIL="t@example.invalid",
                   GIT_COMMITTER_NAME="T", GIT_COMMITTER_EMAIL="t@example.invalid")
        return subprocess.run(["git", *args], cwd=self.repo, env=env, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, title):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", title)
        return self.git("rev-parse", "HEAD")

    def run_check(self, reviews=(), comments=(), number="7", drop=None):
        data = {
            "repos/o/r/pulls/7/reviews?per_page=100": "\n".join(json.dumps(item) for item in reviews),
            "repos/o/r/issues/7/comments?per_page=100": "\n".join(json.dumps(item) for item in comments),
        }
        data.pop(drop, None)
        (self.root / "data.json").write_text(json.dumps(data))
        env = dict(os.environ, PATH=f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}", GITHUB_REPOSITORY="o/r")
        return subprocess.run([sys.executable, "-I", str(self.repo / ".github/scripts/check_review_record.py"), number, self.base, self.head],
                              cwd=self.repo, env=env, capture_output=True, text=True)

    def clean(self):
        return review(marker(head=self.head, base=self.base), commit=self.head)

    def test_green_after_a_clean_round_and_red_before(self):
        result = self.run_check([self.clean()])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.run_check().returncode, 1)

    def test_class_s3_comes_from_the_changed_paths(self):
        (self.repo / ".github/workflows").mkdir()
        (self.repo / ".github/workflows/new.yml").write_text("name: New\n")
        self.head = self.commit("workflow")
        self.assertEqual(self.run_check([self.clean()]).returncode, 1)
        self.assertEqual(self.run_check([self.clean()], [decision(head=self.head)]).returncode, 0)

    def test_what_cannot_be_read_fails(self):
        for path in ("repos/o/r/pulls/7/reviews?per_page=100", "repos/o/r/issues/7/comments?per_page=100"):
            with self.subTest(path):
                self.assertEqual(self.run_check([self.clean()], drop=path).returncode, 2)
        self.assertEqual(self.run_check([self.clean()], number="7/../8").returncode, 2)

    def test_an_empty_or_missing_allowlist_fails(self):
        allowlist = self.repo / ".github/review-allowlist.txt"
        allowlist.write_text("# nobody\n")
        self.assertEqual(self.run_check([self.clean()]).returncode, 1)
        allowlist.unlink()
        self.assertEqual(self.run_check([self.clean()]).returncode, 2)


if __name__ == "__main__":
    unittest.main()
