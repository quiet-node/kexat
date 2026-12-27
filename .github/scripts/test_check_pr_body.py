"""Tests for check_pr_body.py.

Each case writes an event JSON file and runs the check against commits in a temporary git
repository. The base commits carry a stub path-class classifier that reports the class
stored beside it, so the class derivation is tested without the real table.

Run: PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .github/scripts -p 'test_*.py'
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check_pr_body.py")
EM = chr(0x2014)
MARK = "TO" + "DO"
CLASSIFIER = ".github/scripts/check_path_classes.py"

QUESTIONS = [
    "Which TM threats (T-nn) and SEC controls does this touch, and does any score or claim change?",
    "What new input does it read, and where is the cap, the typed error and the corpus test?",
    "What secret does it hold, for how long, and in what type? Does any copy reach a log, error, file or crash report?",
    "Which guard did it add, and which did it leave unchanged? (Weakening a guard is not allowed; section 3 rule 3.)",
    "Which spike gates it, and has that spike passed?",
    "Which ADR authorises any behaviour that differs from the design?",
]

# A stand-in for the classifier: it checks the classify-mode arguments and the path list,
# then reports the class stored in .github/derived.txt under --root.
STUB = """import sys
from pathlib import Path
args = sys.argv[1:]
root = Path(args[args.index("--root") + 1])
if args[2:] != ["classify", "--paths-from", args[4], "-z"]:
    sys.exit(2)
paths = Path(args[4]).read_bytes().split(b"\\0")
value = (root / ".github/derived.txt").read_text().strip()
if value == "error" or b"docs/change.md" not in paths:
    print("error: refused", file=sys.stderr)
    sys.exit(1)
if value == "garbage":
    print("nonsense")
    sys.exit(0)
print("S0\\t-\\tdocs/change.md")
print("HIGHEST\\t" + value + "\\t-")
"""


def hermetic_env():
    """Return an environment that ignores the user's git configuration and hooks."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(
        {
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "Test Author",
            "GIT_AUTHOR_EMAIL": "author@example.invalid",
            "GIT_COMMITTER_NAME": "Test Author",
            "GIT_COMMITTER_EMAIL": "author@example.invalid",
            "LC_ALL": "C",
            "PYTHONDONTWRITEBYTECODE": "1",
        }
    )
    return env


ENV = hermetic_env()


LINK_A, LINK_B = "1" * 40, "2" * 40
GITLINK_PATH = "scripts/s"
GITMODULES = f'[submodule "s"]\n\tpath = {GITLINK_PATH}\n\turl = ./s\n\tignore = all\n'


class Repo:
    """A temporary repository whose commits are built from the index alone."""

    def __init__(self, root):
        self.root = root
        self.git("init", "-q", "-b", "main")

    def git(self, *args, stdin=None):
        return subprocess.run(
            ["git", "-c", "core.hooksPath=" + os.devnull, "-c", "commit.gpgsign=false",
             "-c", "core.ignorecase=false", "--literal-pathspecs", *args],
            cwd=self.root, env=ENV, input=stdin, capture_output=True, check=True,
        ).stdout

    def build(self, parent, changes):
        """Commit the parent's tree with the changes applied and return the new commit."""
        if parent:
            self.git("read-tree", parent)
        else:
            self.git("read-tree", "--empty")
        for path, data in changes.items():
            if data is None:
                self.git("rm", "--cached", "-q", "--", path)
                continue
            if isinstance(data, tuple):
                self.git("update-index", "--add", "--cacheinfo", f"160000,{data[1]},{path}")
                continue
            sha = self.git("hash-object", "-w", "--stdin", stdin=data.encode()).decode().strip()
            self.git("update-index", "--add", "--cacheinfo", f"100644,{sha},{path}")
        tree = self.git("write-tree").decode().strip()
        args = ["commit-tree", tree, "-m", "change"] + (["-p", parent] if parent else [])
        return self.git(*args).decode().strip()


def checklist(answers=None, style="- **{q}** {a}"):
    answers = answers or ["Answer %d is given." % number for number in range(1, 7)]
    return "\n".join(style.format(q=q, a=a) for q, a in zip(QUESTIONS, answers))


def with_answer(index, answer, cls="S2"):
    answers = ["Answer %d is given." % number for number in range(1, 7)]
    answers[index] = answer
    return f"Security class: {cls}\n\n" + checklist(answers) + "\n"


