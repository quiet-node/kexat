"""Tests for the git hook .claude/hooks/pre-push, with pushes made by git itself between temporary repositories."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
HOOK = SCRIPTS.parents[1] / ".claude" / "hooks" / "pre-push"
SIGN_OFF = "\n\nSigned-off-by: Test Author <author@example.invalid>"
GOOD = "docs: add a line" + SIGN_OFF
# Made up, and split so that this file holds no token itself.
TOKEN = "ghp_" + "a1B2c3D4e5F6g7H8i9J0" + "k1L2m3N4o5P6q7R8"
EM_DASH = chr(0x2014)


class PrePushHookTest(unittest.TestCase):
    def setUp(self):
        """Make a remote whose main holds the check scripts, and a clone of it on a branch, with the hook installed as AGENTS.md says."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root, self.remote, self.scratch = (Path(folder.name, name) for name in ("clone", "remote.git", "scratch"))
        for path in (self.root, self.remote, self.scratch):
            path.mkdir()
        self.env = {
            **{key: value for key, value in os.environ.items() if not key.startswith("GIT_")},
            "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_EDITOR": "true", "LC_ALL": "C", "TMPDIR": str(self.scratch),
            "GIT_AUTHOR_NAME": "Test Author", "GIT_AUTHOR_EMAIL": "author@example.invalid",
            "GIT_COMMITTER_NAME": "Test Author", "GIT_COMMITTER_EMAIL": "author@example.invalid",
        }
        self.git("init", "-q", "--bare", "-b", "main", cwd=self.remote)
        self.git("init", "-q", "-b", "main")
        self.git("remote", "add", "origin", str(self.remote))
        shutil.copytree(SCRIPTS, self.root / ".github/scripts", ignore=shutil.ignore_patterns("test_*", "__pycache__"))
        self.commit("one\n")
        self.git("push", "-q", "origin", "main")
        hooks = self.root / ".git/hooks"
        hooks.mkdir(exist_ok=True)
        shutil.copy(HOOK, hooks)
        self.git("config", "core.hooksPath", str(hooks))
        self.git("switch", "-q", "-c", "work")

    def git(self, *args, check=True, cwd=None):
        """Run git, in the clone unless another folder is given, and return the finished process."""
        return subprocess.run(["git", *args], cwd=cwd or self.root, env=self.env, capture_output=True, text=True, check=check, timeout=120)

    def commit(self, text, message=GOOD, name="notes.md"):
        """Write one file and commit everything."""
        self.root.joinpath(name).write_text(text, encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)

    def refs(self):
        """Return the refs of the remote."""
        return self.git("for-each-ref", cwd=self.remote).stdout

    def pushed(self, *refspecs):
        """Run a push that the hook must let through."""
        before = self.refs()
        self.git("push", "origin", *refspecs)
        self.assertNotEqual(self.refs(), before)
        self.assertEqual(list(self.scratch.iterdir()), [])

    def refused(self, reason, *refspecs):
        """Run a push that the hook must refuse for this reason, and return what it printed. Nothing reaches the remote, and no file stays behind."""
        before = self.refs()
        result = self.git("push", "origin", *refspecs, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Nothing was pushed: ", result.stderr)
        self.assertIn(reason, result.stderr)
        self.assertEqual(self.refs(), before)
        self.assertEqual(list(self.scratch.iterdir()), [])
        return result.stdout + result.stderr

    def test_commits_within_the_rules_are_pushed(self):
        """To a new branch, and then to the same one."""
        self.commit("one\ntwo\n")
        self.pushed("work")
        self.commit("one\ntwo\nthree\n")
        self.pushed("work")

    def test_a_message_against_the_rules_is_refused(self):
        self.commit("one\ntwo\n", "docs: add a line")
        self.refused("check_commits.py stopped refs/heads/work", "work")

    def test_a_line_against_the_rules_is_refused(self):
        self.commit(f"one\n{EM_DASH}\n")
        self.refused("lint_text.py stopped refs/heads/work", "work")

    def test_a_secret_is_refused_and_not_shown(self):
        """In a file, in an earlier commit whose next one takes it out, and in the title, which another check would print."""
        for name, commits in (
            ("file", [(f"{TOKEN}\n", GOOD)]),
            ("earlier commit", [(f"{TOKEN}\n", GOOD), ("two\n", GOOD)]),
            ("title", [("two\n", GOOD.replace("a line", TOKEN))]),
        ):
            with self.subTest(name):
                self.git("reset", "-q", "--hard", "main")
                for text, message in commits:
                    self.commit(text, message)
                self.assertNotIn(TOKEN[:5], self.refused("check_secrets.py stopped refs/heads/work", "work"))

    def test_a_commit_that_skipped_the_commit_command_is_judged(self):
        """As a cherry-pick, a rebase or a plumbing command makes one."""
        commit = self.git("commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "docs: add a line").stdout.strip()
        self.refused("check_commits.py stopped", f"{commit}:refs/heads/work")

    def test_every_ref_of_a_push_is_judged(self):
        self.commit("two\n")
        self.git("branch", "good")
        self.commit("three\n", "docs: add a line")
        self.refused("stopped refs/heads/work", "good", "work")
        self.refused("stopped refs/heads/work", "work", "good")

    def test_a_tag_is_judged_by_its_commit(self):
        self.commit("two\n")
        self.git("tag", "-m", "good", "good")
        self.pushed("good")
        self.commit("three\n", "docs: add a line")
        self.git("tag", "-m", "bad", "bad")
        self.refused("stopped refs/tags/bad", "bad")
        self.git("tag", "tree", "HEAD^{tree}")
        self.refused("refs/tags/tree is not a commit", "tree")

    def test_a_push_that_brings_no_commit_passes(self):
        """A branch at a commit of main, and then its deletion."""
        self.pushed("main:refs/heads/old")
        self.pushed(":refs/heads/old")

    def test_a_ref_without_new_commits_does_not_hide_another_one(self):
        """A deleted one, and one at a commit of main. Both come before the bad one."""
        self.pushed("main:refs/heads/old")
        self.commit("two\n", "docs: add a line")
        self.refused("stopped refs/heads/work", ":refs/heads/old", "work")
        self.refused("stopped refs/heads/work", "main:refs/heads/known", "work")

    def test_a_branch_without_a_common_start_is_refused(self):
        self.git("switch", "-q", "--orphan", "alone")
        self.commit("two\n")
        self.refused("lint_text.py stopped refs/heads/alone", "alone")

    def test_a_merge_of_main_is_pushed(self):
        """The commits of main are not judged again."""
        self.commit("two\n", name="own.md")
        self.git("switch", "-q", "main")
        self.commit("two\n", "a message without a sign-off")
        self.git("push", "-q", "--no-verify", "origin", "main")
        self.git("switch", "-q", "work")
        self.git("merge", "-q", "-m", "chore: take main in" + SIGN_OFF, "main")
        self.pushed("work")

    def test_a_branch_cannot_change_its_own_check(self):
        self.root.joinpath(".github/scripts/check_commits.py").write_text("", encoding="utf-8")
        self.commit("two\n", "docs: add a line")
        self.refused("check_commits.py stopped", "work")

    def test_a_missing_or_old_main_is_refused(self):
        self.commit("two\n")
        newer = self.git("commit-tree", "main^{tree}", "-p", "main", "-m", GOOD).stdout.strip()
        self.git("push", "-q", "--no-verify", "origin", f"{newer}:refs/heads/main")
        self.git("update-ref", "refs/remotes/origin/main", "main")
        self.refused("origin/main is not the newest main. Run: git fetch origin main", "work")
        self.git("update-ref", "-d", "refs/remotes/origin/main")
        self.refused("this clone has no origin/main. Run: git fetch origin main", "work")
        self.git("fetch", "-q", "origin", "main")
        self.pushed("work")

    def test_a_script_that_is_missing_or_cannot_run_stops_the_push(self):
        for name, change, reason in (
            ("broken", lambda path: path.write_text("raise SystemExit(2)\n", encoding="utf-8"), "check_secrets.py stopped"),
            ("missing", lambda path: path.unlink(), "origin/main has no log_text.py"),
        ):
            with self.subTest(name):
                self.git("switch", "-q", "main")
                change(self.root / ".github/scripts/log_text.py")
                self.commit(f"{name}\n")
                self.git("push", "-q", "--no-verify", "origin", "main")
                self.git("switch", "-q", "-C", "work")
                self.commit(f"{name} more\n")
                self.refused(reason, "work")


if __name__ == "__main__":
    unittest.main()
