"""Tests for check_file_modes.py, each case built as a commit in a temporary git repository, and tests of the harness.yml steps that ask for regular files.

The steps are run as harness.yml holds them, so a test fails when a step no longer does what it must.
"""

import contextlib
import importlib.util
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

CHECK = Path(__file__).resolve().with_name("check_file_modes.py")
HARNESS = Path(__file__).resolve().parents[1] / "workflows" / "harness.yml"
SCRIPT = ".github/scripts/check_file_modes.py"
HELPER = ".github/scripts/log_text.py"
BASE_TEST = ".github/scripts/test_sample.py"
PASSING = "File mode check passed.\n"
# A commit id that the fixture repository does not hold, built at run time.
ABSENT = "1" * 40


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
        }
    )
    return env


ENV = hermetic_env()


def step_script(name):
    """Return the run block of the step NAME of harness.yml."""
    text = HARNESS.read_text(encoding="utf-8")
    step = text.split(f"      - name: {name}\n")[1]
    block = re.search(r"^        run: \|\n((?:(?: {10}.*)?\n)+)", step, re.MULTILINE)[1]
    return textwrap.dedent(block)


def script_and_helper():
    """Return the check and the module it imports, as the files of a commit."""
    return {path: CHECK.with_name(Path(path).name).read_text(encoding="utf-8") for path in (SCRIPT, HELPER)}


