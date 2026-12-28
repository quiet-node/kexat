"""Tests for run_experiment_tests.py, on made-up test files in a temporary folder.

No file of the real experiments/ folder is started here.
"""

import os
import py_compile
import re
import shutil
import string
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

CHECK = Path(__file__).resolve().with_name("run_experiment_tests.py")
PASSES = '#!/bin/sh\necho "ok: a check"\n'
RESUME = "::[0-9a-f]{32}::\\n::endgroup::\\n"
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

    def env(self):
        """Return the environment without the user's configuration of git."""
        env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        return {**env, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}

    def git(self, *args):
        """Run git and return its output."""
        name = ("-c", "user.name=Test", "-c", "user.email=test@example.invalid")
        done = subprocess.run(["git", *name, *args], cwd=self.root, env=self.env(), capture_output=True, text=True, check=True)
        return done.stdout.strip()

    def commit(self):
        """Commit every file and return the commit."""
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "test")
        return self.git("rev-parse", "HEAD")

    def store(self, kind, data):
        """Store an object, also one that git itself would not write, and return its raw name."""
        command = ["git", "hash-object", "-t", kind, "-w", "--literally", "--stdin"]
        return bytes.fromhex(subprocess.run(command, cwd=self.root, env=self.env(), input=data, capture_output=True, check=True).stdout.decode())

    def file(self, text, mode=b"100644"):
        """Store a file and return its mode and raw name, for an entry of a folder."""
        return mode, self.store("blob", text.encode())

    def folder(self, *entries):
        """Store a folder with exactly these entries and return its mode and raw name."""
        return b"40000", self.store("tree", b"".join(mode + b" " + name + b"\0" + item for name, (mode, item) in entries))

    def check_out(self, base, *entries):
        """Check out `base`, then a new commit on it whose root holds exactly these entries, and return that one."""
        commit = self.git("commit-tree", "-p", base, "-m", "test", self.folder(*entries)[1].hex())
        self.git("checkout", "-q", "-f", base)
        self.git("checkout", "-q", "-f", commit)
        return commit

    def write(self, path, text, mode=0o644):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        file.chmod(mode)

    def run_check(self, base=None, runner="github-hosted"):
        """Commit, run the script against `base` or that commit, and return its status and output."""
        head = self.commit()
        return self.start(base or head, runner=runner)

    def start(self, *args, runner="github-hosted", folder=""):
        """Return the exit status and the output of one run; the stub folder comes first in PATH."""
        env = {**self.env(), "PATH": f"{self.root / 'stub'}:{os.environ['PATH']}"}
        env.pop("RUNNER_ENVIRONMENT", None)
        if runner:
            env["RUNNER_ENVIRONMENT"] = runner
        done = subprocess.run(
            [sys.executable, "-I", str(CHECK), *args],
            cwd=self.root / folder,
            env=env,
            input="not for a test\n",
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=60,
        )
        return done.returncode, done.stdout


