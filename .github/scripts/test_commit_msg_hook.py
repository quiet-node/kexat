"""Tests for the git hook .claude/hooks/commit-msg, with commits made by git itself in a temporary repository."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
HOOK = SCRIPTS.parents[1] / ".claude" / "hooks" / "commit-msg"
SIGN_OFF = "\n\nSigned-off-by: Test Author <author@example.invalid>"
GOOD = "docs: add a line" + SIGN_OFF
# Made up, and split so that this file holds no token itself.
TOKEN = "ghp_" + "a1B2c3D4e5F6g7H8i9J0" + "k1L2m3N4o5P6q7R8"
EM_DASH = chr(0x2014)


class CommitMsgHookTest(unittest.TestCase):
    def setUp(self):
        """Make a repository that holds the check scripts and one commit, with the hook installed as a clone does it."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root, self.scratch = Path(folder.name, "repo"), Path(folder.name, "scratch")
        self.scratch.mkdir()
        shutil.copytree(SCRIPTS, self.root / ".github/scripts", ignore=shutil.ignore_patterns("test_*", "__pycache__"))
        self.env = {
            **{key: value for key, value in os.environ.items() if not key.startswith("GIT_")},
            "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_EDITOR": "true", "LC_ALL": "C", "TMPDIR": str(self.scratch),
            "GIT_AUTHOR_NAME": "Test Author", "GIT_AUTHOR_EMAIL": "author@example.invalid",
            "GIT_COMMITTER_NAME": "Test Author", "GIT_COMMITTER_EMAIL": "author@example.invalid",
        }
        self.git("init", "-q", "-b", "main")
        self.write("notes.md", "one\n")
        self.git("commit", "-q", "-m", GOOD)
        hooks = self.root / ".git/hooks"
        hooks.mkdir(exist_ok=True)
        shutil.copy(HOOK, hooks)
        self.git("config", "core.hooksPath", str(hooks))

    def git(self, *args, check=True):
        """Run git in the repository and return the finished process."""
        return subprocess.run(["git", *args], cwd=self.root, env=self.env, capture_output=True, text=True, check=check, timeout=120)

    def write(self, name, text):
        """Write a file and stage it."""
        self.root.joinpath(name).write_text(text, encoding="utf-8")
        self.git("add", "-A")

    def objects(self):
        """List the objects of the repository."""
        return set(self.git("cat-file", "--batch-all-objects", "--batch-check=%(objectname)").stdout.split())

    def refused(self, *args):
        """Run a commit that the hook must refuse and return what it printed. It leaves no commit, no object and no file behind."""
        head, objects = self.git("rev-parse", "HEAD").stdout, self.objects()
        result = self.git("commit", *args, check=False)
        self.assertNotEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.git("rev-parse", "HEAD").stdout, head)
        commits = [oid for oid in self.objects() - objects if self.git("cat-file", "-t", oid).stdout == "commit\n"]
        self.assertEqual(commits, [])
        self.assertEqual(list(self.scratch.iterdir()), [])
        return result.stdout + result.stderr

    def test_a_commit_within_the_rules_is_made(self):
        self.write("notes.md", "one\ntwo\n")
        self.git("commit", "-q", "-m", GOOD)
        self.assertEqual(self.git("show", "HEAD:notes.md").stdout, "one\ntwo\n")
        self.assertEqual(list(self.scratch.iterdir()), [])

    def test_a_message_against_the_rules_is_refused(self):
        self.write("notes.md", "one\ntwo\n")
        for name, message, reason in (
            ("no sign-off", "docs: add a line", "no Signed-off-by trailer"),
            ("sign-off of another person", GOOD.replace("Test Author", "Other Person").replace("author@", "other@"), "no Signed-off-by trailer"),
            ("text after the title", "docs: add a line\n\nWhy it is there." + SIGN_OFF, "is not a Signed-off-by trailer"),
            ("line that git keeps although it looks like a comment", "docs: add a line\n\n# Why it is there." + SIGN_OFF, "is not a Signed-off-by trailer"),
            ("attribution", GOOD + "\nCo-Authored-By: Tool <tool@example.invalid>", "Co-Authored-By"),
            ("em dash", GOOD.replace("a line", EM_DASH), "em dash"),
        ):
            with self.subTest(name):
                self.assertIn(reason, self.refused("-m", message))

    def test_the_lines_that_git_adds_for_the_editor_are_no_message(self):
        """The status comments, and with -v the diff, which an editor shows and git takes out again."""
        self.write("notes.md", "one\ntwo\n")
        self.git("-c", "core.editor=true", "commit", "-q", "-e", "-v", "-m", GOOD)
        self.assertEqual(self.git("log", "-1", "--format=%B").stdout.strip(), GOOD)

    def test_an_added_line_against_the_rules_is_refused(self):
        self.write("notes.md", f"one\n{EM_DASH}\n")
        self.assertIn("lint_text.py stopped it", self.refused("-m", GOOD))

    def test_a_secret_is_refused_and_not_shown(self):
        """A staged one, one that only `-a` stages, and one in the title, which another check would print."""
        self.write("notes.md", f"one\n{TOKEN}\n")
        shown = [self.refused("-m", GOOD)]
        self.git("reset", "-q", "--hard")
        self.root.joinpath("notes.md").write_text(f"one\n{TOKEN}\n", encoding="utf-8")
        shown.append(self.refused("-a", "-m", GOOD))
        self.git("reset", "-q", "--hard")
        self.write("notes.md", "one\ntwo\n")
        shown.append(self.refused("-m", f"docs: add {TOKEN}"))
        for text in shown:
            self.assertIn("check_secrets.py stopped it", text)
            self.assertNotIn(TOKEN[:12], text)

    def test_a_merge_is_judged_by_its_own_lines(self):
        """A commit that the other branch brings in is not judged again, in a file with a conflict too, and a line that the merge itself adds is."""
        self.git("switch", "-q", "-c", "other")
        self.write("other.md", f"{EM_DASH}\n")
        self.write("notes.md", f"one\n{EM_DASH}\n")
        self.git("commit", "-q", "--no-verify", "-m", "a message without a sign-off")
        self.git("switch", "-q", "main")
        self.write("notes.md", "one\ntwo\n")
        self.git("commit", "-q", "-m", GOOD)
        self.assertIn("CONFLICT", self.git("merge", "other", check=False).stdout)
        self.write("notes.md", f"one\ntwo\n{EM_DASH}\n{TOKEN}\n")
        self.assertIn("check_secrets.py stopped it", self.refused("-m", GOOD))
        self.write("notes.md", f"one\ntwo\n{EM_DASH}\n")
        self.git("commit", "-q", "-m", GOOD)
        self.assertEqual(len(self.git("rev-list", "--parents", "-1", "HEAD").stdout.split()), 3)

    def test_a_check_that_cannot_run_stops_the_commit(self):
        self.write("notes.md", "one\ntwo\n")
        self.root.joinpath(".github/scripts/lint_text.py").unlink()
        self.assertIn("lint_text.py stopped it", self.refused("-m", GOOD))


if __name__ == "__main__":
    unittest.main()
