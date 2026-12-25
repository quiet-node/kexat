"""Tests for .claude/proof-box.py that need no systemd: every case must end before the command starts.

What the box refuses is shown by `proof-box.py --self-test` on the development server, because the
hosted runners do not offer what the box needs.
"""

import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[2] / ".claude" / "proof-box.py"


def load():
    """Return the script as a module."""
    spec = importlib.util.spec_from_file_location("proof_box", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BOX = load()


class ProofBoxTest(unittest.TestCase):
    """Each case gets a folder laid out like a Keel round, and a file that the command would make."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.round = Path(folder.name).resolve()
        self.scratch = self.round / "scratch" / "tests-a"
        self.scratch.mkdir(parents=True)
        (self.round / "head").mkdir()
        (self.round / "head" / ".git").write_text("gitdir: /nonexistent\n", encoding="utf-8")
        (self.round / "plan.json").write_text("{}", encoding="utf-8")
        self.mark = self.scratch / "ran"

    def refused(self, *arguments):
        """Run the script and check that it says so and that the command did not run."""
        done = subprocess.run([sys.executable, "-I", SCRIPT, *arguments], capture_output=True, text=True, check=False)
        self.assertEqual(done.returncode, BOX.REFUSED, done.stderr)
        self.assertIn("proof-box: nothing was run: ", done.stderr)
        self.assertFalse(self.mark.exists())
        return done.stderr

    def test_a_scratch_folder_of_a_round_is_accepted(self):
        self.assertEqual(BOX.round_of(str(self.scratch)), str(self.round))

    def test_every_other_folder_is_refused(self):
        link = self.round / "scratch" / "link"
        link.symlink_to(self.scratch)
        folders = [Path("/"), Path.home(), self.round, self.round / "head", self.round / "scratch", link,
                   self.scratch / "..", self.round / "scratch" / "missing"]
        for folder in folders:
            with self.subTest(folder=folder):
                self.refused(folder, "touch", self.mark)

    def test_a_folder_outside_a_round_is_refused(self):
        for name in ("plan.json", "head/.git"):
            with self.subTest(missing=name):
                file = self.round / name
                text = file.read_text(encoding="utf-8")
                file.unlink()
                self.refused(self.scratch, "touch", self.mark)
                file.write_text(text, encoding="utf-8")

    def test_a_head_that_is_a_link_is_refused(self):
        (self.round / "head").rename(self.round / "other")
        (self.round / "head").symlink_to(self.round / "other")
        self.refused(self.scratch, "touch", self.mark)

    def test_a_missing_program_starts_nothing(self):
        for tool in range(len(BOX.TOOLS)):
            tools = [*BOX.TOOLS]
            tools[tool] = "/nonexistent"
            with self.subTest(tool=BOX.TOOLS[tool]), mock.patch.object(BOX, "TOOLS", tools), \
                    mock.patch.object(BOX.subprocess, "run") as run, self.assertRaises(BOX.BoxError):
                BOX.run(str(self.scratch), ["true"])
            run.assert_not_called()

    def test_the_inner_steps_start_nothing_outside_the_box(self):
        self.refused("--limits", self.scratch, str(os.getpid()), "touch", self.mark)
        facts = '{"caller": %d, "head": "%s", "scratch": "%s", "outside": []}' % (
            os.getpid(), self.round / "head", self.scratch)
        self.refused("--probe", facts, "touch", self.mark)

    def test_a_missing_command_is_refused(self):
        self.refused()
        self.refused(self.scratch)
        self.refused("--unknown", self.scratch)


if __name__ == "__main__":
    unittest.main()
