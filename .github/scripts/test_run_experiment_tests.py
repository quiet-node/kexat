"""Tests for run_experiment_tests.py, on made-up test files in a temporary folder.

No file of the real experiments/ folder is started here.
"""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("run_experiment_tests.py")
PASSES = '#!/bin/sh\necho "ok: a check"\n'
PYTHON = """import unittest


class Made(unittest.TestCase):
    def test_made(self):
        {}


if __name__ == "__main__":
    unittest.main()
"""


class ExperimentTests(unittest.TestCase):
    """Builds a small checkout and runs the script in it as the workflow does."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        self.git("init", "-q")

    def git(self, *args):
        """Run git without the user's configuration and return its output."""
        env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        env.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"})
        name = ("-c", "user.name=Test", "-c", "user.email=test@example.invalid")
        done = subprocess.run(["git", *name, *args], cwd=self.root, env=env, capture_output=True, text=True, check=True)
        return done.stdout.strip()

    def commit(self):
        """Commit every file and return the commit."""
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "test")
        return self.git("rev-parse", "HEAD")

    def write(self, path, text, mode=0o644):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        file.chmod(mode)

    def run_check(self, base=None, runner="github-hosted"):
        """Commit, run the script against `base` or that commit, and return its status and output."""
        head = self.commit()
        return self.start(base or head, runner=runner)

    def start(self, *args, runner="github-hosted"):
        """Return the exit status and the output of one run; the stub folder comes first in PATH."""
        env = {**os.environ, "PATH": f"{self.root / 'stub'}:{os.environ['PATH']}"}
        env.pop("RUNNER_ENVIRONMENT", None)
        if runner:
            env["RUNNER_ENVIRONMENT"] = runner
        done = subprocess.run(
            [sys.executable, "-I", str(CHECK), *args],
            cwd=self.root,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=60,
        )
        return done.returncode, done.stdout