S2_BODY = "## Overview\n\nAdds the workflow.\n\nSecurity class: S2\n\n## Checklist\n\n" + checklist() + "\n"
NEXT_LINE = "Declared class: S3\n\n" + "\n\n".join(f"### {q}\n\nAnswer below the question." for q in QUESTIONS) + "\n"
TEMPLATE = (
    "## Security class\n\nDeclared class: <!-- S0, S1, S2 or S3 (AGENTS.md section 8) -->\n\n"
    "<!-- For S2 and S3, answer each question below. -->\n\n"
    + "\n".join("- " + q for q in QUESTIONS)
    + "\n\nA pull request that touches a harness path changes nothing else.\n"
)

# Each case: name, title, body, derived class ("S0" to "S3" or "absent"), expected exit code.
CASES = [
    ("S0 declared", "Fix a typo", "## Overview\n\nFixes a typo.\n\nSecurity class: S0\n", "S0", 0),
    ("Declared class form", "Fix a typo", "Declared class: S1\n", "S1", 0),
    ("class with a reason", "Fix a layout", "Security class: S1 (layout only)\n", "S1", 0),
    ("class with a reason and a final period", "Fix", "Security class: S1 (harness path: .claude/).\n", "S1", 0),
    ("class with a final period", "Fix", "Declared class: S0.\n", "S0", 0),
    ("class with trailing spaces", "Fix", "Declared class: S0   \n", "S0", 0),
    ("class with trailing words", "Fix", "Declared class: S0 because it is docs\n", "S0", 1),
    ("class with two reasons", "Fix", "Declared class: S0 (a) (b)\n", "S0", 1),
    ("class with text after the period", "Fix", "Declared class: S0 (a). More.\n", "S0", 1),
    ("class with a trailing comment", "Fix", "Declared class: S0 <!-- a note -->\n", "S0", 0),
    ("class hidden in a comment is not counted", "Fix", "Declared class: S0\n<!--\nSecurity class: S1\n-->\n",
     "S0", 0),
    ("S2 with every answer on the question line", "Add the workflow", S2_BODY, "S2", 0),
    ("S3 with answers below headed questions", "Add the workflow", NEXT_LINE, "S3", 0),
    ("S3 declared when the classifier is absent", "Add", NEXT_LINE, "absent", 0),
    ("S2 with CRLF line ends", "Add the workflow", S2_BODY.replace("\n", "\r\n"), "S2", 0),
    ("S2 with plain questions", "Add", "Security class: S2\n" + checklist(style="{q} {a}") + "\n", "S2", 0),
    ("S2 with an indented answer below a list item", "Add",
     "Security class: S2\n\n" + checklist(style="- {q}\n  {a}") + "\n", "S2", 0),
    ("n/a with a reason", "Add", with_answer(2, "N/A: no secret is held"), "S2", 0),
    ("generated with mid-sentence is not attribution", "Add",
     "Security class: S0\n\nThe keys are generated with getrandom.\n", "S0", 0),
    ("class in bold is not the line format", "Fix", "**Security class:** S1\n", "S1", 1),
    ("class in lower case", "Fix", "security class: S1\n", "S1", 1),
    ("class after a list marker", "Fix", "- Security class: S1\n", "S1", 1),
    ("class with leading space", "Fix", "  Security class: S1\n", "S1", 1),
    ("no class", "Add the workflow", "## Overview\n\nNo class here.\n", "S0", 1),
    ("null body", "Add the workflow", None, "S0", 1),
    ("empty body", "Add the workflow", "", "S0", 1),
    ("unfilled template", "Add", TEMPLATE, "S0", 1),
    ("class S4", "Add", "Security class: S4\n", "S0", 1),
    ("two classes", "Add", "Security class: S0\nDeclared class: S0\n", "S0", 1),
    ("class with two values", "Add", "Security class: S0 or S1\n", "S0", 1),
    ("class mentioned in prose only", "Add", "This is an S0 change.\n", "S0", 1),
    ("declared below derived", "Add", "Security class: S1\n", "S2", 1),
    ("declared above derived", "Add", S2_BODY, "S0", 1),
    ("S2 declared when the classifier is absent", "Add", S2_BODY, "absent", 1),
    ("S0 declared with S2 derived and no checklist", "Add", "Security class: S0\n", "S2", 1),
    ("S2 without the checklist", "Add", "Security class: S2\n", "S2", 1),
    ("S3 with only the parenthetical after question 4", "Add",
     "Security class: S3\n\n" + "\n".join(q if i == 3 else q + " Answer is given." for i, q in enumerate(QUESTIONS))
     + "\n", "S3", 1),
    ("S2 with a question repeated", "Add", S2_BODY + "- " + QUESTIONS[0] + " Again here.\n", "S2", 1),
    ("closing paragraph does not answer question 6", "Add",
     with_answer(5, "") + "\nA pull request that touches a harness path changes nothing else.\n", "S2", 1),
    ("placeholder x", "Add", with_answer(0, "x"), "S2", 1),
    ("placeholder dash", "Add", with_answer(1, "-"), "S2", 1),
    ("placeholder TBD", "Add", with_answer(2, "TBD"), "S2", 1),
    ("placeholder to-do marker", "Add", with_answer(3, MARK + ": fill in later"), "S2", 1),
    ("n/a alone", "Add", with_answer(4, "n/a"), "S2", 1),
    ("n/a with too short a reason", "Add", with_answer(4, "N/A, nothing here"), "S2", 1),
    ("answer repeats the question", "Add", with_answer(4, "Which spike gates it"), "S2", 1),
    ("single character answer", "Add", with_answer(5, "a"), "S2", 1),
    ("attribution footer", "Add", "Security class: S0\n\nGenerated with a coding tool\n", "S0", 1),
    ("attribution after a symbol", "Add", "Security class: S0\n\n\U0001F916 Generated with a tool\n", "S0", 1),
    ("attribution in bold", "Add", "Security class: S0\n\n**Generated by** a tool\n", "S0", 1),
    ("co-author line", "Add", "Security class: S0\n\nCo-Authored-By: Bot <bot@example.invalid>\n", "S0", 1),
    ("attribution in the title", "Generated with a tool", "Security class: S0\n", "S0", 1),
    ("em dash in the body", "Add", f"Security class: S0\n\nA {EM} B\n", "S0", 1),
    ("em dash in the title", f"Add {EM} now", "Security class: S0\n", "S0", 1),
]