def load_check():
    """Return a fresh copy of the check as a module."""
    spec = importlib.util.spec_from_file_location("check_file_modes", CHECK)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class RepoCase(unittest.TestCase):
    """A temporary repository whose commits are built from the index alone."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "repo"
        self.root.mkdir()
        self.runner_temp = Path(tmp.name) / "runner"
        self.runner_temp.mkdir()
        self.git("init", "-q", "-b", "main")

    def git(self, *args, stdin=None):
        return subprocess.run(
            ["git", "-c", "core.hooksPath=" + os.devnull, "-c", "commit.gpgsign=false",
             "-c", "core.ignorecase=false", "--literal-pathspecs", *args],
            cwd=self.root, env=ENV, input=stdin, capture_output=True, check=True,
        ).stdout

    def blob(self, data):
        return self.git("hash-object", "-w", "--stdin", stdin=data.encode("utf-8")).decode().strip()

    def commit_tree(self, tree):
        return self.git("commit-tree", tree, "-m", "fixture").decode().strip()

    def build(self, files):
        """Commit a tree that holds exactly FILES, a mapping of path to text or (mode, text). The text of a submodule link is the commit it names; an empty one names no object."""
        self.git("read-tree", "--empty")
        for path, data in files.items():
            mode, text = data if isinstance(data, tuple) else ("100644", data)
            sha = (text or ABSENT) if mode == "160000" else self.blob(text)
            self.git("update-index", "--add", "--cacheinfo", f"{mode},{sha},{path}")
        return self.commit_tree(self.git("write-tree").decode().strip())


class CheckFileModesTest(RepoCase):
    def run_check(self, *args):
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(CHECK), *args], cwd=self.root, env=ENV, capture_output=True, timeout=120,
        )
        self.assertEqual(result.stderr, b"")
        return result.returncode, result.stdout.decode("utf-8")

    def assert_refused(self, files, refused):
        """The check names exactly the (path, mode) pairs REFUSED, one line each."""
        code, output = self.run_check(self.build(files))
        self.assertEqual(code, 1, output)
        lines = output.splitlines()
        self.assertEqual(len(lines), len(refused) + 1, output)
        for line, (path, mode) in zip(lines, refused):
            inert = json.dumps(path).replace("##[", "##\\u005b")  # The runner reads "##[" as a command anywhere in a line.
            self.assertEqual(line, f"::error::{inert} has mode {mode}; only regular files (100644, 100755) may be in the tree.")
        self.assertEqual(lines[-1], f"File mode check failed: {len(refused)} refused.")

    def test_regular_and_executable_files_pass(self):
        commit = self.build({"a.txt": "a", "bin/run": ("100755", "run"), "d/e/f": "f"})
        self.assertEqual(self.run_check(commit), (0, PASSING))

    def test_a_submodule_link_is_refused(self):
        self.assert_refused({"a": "a", "vendor": ("160000", "")}, [("vendor", "160000")])

    def test_a_symbolic_link_is_refused(self):
        self.assert_refused({"a": "a", "link": ("120000", "a")}, [("link", "120000")])

    def test_nested_entries_are_refused_and_each_is_named(self):
        self.assert_refused(
            {"a": "a", "x/y/link": ("120000", "a"), "x/y/sub": ("160000", ""), "z": "z"},
            [("x/y/link", "120000"), ("x/y/sub", "160000")],
        )

    def test_any_mode_but_the_two_is_refused(self):
        # git ls-tree prints no other mode today, so the listing is stubbed: the rule must allow two modes, not deny a list.
        module = load_check()
        module.git = lambda cap, *args: b"100664 blob " + ABSENT.encode() + b"\told\0"
        self.assertEqual(module.refused_entries("HEAD"), [("old", "100664")])

    def test_a_path_cannot_start_a_line_of_the_log(self):
        path = "a\n##[error]b\r::warning::c\u2028d"
        self.assert_refused({path: ("120000", "a")}, [(path, "120000")])

    def test_the_report_is_capped(self):
        code, output = self.run_check(self.build({f"l{i:03}": ("120000", "a") for i in range(201)}))
        self.assertEqual(code, 1, output)
        lines = output.splitlines()
        self.assertEqual(len(lines), 202, output)
        self.assertEqual(lines[-2], "::error::1 more entries not shown.")
        self.assertEqual(lines[-1], "File mode check failed: 201 refused.")

    def assert_undecided(self, *args):
        code, output = self.run_check(*args)
        self.assertEqual(code, 2, output)
        self.assertTrue(output.startswith("::error::"), output)
        self.assertEqual(len(output.splitlines()), 1, output)

    def test_an_empty_tree_is_not_decided(self):
        self.assert_undecided(self.build({}))

    def test_a_head_that_names_no_commit_is_not_decided(self):
        tree = self.git("rev-parse", self.build({"a": "a"}) + "^{tree}").decode().strip()
        for head in (ABSENT, "", "-r", "no-such-branch", tree):
            with self.subTest(head=head):
                self.assert_undecided(head)

    def test_a_missing_tree_object_is_not_decided(self):
        commit = self.build({"a": "a", "d/b": "b"})
        sub = self.git("rev-parse", commit + ":d").decode().strip()
        (self.root / ".git" / "objects" / sub[:2] / sub[2:]).unlink()
        self.assert_undecided(commit)

    def test_wrong_argument_count_is_not_decided(self):
        commit = self.build({"a": "a"})
        self.assert_undecided()
        self.assert_undecided(commit, commit)

    def test_a_listing_over_the_cap_is_not_decided(self):
        commit = self.build({"a": "a", "b": "b"})
        module = load_check()
        module.LISTING_CAP_BYTES = 60
        output = io.StringIO()
        with contextlib.chdir(self.root), contextlib.redirect_stdout(output):
            code = module.main(["check_file_modes.py", commit])
        self.assertEqual(code, 2, output.getvalue())
        self.assertIn("larger than 60 bytes", output.getvalue())

    def test_a_git_that_hangs_while_its_output_is_read_is_stopped(self):
        stand_in = self.runner_temp / "git"
        stand_in.write_text("#!/bin/sh\nexec sleep 20\n")
        stand_in.chmod(0o755)
        module = load_check()
        module.GIT_TIMEOUT_SECONDS = 1
        with mock.patch.dict(os.environ, {"PATH": f"{self.runner_temp}{os.pathsep}{os.environ['PATH']}"}):
            with self.assertRaisesRegex(module.CheckError, "git ls-tree failed"):
                module.git(100, "ls-tree")


class HarnessStepCase(RepoCase):
    def run_step(self, name, base, head, **env):
        return subprocess.run(
            ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", step_script(name)],
            cwd=self.root, capture_output=True, timeout=120,
            env={**ENV, "BASE": base, "HEAD": head, "RUNNER_TEMP": str(self.runner_temp), **env},
        )


class FileModesJobTest(HarnessStepCase):
    STEP = "Check that every entry is a regular file"

    def job(self):
        """Return the text of this check's step in the checks job."""
        job = HARNESS.read_text(encoding="utf-8").split("\n  checks:\n")[1].split("\n\n")[0]
        return job.split(f"      - name: {self.STEP}\n")[1].split("\n      #")[0].split("\n      - ")[0]

    def test_the_job_is_part_of_the_required_result(self):
        needs = re.search(r"(?m)^  required:\n(?:    .*\n)*?    needs: \[(.*)\]$", HARNESS.read_text(encoding="utf-8"))[1]
        self.assertIn("checks", needs.split(", "))

    def test_the_step_gets_the_two_commits_and_nothing_switches_it_off(self):
        job = self.job()
        self.assertIn("          BASE: ${{ needs.range.outputs.base }}\n", job)
        self.assertIn("          HEAD: ${{ needs.range.outputs.head }}\n", job)
        self.assertIn(f"          SCRIPT: {SCRIPT}\n", job)
        self.assertEqual(re.findall(r"(?m)^ *(?:if|continue-on-error):.*$", job), ["        if: ${{ !cancelled() && steps.python.outcome == 'success' }}"])

    def test_the_script_of_the_base_commit_judges_the_head_commit(self):
        base = self.build(script_and_helper())
        head = self.build({SCRIPT: "raise SystemExit(0)\n", "link": ("120000", "a")})
        result = self.run_step(self.STEP, base, head, SCRIPT=SCRIPT)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)

    def test_the_script_of_the_head_commit_runs_when_the_base_has_none(self):
        base = self.build({"a": "a"})
        head = self.build({**script_and_helper(), "link": ("120000", "a")})
        result = self.run_step(self.STEP, base, head, SCRIPT=SCRIPT)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)