class ScriptTests(ExperimentTests):
    """The script and Python tests."""

    def test_runs_every_test_script_and_names_it(self):
        self.write("experiments/test-top.sh", PASSES)
        self.write("experiments/F9-S-1/test-guest.sh", PASSES)
        self.write("experiments/F9-S-1/deep/test-deep.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        for name in ("test-top.sh", "F9-S-1/test-guest.sh", "F9-S-1/deep/test-deep.sh"):
            self.assertIn(f"passed: experiments/{name}\n", output)
        self.assertIn("3 passed, 0 failed, 0 not run", output)

    def test_every_run_says_what_a_green_run_does_not_show(self):
        text = "A green run is no spike result, no checked test vector and no evidence for the cryptography gate (ADR 0042)."
        for script, expected in ((PASSES, 0), ("#!/bin/sh\necho 'ok: a check'\nexit 1\n", 1)):
            with self.subTest(expected=expected):
                self.write("experiments/test-a.sh", script)
                status, output = self.run_check()
                self.assertEqual(status, expected, output)
                self.assertEqual(output.splitlines().count(text), 1)

    def test_starts_a_test_with_the_shell_of_its_first_line(self):
        self.write("stub/sh", '#!/bin/bash\necho "ok: started by sh"\n', 0o755)
        self.write("stub/bash", '#!/bin/sh\necho "ok: started by bash"\n', 0o755)
        self.write("experiments/test-a.sh", "#!/bin/sh\n")
        self.write("experiments/test-b.sh", "#!/bin/bash\n")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("ok: started by sh\npassed: experiments/test-a.sh\n", output)
        self.assertIn("ok: started by bash\npassed: experiments/test-b.sh\n", output)

    def test_another_first_line_fails(self):
        for first in ("#!/usr/bin/env python3", "#!/bin/zsh", 'echo "ok: no first line"', ""):
            with self.subTest(first=first):
                self.write("experiments/test-a.sh", first + "\n")
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/test-a.sh", output)

    def test_a_failed_test_fails_the_run_and_the_others_still_run(self):
        self.write("experiments/test-a.sh", '#!/bin/sh\necho "ok: one"\necho "FAILED: two"\nexit 1\n')
        self.write("experiments/test-b.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("FAILED: two", output)
        self.assertIn("::error::experiments/test-a.sh ended with status 1.", output)
        self.assertIn("passed: experiments/test-b.sh\n", output)
        self.assertIn("1 passed, 1 failed, 0 not run", output)

    def test_a_test_that_reports_no_check_fails(self):
        self.write("experiments/test-a.sh", '#!/bin/sh\necho "all fine, not ok: at all"\n')
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/test-a.sh reports no check that passed.", output)

    def test_a_test_that_exists_for_macos_only_is_named_and_not_run(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/F3-S3/test-scripts.sh", '#!/bin/bash\ntouch "$0.ran"\n')
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("not run: experiments/F3-S3/test-scripts.sh: ", output)
        self.assertIn("1 passed, 0 failed, 1 not run", output)
        self.assertFalse((self.root / "experiments/F3-S3/test-scripts.sh.ran").exists())

    def test_a_new_folder_with_the_same_file_name_runs(self):
        self.write("experiments/F9-S-1/test-scripts.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/test-scripts.sh\n", output)

    def test_a_python_test_runs_alone_and_can_import_the_file_beside_it(self):
        self.write("experiments/F9-S-1/judge.py", "import sys\nFOLDER = sys.path[0]\n")
        body = "import judge, sys; self.assertTrue(judge.FOLDER.endswith('F9-S-1')); self.assertNotIn('judged', sys.modules)"
        self.write("experiments/F9-S-1/test_judge.py", PYTHON.format(body))
        self.write("experiments/F9-S-2/judge.py", "raise SystemExit('the other judge.py')\n")
        self.write("experiments/F9-S-2/test_other.py", PYTHON.format("import sys; self.assertNotIn('judge', sys.modules)"))
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/test_judge.py\n", output)
        self.assertIn("passed: experiments/F9-S-2/test_other.py\n", output)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_a_python_test_gets_no_outside_package_and_no_python_setting(self):
        body = "import sys; self.assertEqual((sys.flags.no_site, sys.flags.ignore_environment), (1, 1))"
        self.write("experiments/test_a.py", PYTHON.format(body))
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_a_python_test_that_fails_or_checks_nothing_fails(self):
        cases = {
            "fails": PYTHON.format("self.fail('wrong')"),
            "skips all": PYTHON.format("self.skipTest('ok')"),
            "holds no test": PYTHON.replace("test_made", "made"),
            "starts nothing": PYTHON.format("pass").partition("if __name__")[0],
        }
        self.write("experiments/test-a.sh", PASSES)
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/F9-S-1/test_judge.py", text)
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/F9-S-1/test_judge.py ", output)
                self.assertIn("1 passed, 1 failed, 0 not run", output)

    def test_a_python_test_that_skips_a_part_passes(self):
        both = PYTHON.format("self.skipTest('no')\n\n    def test_more(self):\n        pass")
        self.write("experiments/test_a.py", both)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_nothing_to_run_fails(self):
        self.write("experiments/README.md", "text\n")
        self.assertEqual(self.run_check()[0], 1)
        self.write("experiments/F3-S3/test-scripts.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::No test ran.", output)

    def test_a_missing_folder_fails(self):
        self.assertEqual(self.run_check()[0], 1)

    def test_a_test_that_the_base_has_and_the_head_lacks_fails(self):
        gone = ("test-b.sh", "F9-S-1/test-guest.sh", "F3-S3/test-scripts.sh", "F9-S-1/test_judge.py")
        self.write("experiments/test-a.sh", PASSES)
        for name in gone:
            self.write(f"experiments/{name}", PASSES)
        self.write("experiments/F9-S-1/run.sh", PASSES)
        base = self.commit()
        for name in (*gone, "F9-S-1/run.sh"):
            (self.root / "experiments" / name).unlink()
        status, output = self.run_check(base)
        self.assertEqual(status, 1, output)
        for name in gone:
            self.assertIn(f"::error::experiments/{name} exists at the base commit but not", output)
        self.assertNotIn("run.sh", output)
        self.assertIn("passed: experiments/test-a.sh\n", output)

    def test_a_test_that_only_the_head_has_runs(self):
        base = self.commit()
        self.write("experiments/test-a.sh", PASSES)
        self.assertEqual(self.run_check(base)[0], 0)

    def test_a_test_that_landed_on_the_base_after_the_branch_left_it_is_not_gone(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/test-b.sh", PASSES)
        self.commit()
        self.git("branch", "base")
        self.write("experiments/test-c.sh", PASSES)
        self.commit()
        self.git("branch", "work")
        self.git("checkout", "-q", "base")
        self.write("experiments/test-new.sh", PASSES)
        base = self.commit()
        self.git("checkout", "-q", "work")
        status, output = self.run_check(base)
        self.assertEqual(status, 0, output)
        self.assertIn("3 passed, 0 failed, 0 not run", output)
        (self.root / "experiments/test-b.sh").unlink()
        status, output = self.run_check(base)
        self.assertEqual(status, 1, output)
        self.assertEqual(output.count("exists at the base commit but not"), 1)
        self.assertIn("::error::experiments/test-b.sh exists", output)


class WorkspaceTests(ExperimentTests):
    """Rust tests do not run, and the output says so for each workspace."""

    def setUp(self):
        super().setUp()
        self.write("stub/cargo", '#!/bin/sh\ntouch "$0.ran"\n', 0o755)

    def test_names_each_workspace_whose_tests_do_not_run_and_passes(self):
        self.write("experiments/test-a.sh", PASSES)
        for path in (
            "F9-S-1/Cargo.toml",
            "F9-S-1/Cargo.lock",
            "F9-S-1/crates/part/Cargo.toml",
            "F9-S-2/Cargo.toml",
            "F9-S-3/fuzz/Cargo.toml",
            "F9-S-3/fuzz/Cargo.lock",
        ):
            self.write(f"experiments/{path}", "")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        reason = "no accepted record admits cargo and outside packages for this job (ADR 0054)"
        named = [line for line in output.splitlines() if line.startswith("Rust tests not run: ")]
        folders = ("F9-S-1", "F9-S-2", "F9-S-3/fuzz")
        self.assertEqual(named, [f"Rust tests not run: experiments/{folder}: {reason}" for folder in folders])
        self.assertFalse((self.root / "stub/cargo.ran").exists())

    def test_a_workspace_alone_is_no_test(self):
        self.write("experiments/F9-S-1/Cargo.toml", "")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("Rust tests not run: experiments/F9-S-1: ", output)

    def test_a_removed_workspace_is_no_failure(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/F9-S-1/Cargo.toml", "")
        base = self.commit()
        (self.root / "experiments/F9-S-1/Cargo.toml").unlink()
        status, output = self.run_check(base)
        self.assertEqual(status, 0, output)
        self.assertNotIn("Rust tests not run", output)


class PlaceTests(ExperimentTests):
    """The script starts nothing outside a GitHub-hosted runner, and nothing on a wrong call."""

    def test_refuses_every_other_machine(self):
        self.write("experiments/test-a.sh", '#!/bin/sh\ntouch "$0.ran"\necho "ok: ran"\n')
        for runner in (None, "", "self-hosted"):
            with self.subTest(runner=runner):
                self.assertEqual(self.run_check(runner=runner)[0], 2)
        self.assertFalse((self.root / "experiments/test-a.sh.ran").exists())

    def test_a_wrong_call_is_a_usage_error(self):
        self.write("experiments/test-a.sh", PASSES)
        head = self.commit()
        for args in ((), (head, head), ("--help",)):
            with self.subTest(args=args):
                self.assertEqual(self.start(*args)[0], 2)

    def test_a_base_that_git_does_not_know_stops_the_run(self):
        self.write("experiments/test-a.sh", PASSES)
        status, output = self.run_check("0" * 40)
        self.assertEqual(status, 2, output)
        self.assertNotIn("passed: ", output)


if __name__ == "__main__":
    unittest.main()