class ScriptTests(ExperimentTests):
    """The script tests, and what holds for every test."""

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
        self.assertRegex(output, f"ok: started by sh\n{RESUME}passed: experiments/test-a.sh\n")
        self.assertRegex(output, f"ok: started by bash\n{RESUME}passed: experiments/test-b.sh\n")

    def test_a_test_starts_in_the_root_with_an_empty_input(self):
        self.write("experiments/F9-S-1/test-a.sh", '#!/bin/sh\n[ -d experiments ] && [ -z "$(cat)" ] && echo "ok: a check"\n')
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_a_test_gets_the_allowed_variables_and_no_other(self):
        # None of these arrives: most steer what a shell or perl runs, and the last stands for any other name.
        self.write("startup", 'echo "FAILED: the start-up file ran"\n')
        startup = str(self.root / "startup")
        changes = {
            "BASH_ENV": startup,
            "ENV": startup,
            "BASH_FUNC_echo%%": '() { command echo "FAILED: the exported function ran"; }',
            "SHELLOPTS": "noglob",
            "BASHOPTS": "nocasematch",
            "PERL5LIB": str(self.root),
            "PERL5OPT": "-MKexatNone",
            "PERLLIB": str(self.root),
            "CDPATH": str(self.root),
            "KEXAT_UNKNOWN": "a name that no list holds",
        }
        allowed = {"HOME": str(self.root), "LANG": "C", "LC_ALL": "C", "TMPDIR": str(self.root)}
        # A shell sets PATH by itself when it gets none, so its whole value is compared: run_check puts the stubs first.
        expected = {**allowed, "PATH": f"{self.root / 'stub'}:{os.environ['PATH']}"}
        arrived = " && ".join(f'[ "${name}" = "{value}" ]' for name, value in expected.items())
        self.write("experiments/test-a.sh", f'#!/bin/sh\n{arrived} && echo "ok: ran"\n')
        self.write("experiments/test-b.sh", '#!/bin/bash\necho "ok: ran"\n')
        self.write("experiments/test_c.py", f"import os\nimport unittest\n\n\nclass C(unittest.TestCase):\n    def test_c(self):\n        self.assertEqual(sorted(os.environ), {sorted(expected)!r})\n")
        with mock.patch.dict(os.environ, {**changes, **allowed}):
            status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertNotIn("FAILED", output)
        self.assertIn("3 passed, 0 failed, 0 not run", output)

    def test_output_that_is_no_text_and_names_no_failed_check_passes(self):
        self.write("experiments/test-a.sh", "#!/bin/sh\nprintf 'ok: \\377\\nFAILED two\\nnot FAILED: two\\n'\n")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("ok: \ufffd\n", output)

    def test_another_first_line_fails(self):
        for first in ("#!/usr/bin/env python3", "#!/bin/zsh", "#!/bin/bash -e", "#!/bin/sh ", 'echo "ok: no first line"', ""):
            with self.subTest(first=first):
                self.write("experiments/test-a.sh", first + "\n")
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/test-a.sh has another first line than #!/bin/sh or #!/bin/bash.", output)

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
        self.write("experiments/test-a.sh", '#!/bin/sh\necho "all fine, not ok: at all"\necho "ok"\necho "ok two"\n')
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/test-a.sh reports no check that passed.", output)

    def test_a_test_that_reports_a_failed_check_fails_whatever_its_status(self):
        for line in ("echo 'FAILED: two'", "echo 'FAILED: two' >&2", "printf 'two\\rFAILED: two\\n'"):
            with self.subTest(line):
                self.write("experiments/test-a.sh", f"#!/bin/sh\necho 'ok: one'\n{line}\n")
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/test-a.sh reports a check that failed.", output)

    def test_a_file_that_is_named_almost_like_a_test_fails(self):
        self.write("experiments/test-a.sh", PASSES)
        names = ("test_b.sh", "test-b.py", "Test-b.sh", "test-b.SH", "test.sh", "tests.py", "tests_b.py", "tests-b.sh", "test.b.py", "tests.b.py", "test-b.bash", "b-test.sh", "b-tests.sh", "b_tests.sh", "F9-S-1/b_test.py")
        for name in names:
            self.write(f"experiments/{name}", PASSES)
        for name in ("testing.py", "latest.sh", "run.sh", "test-b.md"):
            self.write(f"experiments/{name}", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        for name in names:
            self.assertIn(f"::error::experiments/{name} is named almost like a test", output)
        self.assertEqual(output.count("::error::"), len(names), output)
        self.assertIn("1 passed, 0 failed, 0 not run", output)

    def test_a_test_that_exists_for_macos_only_is_named_and_not_run(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/F3-S3/test-scripts.sh", '#!/bin/bash\ntouch "$0.ran"\n')
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        reason = "it tests scripts written for macOS and calls macOS programs"
        self.assertIn(f"not run: experiments/F3-S3/test-scripts.sh: {reason}\n", output)
        self.assertIn("1 passed, 0 failed, 1 not run", output)
        self.assertFalse((self.root / "experiments/F3-S3/test-scripts.sh.ran").exists())

    def test_a_new_folder_with_the_same_file_name_runs(self):
        self.write("experiments/F9-S-1/test-scripts.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/test-scripts.sh\n", output)

    def test_nothing_to_run_fails(self):
        self.write("experiments/README.md", "text\n")
        self.assertEqual(self.run_check()[0], 1)
        self.write("experiments/F3-S3/test-scripts.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::No shell test to run was found.", output)
        self.assertIn("A green run is no spike result", output)

    def test_a_failure_starts_a_line_of_its_own(self):
        self.write("experiments/test-a.sh", "#!/bin/sh\nprintf 'no end of line'\nexit 1\n")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertRegex(output, f"no end of line\n{RESUME}::error::experiments/test-a.sh ended with status 1.\n")

    def commands(self, output):
        """Return the lines that the GitHub runner takes as commands, without those that pause and resume it."""
        outside = re.sub(r"(?ms)^::stop-commands::([0-9a-f]{32})\n.*?^::\1::\n::endgroup::\n", "", output)
        return [line for line in outside.splitlines() if line.lstrip().startswith("::") or "##[" in line]

    def test_the_output_of_a_test_is_no_command_for_the_runner(self):
        lines = "echo 'ok: one'\necho '::stop-commands::x'\necho ' ##[stop-commands]x' >&2\nprintf '::add-mask::one'\n"
        self.write("experiments/test-a.sh", f"#!/bin/sh\n{lines}exit 1\n")
        self.write("experiments/test-b.sh", f"#!/bin/sh\n{lines}")
        self.write("experiments/test_c.py", PYTHON.format("print('::add-mask::one', end='')"))
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("2 passed, 1 failed, 0 not run", output)
        self.assertEqual(output.count("::add-mask::one"), 3)
        self.assertEqual(self.commands(output), ["::error::experiments/test-a.sh ended with status 1."])
        self.assertEqual(len(set(re.findall("(?m)^::stop-commands::([0-9a-f]{32})$", output))), 3)

    def test_the_runner_takes_commands_again_when_a_test_cannot_start(self):
        self.write("experiments/test-a.sh", PASSES)
        base = self.commit()
        (self.root / "stub").mkdir()
        (self.root / "stub/git").symlink_to(shutil.which("git"))
        with mock.patch.dict(os.environ, PATH=""):
            status, output = self.start(base)
        self.assertEqual(status, 1, output)
        self.assertEqual(self.commands(output), ["::error::experiments/test-a.sh [Errno 2] No such file or directory: 'sh'"])

    def test_a_path_of_plain_characters_runs(self):
        self.write("experiments/AZaz09._-/test-AZaz09._-.sh", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/AZaz09._-/test-AZaz09._-.sh\n", output)

    def test_a_path_with_another_character_is_refused_with_the_reason(self):
        plain = f"{string.ascii_letters}{string.digits}._-/"
        others = [*(chr(code) for code in range(1, 128) if chr(code) not in plain), "\u00e9", "\u0435", "\u2010", "\u200b", "\U0001f600"]
        self.write("experiments/test-a.sh", PASSES)
        for other in others:
            self.write(f"experiments/a{other}b", "")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        for other in others:
            path = f"experiments/a{{U+{ord(other):04X}}}b"
            self.assertIn(f"::error::{path} has another character than ASCII letters, digits, '.', '_', '-' and '/' in its path.\n", output)
        self.assertNotIn("ok: a check", output)

    def test_an_odd_file_name_cannot_write_a_line_of_its_own_or_a_command(self):
        odd = "experiments/##[stop-commands]x\n::stop-commands::x\npassed: y/"
        shown = "experiments/{U+0023}{U+0023}{U+005B}stop-commands{U+005D}x{U+000A}{U+003A}{U+003A}stop-commands{U+003A}{U+003A}x{U+000A}passed{U+003A}{U+0020}y"
        gone = [odd + "test-gone.sh", os.fsdecode(b"experiments/\xff/test-gone.sh")]
        self.write("experiments/test-a.sh", PASSES)
        for name in (odd + "Cargo.lock", odd + "test-a.sh", odd + "test_b.py", odd + "tests.sh", *gone):
            self.write(name, "")
        base = self.commit()
        for name in gone:
            (self.root / name).unlink()
        status, output = self.run_check(base)
        self.assertEqual(status, 1, output)
        self.assertNotIn("##[", output)
        self.assertNotIn("\n::stop-commands::", output)
        self.assertNotIn("\npassed: y/", output)
        self.assertIn(f"::error::{shown}/test-gone.sh exists at the base commit but not", output)
        self.assertIn("::error::experiments/{U+DCFF}/test-gone.sh exists at the base commit but not", output)
        self.assertIn(f"::error::{shown}/tests.sh is named almost like a test", output)
        for name in ("Cargo.lock", "test-a.sh", "test_b.py", "tests.sh"):
            self.assertIn(f"::error::{shown}/{name} has another character than", output)
        for name in ("test-a.sh", "test_b.py"):
            self.assertIn(f"\nnot run: {shown}/{name}: a file is refused\n", output)
        self.assertIn(f"\nRust tests not run: {shown}: ", output)

    def test_a_missing_folder_fails(self):
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::No shell test to run was found.", output)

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


class MacosTests(ExperimentTests):
    LISTED = ("experiments/F3-S3/test-guest.sh", "experiments/F3-S3/test-scripts.sh", "experiments/test-host.sh")

    def listed(self, paths=LISTED):
        """Write a passing test at each of the paths."""
        for path in paths:
            self.write(path, PASSES)

    def run_macos(self):
        """Commit and run the script as the macOS job does."""
        head = self.commit()
        return self.start("--macos", head)

    def test_the_listed_tests_run_together_and_each_output_is_whole(self):
        # Each test waits for the two others, so tests that run one after the other report a failed check.
        waits = 'n=0\nwhile [ "$(ls started-* | wc -l)" -lt 3 ] && [ "$n" -lt 100 ]; do sleep 0.1; n=$((n + 1)); done\n'
        for number, path in enumerate(self.LISTED):
            self.write(path, f'#!/bin/sh\necho "ok: start of {number}"\n: >started-{number}\n{waits}[ "$n" -lt 100 ] && echo "ok: end of {number}" || echo "FAILED: alone"\n')
        status, output = self.run_macos()
        self.assertEqual(status, 0, output)
        for number, path in enumerate(self.LISTED):
            self.assertRegex(output, f"ok: start of {number}\nok: end of {number}\n{RESUME}passed: {path}\n")

    def test_a_test_that_does_not_end_is_killed_and_hides_no_other_result(self):
        self.listed()
        self.write(self.LISTED[0], '#!/bin/sh\necho "ok: before"\nsleep 600 &\necho $! >child\nwait\necho "ok: after"\n')
        script = CHECK.read_text(encoding="utf-8")
        self.assertIn("\nTIME_LIMIT = 14 * 60\n", script)
        self.write("short.py", script.replace("\nTIME_LIMIT = 14 * 60\n", "\nTIME_LIMIT = 3\n"))
        with mock.patch.dict(globals(), CHECK=self.root / "short.py"):
            status, output = self.run_macos()
        self.assertEqual(status, 1, output)
        self.assertIn("ok: before\n", output)
        self.assertNotIn("ok: after", output)
        self.assertIn(f"::error::{self.LISTED[0]} did not end within 3 seconds.", output)
        self.assertIn("2 passed, 1 failed, 0 not run", output)
        # The tests that ended are shown before the one that hangs.
        self.assertLess(output.index(f"passed: {self.LISTED[2]}\n"), output.index("ok: before\n"))
        # What the killed test had started is gone too.
        self.assert_gone(int((self.root / "child").read_text(encoding="utf-8")))

    def test_runs_the_listed_tests_and_no_other(self):
        self.listed()
        self.write("experiments/other/test-a.sh", '#!/bin/sh\necho "FAILED: not listed"\n')
        status, output = self.run_macos()
        self.assertEqual(status, 0, output)
        for path in self.LISTED:
            self.assertIn(f"passed: {path}\n", output)
        self.assertNotIn("experiments/other/test-a.sh", output)
        self.assertIn("3 passed, 0 failed, 0 not run", output)

    def test_a_listed_test_that_is_missing_fails_and_the_others_run(self):
        self.listed(self.LISTED[1:])
        status, output = self.run_macos()
        self.assertEqual(status, 1, output)
        self.assertIn(f"::error::{self.LISTED[0]} ", output)
        self.assertIn("2 passed, 1 failed, 0 not run", output)

    def test_a_listed_test_that_reports_a_failed_check_fails(self):
        self.listed()
        self.write(self.LISTED[1], '#!/bin/sh\necho "ok: one"\necho "FAILED: two"\n')
        status, output = self.run_macos()
        self.assertEqual(status, 1, output)
        self.assertIn("2 passed, 1 failed, 0 not run", output)

    def test_two_paths_that_differ_only_in_case_start_no_test(self):
        # macOS keeps one file for both, so the test of the list could be the other one.
        for twin in ("experiments/f3-s3/test-scripts.sh", "experiments/f3-s3/other", "Experiments/other"):
            with self.subTest(twin=twin):
                self.listed()
                self.write(twin, PASSES)
                status, output = self.run_macos()
                self.assertEqual(status, 1, output)
                self.assertIn("differs only in case from another path", output)
                self.assertIn("0 passed, 0 failed, 3 not run", output)
                (self.root / twin).unlink()

    def test_a_folder_inside_the_name_of_an_entry_counts_in_the_case_check(self):
        # git keeps such a name as one entry, and a checkout makes each folder of it.
        passes = self.file(PASSES)
        scripts = self.folder((b"test-guest.sh", passes), (b"test-scripts.sh", passes))
        listed = (b"experiments", self.folder((b"F3-S3", scripts), (b"test-host.sh", passes)))
        cases = {
            "a folder of experiments": [(b"experiments/f3-s3/x", passes)],
            "a folder of the root": [(b"Experiments/x", passes)],
            "two folders, each inside names only": [(b"experiments/F3-S3/A/b", passes), (b"experiments/F3-S3/a/c", passes)],
        }
        base = self.commit()
        for title, entries in cases.items():
            with self.subTest(title):
                self.check_out(base, listed, *entries)
                status, output = self.start("--macos", base)
                self.assertEqual(status, 1, output)
                self.assertIn("differs only in case from another path", output)
                self.assertIn("0 passed, 0 failed, 3 not run", output)
        with self.subTest("a name held twice is no pair of twins"):
            self.check_out(base, listed, (b"outside", self.folder((b"a", passes), (b"a", passes))))
            status, output = self.start("--macos", base)
            self.assertEqual(status, 0, output)

    def test_a_listed_test_gets_the_allowed_variables_and_no_other(self):
        self.listed()
        allowed = {"HOME": str(self.root), "LANG": "C", "LC_ALL": "C", "TMPDIR": str(self.root)}
        # A shell adds names of its own to the environment of what it starts, so these are left out.
        names = "env | cut -d= -f1 | grep -vxE 'PWD|OLDPWD|SHLVL|_' | sort | tr '\\n' ' '"
        values = " && ".join(f'[ "${name}" = "{value}" ]' for name, value in allowed.items())
        self.write(self.LISTED[0], f'#!/bin/sh\nhave="$({names})"\n[ "$have" = "HOME LANG LC_ALL PATH TMPDIR " ] && {values} && echo "ok: allowed" || echo "FAILED: $have"\n')
        with mock.patch.dict(os.environ, {**allowed, "KEXAT_UNKNOWN": "x", "CDPATH": str(self.root), "PERLLIB": str(self.root)}):
            status, output = self.run_macos()
        self.assertEqual(status, 0, output)
        self.assertIn("ok: allowed\n", output)

    def test_a_listed_test_with_another_status_than_0_fails(self):
        self.listed()
        self.write(self.LISTED[1], '#!/bin/sh\necho "ok: one"\nexit 3\n')
        status, output = self.run_macos()
        self.assertEqual(status, 1, output)
        self.assertIn(f"::error::{self.LISTED[1]} ended with status 3.", output)
        self.assertIn("2 passed, 1 failed, 0 not run", output)

    def test_a_listed_test_has_an_empty_input_and_its_error_output_is_judged(self):
        self.listed()
        self.write(self.LISTED[2], '#!/bin/sh\n[ -z "$(cat)" ] && echo "ok: empty input"\necho "::error::forged" >&2\necho "FAILED: on error output" >&2\n')
        status, output = self.run_macos()
        self.assertEqual(status, 1, output)
        self.assertIn("ok: empty input\n", output)
        self.assertIn(f"::error::{self.LISTED[2]} reports a check that failed.", output)
        # The runner is told to take no command before the line, and again only after it.
        self.assertRegex(output, r"::stop-commands::([0-9a-f]{32})\n(?:(?!::\1::).*\n)*?::error::forged\n")

    def test_what_a_listed_test_left_running_is_killed_when_it_ends(self):
        self.listed()
        self.write(self.LISTED[0], '#!/bin/sh\nsleep 600 &\necho $! >child\necho "ok: one"\n')
        status, output = self.run_macos()
        self.assertEqual(status, 0, output)
        self.assert_gone(int((self.root / "child").read_text(encoding="utf-8")))

    def assert_gone(self, process):
        """Fail unless the process ends. The system may need a moment to collect a killed one."""
        for _ in range(50):
            try:
                os.kill(process, 0)
            except ProcessLookupError:
                return
            time.sleep(0.1)
        os.kill(process, 9)
        self.fail("a process of an ended test runs on")

    def test_the_linux_run_refuses_a_name_that_macos_could_take_for_another(self):
        # Also outside experiments/: such a name could take the place of the runner itself.
        cases = {
            ("docs/a\u200cb",): "has a character outside ASCII in its path",
            (".github/scripts/run_experiment_te\u017fts.py",): "has a character outside ASCII in its path",
            (".GitAttributes",): "can make the checkout differ from the commit",
        }
        self.write("experiments/test-a.sh", PASSES)
        for paths, reason in cases.items():
            with self.subTest(paths=paths):
                for path in paths:
                    self.write(path, "text\n")
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn(reason, output)
                self.assertNotIn("running: ", output)
                for path in paths:
                    (self.root / path).unlink()

    def test_a_listed_test_that_the_commit_lacks_is_not_started(self):
        self.listed(self.LISTED[1:])
        head = self.commit()
        self.listed(self.LISTED[:1])
        status, output = self.start("--macos", head)
        self.assertEqual(status, 1, output)
        self.assertIn(f"::error::{self.LISTED[0]} is not a file of the commit.", output)
        self.assertIn("2 passed, 1 failed, 0 not run", output)

    def run_without_a_test(self):
        """Commit and run the script as the macOS job does on Linux."""
        head = self.commit()
        return self.start("--macos-no-test", head)

    def test_without_a_test_the_run_says_so_and_reports_nothing_as_passed(self):
        for path in self.LISTED:
            self.write(path, '#!/bin/sh\necho "FAILED: it was started"\n')
        status, output = self.run_without_a_test()
        self.assertEqual(status, 0, output)
        reason = "no file that the macOS job tests differs from the main branch"
        self.assertEqual(output, "".join(f"not run: {path}: {reason}\n" for path in self.LISTED) + f"no macOS test run: {reason}.\n")

    def test_without_a_test_a_workspace_is_named_as_on_a_mac(self):
        self.listed()
        self.write("experiments/one/Cargo.toml", "[workspace]\n")
        status, output = self.run_without_a_test()
        self.assertEqual(status, 0, output)
        self.assertIn("Rust tests not run: experiments/one: ", output)

    def test_without_a_test_the_names_and_the_files_are_still_checked(self):
        cases = {
            "experiments/f3-s3/other": "differs only in case from another path",
            "docs/a\u200cb": "has a character outside ASCII in its path",
            "experiments/note": "holds the character U+0001",
            "experiments/test.sh": "is named almost like a test",
        }
        self.listed()
        for path, reason in cases.items():
            with self.subTest(path):
                self.write(path, "\x01\n" if path == "experiments/note" else "text\n")
                status, output = self.run_without_a_test()
                self.assertEqual(status, 1, output)
                self.assertIn("no macOS test run", output)
                self.assertNotIn("passed", output)
                (self.root / path).unlink()

    def test_without_a_test_a_listed_test_that_the_commit_lacks_fails(self):
        self.listed(self.LISTED[1:])
        status, output = self.run_without_a_test()
        self.assertEqual(status, 1, output)
        self.assertIn(f"::error::{self.LISTED[0]} is not a file of the commit.", output)

    def test_a_refused_file_starts_no_listed_test(self):
        self.listed()
        self.write("experiments/note", "\x01\n")
        status, output = self.run_macos()
        self.assertEqual(status, 1, output)
        self.assertIn("0 passed, 0 failed, 3 not run", output)


class PythonTests(ExperimentTests):
    """The Python tests, beside one script test that passes."""

    def setUp(self):
        super().setUp()
        self.write("experiments/test-shell.sh", PASSES)

    def test_a_python_test_runs_alone_and_can_import_the_file_beside_it(self):
        self.write("experiments/F9-S-1/judge.py", "NAME = __file__\n")
        body = "import judge, sys; self.assertTrue(judge.NAME.endswith('F9-S-1/judge.py')); self.assertNotIn('judged', sys.modules)"
        self.write("experiments/F9-S-1/test_judge.py", PYTHON.format(body))
        self.write("experiments/F9-S-2/judge.py", "raise SystemExit('the other judge.py')\n")
        self.write("experiments/F9-S-2/test_other.py", PYTHON.format("import sys; self.assertNotIn('judge', sys.modules)"))
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/test_judge.py\n", output)
        self.assertIn("passed: experiments/F9-S-2/test_other.py\n", output)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_a_python_test_gets_no_outside_package_and_no_python_setting(self):
        body = "import sys; self.assertEqual((sys.flags.no_site, sys.flags.isolated), (1, 1))"
        self.write("experiments/test_a.py", PYTHON.format(body))
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_a_python_test_that_fails_or_checks_nothing_fails(self):
        cases = {
            "fails": PYTHON.format("self.fail('wrong')"),
            "skips all": PYTHON.format("self.skipTest('ok')"),
            "holds no test": PYTHON.replace("test_made", "made"),
            "holds no test and prints ok": "print('x ... ok')\nprint('ok')\n" + PYTHON.replace("test_made", "made"),
            "skips all and prints ok": "print('x ... ok')\nprint('ok')\n" + PYTHON.format("self.skipTest('no')"),
            "expects to fail": PYTHON.format("self.fail('no')").replace("    def", "    @unittest.expectedFailure\n    def"),
            "expects to fail and passes": PYTHON.format("pass").replace("    def", "    @unittest.expectedFailure\n    def"),
            "passes one and fails one": PYTHON.format("pass\n\n    def test_more(self):\n        self.fail('no')"),
            "cannot be imported": "import missing\n" + PYTHON.format("pass"),
        }
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/F9-S-1/test_judge.py", text)
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/F9-S-1/test_judge.py ", output)
                self.assertIn("1 passed, 1 failed, 0 not run", output)

    def test_a_python_test_that_leaves_a_part_out_fails(self):
        more = "\n\n    def test_more(self):\n        "
        parts = "for part in range(2):\n            with self.subTest(part=part):\n                "
        cases = {
            "a skipped test": PYTHON.format("pass" + more + "self.skipTest('no')"),
            "a skipped class": PYTHON.format("pass") + "\n\n@unittest.skip('no')\nclass More(Made):\n    pass\n",
            "a skipped subtest": PYTHON.format(parts + "if part: self.skipTest('no')"),
            "a passed subtest in a skipped test": PYTHON.format(parts + "pass\n        self.skipTest('no')"),
            "a test that is expected to fail": PYTHON.format("pass\n\n    @unittest.expectedFailure" + more[1:] + "self.fail('no')"),
        }
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/test_a.py", text.replace('\n\nif __name__ == "__main__":\n    unittest.main()\n', "\n"))
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("A test was skipped or is expected to fail.\n", output)
                self.assertIn("::error::experiments/test_a.py ended with status 1.", output)

    def test_a_python_test_that_never_starts_its_checks_fails(self):
        cases = {
            "a coroutine": PYTHON.format("self.fail('never seen')").replace("def", "async def"),
            "a generator": PYTHON.format("yield self.fail('never seen')"),
            "a function outside a class": PYTHON.format("pass") + "\n\ndef test_more():\n    raise ValueError('never seen')\n",
        }
        quiet = "import warnings\n\nwarnings.simplefilter('ignore')\n"
        self.write("experiments/judge.py", quiet)
        cases["a coroutine in a file that turns warnings off"] = quiet + cases["a coroutine"]
        cases["a generator beside a file that turns warnings off"] = "import judge\n" + cases["a generator"]
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/test_a.py", text.replace("    unittest.main()", "    pass"))
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/test_a.py ended with status 1.", output)

    def test_a_python_test_with_every_usual_part_passes(self):
        text = """import unittest


def helper():
    return 1


class Made(unittest.IsolatedAsyncioTestCase):
    @classmethod
    def setUpClass(cls):
        cls.value = helper()

    async def test_later(self):
        self.assertEqual(self.value, 1)

    def test_parts(self):
        for part in range(2):
            with self.subTest(part=part):
                self.assertLess(part, 2)
"""
        self.write("experiments/test_a.py", text)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/test_a.py\n", output)

    def test_a_function_outside_a_class_is_named(self):
        self.write(
            "experiments/judge.py",
            "def wrapped(function):\n    return lambda: function()\n\n\ndef taken(function):\n    return None\n\n\ntest_star = wrapped(print)\n",
        )
        more = "test_more = judge.wrapped(print)\n"
        imported = "from judge import wrapped as test_more\n\n"
        cases = {
            "plain": "def test_more():\n    pass\n",
            "async": "async def test_more():\n    pass\n",
            "async and replaced by its decorator": "@judge.taken\nasync def test_more():\n    pass\n",
            "wrapped by a function of another file": "@judge.wrapped\ndef test_more():\n    pass\n",
            "replaced by its decorator": "@judge.taken\ndef test_more():\n    pass\n",
            "removed again": "def test_more():\n    pass\n\n\ndel test_more\n",
            "below a condition that does not hold": "if not judge:\n\n    def test_more():\n        pass\n",
            "lambda": "test_more = lambda: None\n",
            "assigned": more,
            "an object that can be called": "test_more = unittest.FunctionTestCase(print)\n",
            "from a star import": "from judge import *\n",
            "imported and defined again": imported + "\n@judge.taken\ndef test_more():\n    pass\n",
            "imported and assigned again": imported + more,
            "imported and assigned below if": imported + "if judge:\n    " + more,
            "imported and assigned below try": imported + "try:\n    " + more + "finally:\n    pass\n",
            "imported and assigned below except": imported + "try:\n    judge.gone\nexcept AttributeError:\n    " + more,
            "imported and assigned below with": imported + "with open(__file__):\n    " + more,
            "imported and assigned below for": imported + "for part in range(1):\n    " + more,
            "imported and bound by for": imported + "for test_more in [judge.wrapped(print)]:\n    pass\n",
            "imported and deleted": imported + "del test_more\n" + imported,
            "imported and annotated": imported + "test_more: object\n",
            "imported and named in a global statement": imported + "\ndef helper():\n    global test_more\n    return test_more\n",
            "imported and bound in a function": imported + "\ndef bind():\n    global test_more\n    " + more + "\n\nbind()\n",
        }
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/test_a.py", "import judge\n" + PYTHON.format("pass") + "\n\n" + text)
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertRegex(output, r"(?m)^test_(more|star) stands outside a class, where unittest does not run it\.$")
                self.assertIn("::error::experiments/test_a.py ended with status 1.", output)

    def test_another_name_of_a_file_is_no_test_outside_a_class(self):
        self.write("experiments/judge.py", "def testimony():\n    return 1\n")
        cases = {
            "imported": "from doctest import testmod\n\nfrom judge import testimony\n",
            "imported with the name of a test": "from judge import testimony\nfrom judge import testimony as test_ok\n",
            "imported in two places": "try:\n    from judge import testimony\nexcept ImportError:\n    from judged import testimony\n",
            "no function": "from judge import testimony\n\ntest_folder = 'made up'\n",
            "a class": "from judge import testimony\n\n\nclass test_data:\n    pass\n\n\n",
            "a name in a function": "from judge import testimony\n\n\ndef helper():\n    def test_made():\n        pass\n\n    testimony = test_made\n    return testimony\n\n\n",
        }
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/test_a.py", text + PYTHON.format("self.assertEqual(testimony(), 1)"))
                status, output = self.run_check()
                self.assertEqual(status, 0, output)

    def test_a_cache_in_the_checkout_is_not_read(self):
        self.write(".gitignore", "__pycache__/\n")
        self.write("experiments/judge.py", "OK = 1\n")
        py_compile.compile(
            str(self.root / "experiments/judge.py"),
            invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH,
        )
        self.write("experiments/judge.py", "OK = 0\n")
        self.write("experiments/test_a.py", "import judge\n" + PYTHON.format("self.assertEqual(judge.OK, 1)"))
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/test_a.py ended with status 1.", output)

    def test_the_module_fixtures_of_a_python_test_run(self):
        fixtures = "def setUpModule():\n    print('set up')\n\n\ndef tearDownModule():\n    print('torn down')\n\n\n"
        self.write("experiments/test_a.py", fixtures + PYTHON.format("pass"))
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("set up\n", output)
        self.assertIn("torn down\n", output)

    def test_a_python_test_that_ends_before_its_last_test_fails(self):
        more = "\n\n    def test_more(self):\n        self.fail('never seen')"
        cases = {
            "in a test": PYTHON.format("pass" + more.replace("self.fail('never seen')", "import os; os._exit(0)")),
            "on import": "raise SystemExit(0)\n" + PYTHON.format("pass"),
            "at once on import": "import os\nos._exit(0)\n" + PYTHON.format("pass"),
        }
        for name, text in cases.items():
            with self.subTest(name):
                self.write("experiments/test_a.py", text)
                status, output = self.run_check()
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/test_a.py ended before all of its tests had run.", output)

    def test_no_other_file_runs_in_place_of_a_python_test(self):
        self.write("experiments/test_a.py", PYTHON.format("self.fail('the real one')"))
        self.write("experiments/test_a/__init__.py", PYTHON.format("pass"))
        self.write("experiments/test_b.c.py", PYTHON.format("self.fail('the real one')"))
        self.write("experiments/test_b/__init__.py", "")
        self.write("experiments/test_b/c.py", PYTHON.format("pass"))
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        for name in ("test_a.py", "test_b.c.py"):
            self.assertIn(f"::error::experiments/{name} ended with status 1.", output)

    def test_no_file_of_the_checkout_replaces_the_standard_library(self):
        for name in ("unittest", "pathlib", "importlib", "json"):
            for folder in ("", "experiments/"):
                self.write(f"{folder}{name}.py", "raise SystemExit('the wrong module')\n")
        self.write("experiments/test_a.py", PYTHON.format("import json"))
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_a_python_test_without_a_main_part_runs(self):
        self.write("experiments/test_a.py", PYTHON.format("print('it ran')").partition("if __name__")[0])
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("it ran\n", output)

    def test_a_folder_that_python_cannot_delete_ends_no_run_early(self):
        # Python before 3.12.4 gives up on a folder this deep with a RecursionError.
        deep = "import os, sys; os.chdir(sys.pycache_prefix); [(os.mkdir('a'), os.chdir('a')) for _ in range(1200)]"
        self.write("experiments/test_a.py", PYTHON.format(deep))
        _, output = self.run_check()
        self.assertNotIn("Traceback", output)
        self.assertIn("A green run is no spike result", output)

    def test_a_python_test_alone_is_not_enough(self):
        (self.root / "experiments/test-shell.sh").unlink()
        self.write("experiments/test_a.py", PYTHON.format("pass"))
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("passed: experiments/test_a.py\n", output)
        self.assertIn("::error::No shell test to run was found.", output)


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
            "F9-S-4/fuzz/Cargo.toml",
            "F9-S-4/fuzz/part/Cargo.toml",
            "F9-S-5/Cargo.toml",
            "F9-S-5/tool/Cargo.lock",
        ):
            self.write(f"experiments/{path}", "")
        for folder, text in (
            ("own", "[package]\nname = 'own'\n[workspace]\n"),
            ("dotted", "workspace.members = []\n"),
            ("broken", "[workspace\n"),
            ("deep", "a = " + "[" * 100000 + "\n"),
            ("part", "[package]\nversion.workspace = true\n"),
        ):
            self.write(f"experiments/F9-S-5/{folder}/Cargo.toml", text)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        reason = "no accepted record admits cargo and outside packages for this job (ADR 0054)"
        named = [line for line in output.splitlines() if line.startswith("Rust tests not run: ")]
        parts = ("", "/broken", "/deep", "/dotted", "/own", "/tool")
        folders = ("F9-S-1", "F9-S-2", "F9-S-3/fuzz", "F9-S-4/fuzz", *(f"F9-S-5{part}" for part in parts))
        self.assertEqual(named, [f"Rust tests not run: experiments/{folder}: {reason}" for folder in folders])
        self.assertFalse((self.root / "stub/cargo.ran").exists())

    def test_names_a_workspace_at_the_top_of_the_folder(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/Cargo.toml", "")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("Rust tests not run: experiments: ", output)

    def test_names_a_workspace_whose_manifest_a_test_changes(self):
        self.write("experiments/test-a.sh", f"{PASSES}: > experiments/F9-S-1/part/Cargo.toml\n")
        self.write("experiments/F9-S-1/Cargo.toml", "")
        self.write("experiments/F9-S-1/part/Cargo.toml", "[workspace]\n")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("Rust tests not run: experiments/F9-S-1/part: ", output)

    def test_names_a_workspace_whose_manifest_is_a_submodule(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/F9-S-1/Cargo.toml", "")
        self.git("init", "-q", "experiments/F9-S-1/part/Cargo.toml")
        self.git("-C", "experiments/F9-S-1/part/Cargo.toml", "commit", "-q", "--allow-empty", "-m", "test")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("Rust tests not run: experiments/F9-S-1/part: ", output)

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


class ReviewTests(ExperimentTests):
    """No test starts while a file breaks a rule for the files under experiments/."""

    def setUp(self):
        super().setUp()
        self.write("experiments/test-a.sh", PASSES)

    def refused(self, name, reason):
        """Check that the run names the file with the reason and starts no test."""
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn(f"::error::experiments/{name} {reason}", output)
        self.assertNotIn("running: ", output)
        self.assertNotIn("ok: a check", output)

    def test_plain_text_is_accepted(self):
        self.write("experiments/F9-S-1/README.md", "# Caf\u00e9 ~\n\n\ttext without an end of line")
        self.write("experiments/F9-S-1/run", PASSES, 0o755)
        self.write("experiments/F9-S-1/empty", "")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_a_form_of_the_name_utf_8_is_accepted(self):
        cases = {
            "plain": "# coding: utf-8\na = '\u00e9'\n",
            "capital letters and an underscore": "# coding=UTF_8\na = '\u00e9'\n",
            "an ending that Python drops": "# coding: utf-8-unix\na = '\u00e9'\n",
            "the form of editors": "#!/x\n# -*- coding: utf-8 -*-\na = '\u00e9'\n",
            "the first of two names counts": "# coding: utf-8, coding: utf-7\na = '+AGk-'\n",
            "the third line": "# text\n\n# coding: utf-7\na = '+AGk-'\n",
            "no comment": "coding = 1\na = '+AGk-'\n",
        }
        for number, text in enumerate(cases.values()):
            for name in ("README.md", "run.sh", "judge", "judge.py"):
                self.write(f"experiments/F9-S-{number}/{name}", text)
        status, output = self.run_check()
        self.assertEqual(status, 0, output)

    def test_a_file_that_names_another_encoding_is_refused(self):
        # Python decodes a started script in blocks. At the border of two blocks the decoder of idna
        # gives a part of this text twice, so the hidden line stands in a string here, and for
        # Python once more outside of it.
        quotes, hidden = '"' * 3, "\nprint('hidden')\n"
        stops = "#a.\n" * 2047 + "#a." + "." * len(f"{hidden}{quotes} #.")
        cases = {
            "another text for a started script only": f"# coding: idna\n{stops}\na = {quotes}{hidden}{quotes} #.\n{quotes} #{quotes}\n",
            "a shifted letter": "# coding: utf-7\na = '+AGk-'\n",
            "in the second line": "#!/x\n# coding=utf-7\na = '+AGk-'\n",
            "after a blank line": " \t\n \t# vim: fileencoding=UTF_7\na = '+AGk-'\n",
            "after another name": "# coding: utf-8\n# coding: utf-7\na = '+AGk-'\n",
            "after a name that Python does not know": "# coding: made-up\n# coding: utf-7\na = '+AGk-'\n",
            "after code": "a = 1\n# coding: utf-7\nb = '+AGk-'\n",
            "a line break in a comment": "# coding: utf-7\n# +AAo-raise SystemExit(0)\n",
            "an escape sequence": "# coding: unicode_escape\na = '\\x41'\n",
            "one byte for each letter": "# coding: latin-1\na = '\u00e9'\n",
            "a name with an ending that Python drops": "# coding: latin-1-unix\na = '\u00e9'\n",
            "text that cannot be read": "# coding: ascii\na = '\u00e9'\n",
            "a first line that cannot be read": "# coding: ascii \u00e9\n",
            "two bytes for each letter": "# coding: utf-16\na = 1\n",
            "the same text": "# coding: latin-1\na = 1\n",
            "a name of UTF-8 that has a decoder of its own": "# coding: utf8\na = '\u00e9'\n",
            "a name that Python does not know": "# Decoding: results\na = 1\n",
            "a name that Python does not know in the second line": "#!/x\n# coding: made-up\na = 1\n",
            "a name that is no encoding of text": "# Encoding: base64\na = 1\n",
            "a name that no line can be read with": "# coding: undefined\na = 1\n",
        }
        for title, text in cases.items():
            for name in ("judge.py", "judge", "README.md"):
                with self.subTest(title, name=name):
                    self.write(f"experiments/{name}", text)
                    self.refused(name, "names an encoding other than utf-8 in its first two lines.")
                    (self.root / "experiments" / name).unlink()

    def test_a_file_with_git_attributes_is_refused(self):
        self.write("experiments/judge.py", "a = 1\n")
        for name in (".gitattributes", "experiments/.gitattributes", "experiments/F9-S-1/deep/.gitattributes"):
            with self.subTest(name):
                self.write(name, "judge.py working-tree-encoding=UTF-7\n")
                base = self.commit()
                (self.root / name).unlink()
                status, output = self.start(base)
                self.assertEqual(status, 1, output)
                self.assertIn(f"::error::{name} can make the checkout differ from the commit.\n", output)
                self.assertNotIn("running: ", output)

    def test_git_attributes_that_reach_no_file_of_the_folder_are_accepted(self):
        self.write("docs/.gitattributes", "* -diff\n")
        base = self.commit()
        self.write(".gitattributes", "* text\n")
        status, output = self.start(base)
        self.assertEqual(status, 0, output)

    def test_a_character_outside_the_list_is_refused(self):
        for code in (0x08, 0x0B, 0x0C, 0x7F, 0x85, 0xA0, 0xAD, 0x34F, 0x430, 0x200B, 0x2028, 0x2066, 0x2713, 0x2800, 0x3164, 0xFE0F, 0xE0170):
            with self.subTest(hex(code)):
                self.write("experiments/judge.py", f"a = '{chr(code)}'\n")
                self.refused("judge.py", f"holds the character U+{code:04X}, which is not in the list PLAIN.")

    def test_a_refused_file_hides_no_test_and_no_workspace_that_does_not_run(self):
        self.write("experiments/F3-S3/test-scripts.sh", PASSES)
        self.write("experiments/F9-S-1/Cargo.toml", "\0")
        self.write("experiments/F9-S-2/Cargo.toml", "")
        self.write("outside/Cargo.toml", "[package]\nname = 'part'\n")
        (self.root / "experiments/F9-S-2/part").mkdir()
        (self.root / "experiments/F9-S-2/part/Cargo.toml").symlink_to("../../../outside/Cargo.toml")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("not run: experiments/F3-S3/test-scripts.sh: it tests scripts written for macOS", output)
        self.assertIn("not run: experiments/test-a.sh: a file is refused\n", output)
        self.assertIn("No test was started, because a file is refused.\n", output)
        self.assertIn("0 passed, 0 failed, 2 not run\n", output)
        for folder in ("F9-S-1", "F9-S-2", "F9-S-2/part"):
            self.assertIn(f"Rust tests not run: experiments/{folder}: ", output)
        self.assertIn("A green run is no spike result", output)

    def test_a_file_that_is_not_plain_text_is_refused(self):
        cases = {
            "bytes that are no UTF-8": (b"\xff\xfe", "is not UTF-8 text."),
            "a zero byte": (b"PK\0", "holds the character U+0000, "),
            "a carriage return": (b"echo no\recho yes\n", "holds the character U+000D, "),
            "an escape sequence": (b"\x1b[2K\n", "holds the character U+001B, "),
            "text that turns its direction": ("a = 1 # \u202e\n".encode(), "holds the character U+202E, "),
            "a byte order mark": (b"\xef\xbb\xbfa = 1\n", "holds the character U+FEFF, "),
        }
        for title, (data, reason) in cases.items():
            for name in ("judge.pyc", "F9-S-1/judge", "F3-S3/test-scripts.sh"):
                with self.subTest(title, name=name):
                    self.write(f"experiments/{name}", "")
                    (self.root / "experiments" / name).write_bytes(data)
                    self.refused(name, reason)
                    (self.root / "experiments" / name).unlink()

    def test_only_a_regular_file_is_accepted(self):
        self.write("outside/judge.py", "")
        self.write("outside/test_judge.py", PYTHON.format("pass"))
        for name, target in (("test_judge.py", "../outside/test_judge.py"), ("judge.py", "../outside/judge.py"), ("judge", "../outside"), ("gone", "nowhere")):
            with self.subTest(name):
                link = self.root / "experiments" / name
                link.symlink_to(target)
                self.refused(name, "is not a regular file.")
                link.unlink()
        self.git("init", "-q", "experiments/module")
        self.git("-C", "experiments/module", "commit", "-q", "--allow-empty", "-m", "test")
        self.refused("module", "is not a regular file.")

    def test_a_file_or_a_folder_that_the_commit_holds_twice_is_refused(self):
        shown, other = (self.file(f'#!/bin/sh\necho "ok: {word}"\n') for word in ("shown", "other"))
        one, two = self.folder((b"test-b.sh", shown)), self.folder((b"test-c.sh", other))
        cases = {
            "a file": ("/F9/test-b.sh", [(b"experiments", self.folder((b"F9", self.folder((b"test-b.sh", shown), (b"test-b.sh", other)))))]),
            "a file, three times": ("/F9/test-b.sh", [(b"experiments", self.folder((b"F9", self.folder(*[(b"test-b.sh", shown)] * 3))))]),
            "a folder": ("/F9", [(b"experiments", self.folder((b"F9", one), (b"F9", two)))]),
            "a file and a folder": ("/F9", [(b"experiments", self.folder((b"F9", shown), (b"F9", two)))]),
            "the whole folder, with another one between": ("", [(b"experiments", one), (b"outside", two), (b"experiments", two)]),
            "a file, once by its whole path": ("/test-b.sh", [(b"experiments", one), (b"experiments/test-b.sh", other)]),
            "a folder, once by its whole path": ("/F9", [(b"experiments", self.folder((b"F9", one))), (b"experiments/F9", two)]),
        }
        base = self.commit()
        for title, (name, entries) in cases.items():
            with self.subTest(title):
                self.check_out(base, *entries)
                status, output = self.start(base)
                self.assertEqual(status, 1, output)
                self.assertIn(f"::error::experiments{name} stands twice in the commit.\n", output)
                self.assertNotIn("running: ", output)

    def test_a_file_is_checked_wherever_the_commit_holds_it(self):
        experiments, attributes = self.folder((b"test-a.sh", self.file(PASSES))), self.file("* working-tree-encoding=UTF-7\n")
        link = self.file("/etc/hostname", b"120000")
        cases = {
            "attributes after a later name": (".gitattributes can make", [(b"experiments", experiments), (b"outside", experiments), (b".gitattributes", attributes)]),
            "attributes by their whole path": ("experiments/.gitattributes can make", [(b"experiments", experiments), (b"experiments/.gitattributes", attributes)]),
            "a link by its whole path": ("experiments/judge.py is not a regular file.", [(b"experiments", experiments), (b"experiments/judge.py", link)]),
            "a text by its whole path": ("experiments/judge.py holds the character U+0008", [(b"experiments", experiments), (b"experiments/judge.py", self.file("\b"))]),
        }
        base = self.commit()
        for title, (refusal, entries) in cases.items():
            with self.subTest(title):
                self.check_out(base, *entries)
                status, output = self.start(base)
                self.assertEqual(status, 1, output)
                self.assertIn(f"::error::{refusal}", output)
                self.assertNotIn("running: ", output)

    def test_a_test_is_found_wherever_the_commit_holds_it(self):
        entries = [(b"experiments", self.folder((b"test-a.sh", self.file(PASSES)))), (b"experiments/F9/test-b.sh", self.file(PASSES))]
        base = self.check_out(self.commit(), *entries)
        status, output = self.start(base)
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9/test-b.sh\n", output)
        self.check_out(base, entries[0])
        status, output = self.start(base)
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/F9/test-b.sh exists at the base commit but not", output)

    def test_a_folder_with_a_similar_name_is_another_one(self):
        for name in ("Experiments", "experiments-old", "experiments ", "old/experiments"):
            self.write(f"{name}/.gitattributes", "* text\n")
            self.write(f"{name}/test-b.sh", "\0")
        status, output = self.run_check()
        self.assertEqual(status, 0, output)
        self.assertIn("1 passed, 0 failed, 0 not run", output)

    def test_anything_else_in_place_of_the_folder_fails(self):
        (self.root / "experiments").rename(self.root / "outside")
        link = self.root / "experiments"
        link.symlink_to("outside")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments is not a regular file.", output)
        link.unlink()
        self.git("init", "-q", "experiments")
        self.git("-C", "experiments", "commit", "-q", "--allow-empty", "-m", "test")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments is not a regular file.", output)
        (self.root / "experiments").rename(self.root / "outside/module")
        self.write("experiments", PASSES)
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::No shell test to run was found.", output)

    def test_every_refused_file_is_named_on_a_line_of_its_own(self):
        self.write("experiments/b\n::stop-commands::x", "\0")
        self.write("experiments/c", "\0")
        status, output = self.run_check()
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/b{U+000A}{U+003A}{U+003A}stop-commands{U+003A}{U+003A}x has another character than", output)
        self.assertIn("\n::error::experiments/c holds the character U+0000, which is not in the list PLAIN.\n", output)
        self.assertNotIn("\n::stop-commands::", output)

    def test_an_entry_below_a_file_is_named_without_its_raw_path(self):
        self.write("experiments/test-a.sh", PASSES)
        base = self.commit()
        file = self.file("x")
        self.check_out(base, (b"experiments", self.folder((b"F9/%0Apassed: x ##[error]y", file), (b"F9", file))))
        status, output = self.start(base)
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/F9/{U+0025}0Apassed{U+003A}{U+0020}x", output)
        self.assertNotIn("%0A", output)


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
        for args in ((), (head, head), ("--independent",), ("--macos",), ("--macos", "--macos"), (head, "--macos")):
            with self.subTest(args=args):
                self.assertEqual(self.start(*args), (2, "usage: run_experiment_tests.py [--macos | --macos-no-test] BASE\n"))

    def test_the_commit_is_listed_from_its_root_in_another_folder(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("other/experiments/test-b.sh", PASSES)
        status, output = self.start(self.commit(), folder="other")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/test-a.sh [Errno 2]", output)
        self.assertNotIn("running: ", output)

    def test_a_base_that_git_does_not_know_stops_the_run(self):
        self.write("experiments/test-a.sh", PASSES)
        status, output = self.run_check("0" * 40)
        self.assertEqual(status, 2, output)
        self.assertNotIn("passed: ", output)

    def test_a_machine_without_git_stops_the_run(self):
        self.write("experiments/test-a.sh", PASSES)
        head = self.commit()
        with mock.patch.dict(os.environ, {"PATH": str(self.root / "nothing")}):
            status, output = self.start(head)
        self.assertEqual(status, 2, output)
        self.assertIn("::error::git cannot compare the two commits.", output)


if __name__ == "__main__":
    unittest.main()