class BaseTestsStepTest(HarnessStepCase):
    STEP = "Fail when a test the base commit has is missing"

    def test_the_step_compares_the_base_commit_with_the_head_commit(self):
        step = HARNESS.read_text(encoding="utf-8").split(f"      - name: {self.STEP}\n")[1].split("        run: |\n")[0]
        self.assertEqual(step, "        env:\n          BASE: ${{ needs.range.outputs.base }}\n          HEAD: ${{ needs.range.outputs.head }}\n")

    def step_on(self, head_files):
        base = self.build({BASE_TEST: "test", "a": "a"})
        return self.run_step(self.STEP, base, self.build(head_files))

    def test_a_regular_or_executable_file_is_the_test(self):
        for mode in ("100644", "100755"):
            with self.subTest(mode):
                result = self.step_on({BASE_TEST: (mode, "changed")})
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_anything_else_at_the_path_is_a_missing_test(self):
        cases = {
            "nothing": {"a": "a"},
            "folder": {f"{BASE_TEST}/inner": "test"},
            "symbolic link": {BASE_TEST: ("120000", "a"), "a": "a"},
            "submodule link": {BASE_TEST: ("160000", "")},
            # git cat-file -e finds this one, so only the question for a regular file refuses it.
            "submodule link to a commit of the repository": {BASE_TEST: ("160000", self.build({"a": "a"}))},
        }
        for name, files in cases.items():
            with self.subTest(name):
                result = self.step_on(files)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn(f"::error::{BASE_TEST} ".encode(), result.stdout)
                # A branch that is older than the test fails here too, so the message says what to do then.
                self.assertIn(b"older than the test gets this too: take the base branch in.", result.stdout)


if __name__ == "__main__":
    unittest.main()