# Derives S3 only when the gitlink is among the changed paths.
GITLINK_STUB = f"""import sys
from pathlib import Path
paths = Path(sys.argv[-2]).read_bytes().split(b"\\0")
print("HIGHEST\\t" + ("S3" if b"{GITLINK_PATH}" in paths else "S0") + "\\t-")
"""


class CheckPrBodyTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        root = Path(cls.tmp.name)
        (root / "repo").mkdir()
        cls.repo = Repo(root / "repo")
        cls.event = root / "event.json"
        cls.bases = {"absent": cls.repo.build(None, {"README.md": "# Kexat\n"})}
        for value in ("S0", "S1", "S2", "S3", "error", "garbage"):
            cls.bases[value] = cls.repo.build(
                cls.bases["absent"], {CLASSIFIER: STUB, ".github/derived.txt": value + "\n"}
            )
        cls.heads = {key: cls.repo.build(base, {"docs/change.md": "x\n"}) for key, base in cls.bases.items()}

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def run_check(self, *args):
        result = subprocess.run(
            [sys.executable, "-I", str(CHECK), *args], cwd=self.repo.root, env=ENV, capture_output=True, timeout=120,
        )
        return result.returncode, (result.stdout + result.stderr).decode("utf-8", "replace")

    def check(self, title, body, derived="S0", head=None):
        self.event.write_text(json.dumps({"pull_request": {"title": title, "body": body}}), encoding="utf-8")
        return self.run_check(str(self.event), self.bases[derived], head or self.heads[derived])

    def gitlink_cases(self, parent):
        """Return (name, old commit, new commit) for a gitlink added, changed and removed, with the
        work tree's .gitmodules telling git to ignore it."""
        linked = self.repo.build(parent, {GITLINK_PATH: ("gitlink", LINK_A)})
        cases = (
            ("added", parent, linked),
            ("changed", linked, self.repo.build(linked, {GITLINK_PATH: ("gitlink", LINK_B)})),
            ("removed", linked, self.repo.build(linked, {GITLINK_PATH: None})),
        )
        modules = Path(self.repo.root, ".gitmodules")
        modules.write_text(GITMODULES, encoding="utf-8")
        self.addCleanup(modules.unlink)
        return cases

    def test_cases(self):
        for name, title, body, derived, expected in CASES:
            with self.subTest(name):
                code, output = self.check(title, body, derived)
                self.assertEqual(code, expected, output)

    def test_git_error_is_not_printed_as_a_runner_command(self):
        # git quotes a bad config value, line break included, in its error text.
        config = Path(self.repo.root, ".git", "config")
        original = config.read_bytes()
        self.addCleanup(config.write_bytes, original)
        config.write_bytes(original + b'[core]\n\tcompression = "bad\\n##[add-mask]x"\n')
        code, output = self.check("chore: x", "", "S0")
        self.assertEqual(code, 2, output)
        self.assertIn("git rev-parse failed: ", output)
        self.assertIn("add-mask]x", output)
        self.assertNotIn("##[", output)
        self.assertEqual(len(output.splitlines()), 1, output)

    def test_each_missing_question_fails(self):
        for index in range(6):
            with self.subTest(index=index):
                lines = checklist().split("\n")
                del lines[index]
                code, output = self.check("Add", "Security class: S2\n\n" + "\n".join(lines) + "\n", "S2")
                self.assertEqual(code, 1, output)

    def test_each_empty_answer_fails(self):
        for index in range(6):
            with self.subTest(index=index):
                code, output = self.check("Add", with_answer(index, "", "S3"), "S3")
                self.assertEqual(code, 1, output)

    def test_answer_formatting_only_is_empty(self):
        code, output = self.check("Add", with_answer(5, "**  **"), "S2")
        self.assertEqual(code, 1, output)

    def test_class_comes_from_the_base_tip_classifier(self):
        head = self.repo.build(self.bases["S2"], {"docs/change.md": "x\n", ".github/derived.txt": "S0\n",
                                                  CLASSIFIER: "print('HIGHEST\\tS0\\t-')\n"})
        code, output = self.check("Add", "Security class: S0\n", "S2", head)
        self.assertEqual(code, 1, output)
        code, output = self.check("Add", S2_BODY, "S2", head)
        self.assertEqual(code, 0, output)

    def test_gitmodules_cannot_hide_a_gitlink(self):
        parent = self.repo.build(self.bases["absent"], {CLASSIFIER: GITLINK_STUB})
        for name, old, new in self.gitlink_cases(parent):
            with self.subTest(name):
                # The second file keeps the path list non-empty when git drops the gitlink.
                head = self.repo.build(new, {"docs/change.md": "x\n"})
                self.event.write_text(
                    json.dumps({"pull_request": {"title": "Add", "body": "Security class: S0\n"}}), encoding="utf-8"
                )
                code, output = self.run_check(str(self.event), old, head)
                self.assertEqual(code, 1, output)
                self.assertIn("derived class S3", output)

    def test_absent_classifier_is_reported(self):
        code, output = self.check("Add", NEXT_LINE, "absent")
        self.assertEqual(code, 0, output)
        self.assertIn("derived class S3", output)

    def test_classifier_error_exits_2(self):
        for derived in ("error", "garbage"):
            with self.subTest(derived):
                code, output = self.check("Add", "Security class: S0\n", derived)
                self.assertEqual(code, 2, output)

    def test_forged_log_line_is_escaped(self):
        code, output = self.check("Add", "Security class: S0\n::notice::forged\nGenerated with ::notice::x\n")
        self.assertEqual(code, 1, output)
        self.assertNotIn("\n::notice::", output)

    def test_malformed_events_exit_2(self):
        cases = [
            ("not JSON", b"{not json"),
            ("not UTF-8", b"\xff\xfe"),
            ("not an object", b"[]"),
            ("no pull request", json.dumps({"push": {}}).encode()),
            ("pull request not an object", json.dumps({"pull_request": "x"}).encode()),
            ("body not a string", json.dumps({"pull_request": {"title": "Add", "body": 5}}).encode()),
            ("title not a string", json.dumps({"pull_request": {"title": None, "body": "Declared class: S0"}}).encode()),
            ("deep nesting", b"[" * 100000 + b"]" * 100000),
            ("oversized file", b" " * (5 << 20) + b"{}"),
            ("oversized body",
             json.dumps({"pull_request": {"title": "Add", "body": "Declared class: S0\n" + "x" * 131072}}).encode()),
        ]
        for name, data in cases:
            with self.subTest(name):
                self.event.write_bytes(data)
                code, output = self.run_check(str(self.event), self.bases["S0"], self.heads["S0"])
                self.assertEqual(code, 2, output)

    def test_missing_event_file_exits_2(self):
        code, output = self.run_check(str(self.event) + ".missing", self.bases["S0"], self.heads["S0"])
        self.assertEqual(code, 2, output)

    def test_unknown_base_exits_2(self):
        self.event.write_text(json.dumps({"pull_request": {"title": "Add", "body": "Declared class: S0"}}))
        code, output = self.run_check(str(self.event), "0" * 40, self.heads["S0"])
        self.assertEqual(code, 2, output)

    def test_leading_dash_argument_exits_2(self):
        self.event.write_text(json.dumps({"pull_request": {"title": "Add", "body": "Declared class: S0"}}))
        code, output = self.run_check(str(self.event), "--all", self.heads["S0"])
        self.assertEqual(code, 2, output)

    def test_wrong_argument_count_exits_2(self):
        code, output = self.run_check(str(self.event))
        self.assertEqual(code, 2, output)


if __name__ == "__main__":
    unittest.main()
