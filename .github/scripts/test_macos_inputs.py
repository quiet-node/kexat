"""Tests for macos_inputs.py, each case built as a commit in a temporary git repository."""

import subprocess
import sys
from pathlib import Path

from test_run_experiment_tests import ExperimentTests

SCRIPT = Path(__file__).resolve().with_name("macos_inputs.py")


class InputsTests(ExperimentTests):
    INPUTS = (
        "experiments/F3-S3/guest.sh",
        "experiments/F3-S3/deeper/note",
        "experiments/host.sh",
        "experiments/CLEANUP.md",
        ".github/scripts/run_experiment_tests.py",
        ".github/scripts/macos_inputs.py",
        ".github/workflows/harness.yml",
    )

    def setUp(self):
        super().setUp()
        for path in (*self.INPUTS, "experiments/QA-S-1/run.sh"):
            self.write(path, "one\n")
        self.base = self.commit()

    def answer(self, base=None):
        command = [sys.executable, "-I", str(SCRIPT), base or self.base]
        done = subprocess.run(command, cwd=self.root, env=self.env(), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60)
        return done.returncode, done.stdout

    def differs(self, expected):
        self.commit()
        self.assertEqual(self.answer(), (0, f"{expected}\n"))
        self.git("reset", "-q", "--hard", self.base)

    def test_no_difference(self):
        self.differs("unchanged")

    def test_a_change_of_each_input_counts(self):
        for path in self.INPUTS:
            with self.subTest(path):
                self.write(path, "two\n")
                self.differs("changed")

    def test_a_removed_a_renamed_and_an_added_input_and_a_changed_mode_count(self):
        (self.root / "experiments/host.sh").unlink()
        self.differs("changed")
        self.git("mv", "experiments/F3-S3/guest.sh", "outside.sh")
        self.differs("changed")
        self.write("experiments/new.sh", "one\n")
        self.differs("changed")
        self.write("experiments/host.sh", "one\n", 0o755)
        self.differs("changed")

    def test_a_folder_of_the_inputs_that_becomes_a_file_counts(self):
        self.git("rm", "-r", "-q", "experiments/F3-S3")
        self.write("experiments/F3-S3", "one\n")
        self.differs("changed")

    def test_other_files_do_not_count(self):
        for path in ("experiments/QA-S-1/run.sh", "experiments/QA-S-1/new", "docs/x.md", ".github/scripts/other.py", ".github/workflows/other.yml", "experiments-old/a", "old/experiments/host.sh"):
            with self.subTest(path):
                self.write(path, "two\n")
                self.differs("unchanged")

    def test_a_commit_that_git_does_not_know_gives_no_answer(self):
        status, output = self.answer("0" * 40)
        self.assertNotEqual(status, 0, output)
        self.assertNotIn("changed\n", output)

    def test_another_call_gives_no_answer(self):
        for arguments in ((), ("--stat",), ("HEAD", "HEAD")):
            with self.subTest(arguments):
                done = subprocess.run([sys.executable, "-I", str(SCRIPT), *arguments], cwd=self.root, env=self.env(), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60)
                self.assertEqual((done.returncode, done.stdout), (2, "usage: macos_inputs.py COMMIT\n"))
