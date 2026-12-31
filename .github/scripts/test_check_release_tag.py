"""Tests of check_release_tag.sh with a stand-in for `gh`."""

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check_release_tag.sh")
OBJECT, COMMIT = "a" * 40, "b" * 40
# Answers with the line that the variable ANSWERS holds for the last part of the address, or fails as gh does.
GH = """#!/usr/bin/env python3
import json, os, sys
answers = json.loads(os.environ["ANSWERS"])
found = [text for part, text in answers.items() if part in sys.argv[2]]
if not found:
    sys.exit('gh: Not Found (HTTP 404)')
print(found[0])
"""


class CheckReleaseTag(unittest.TestCase):
    def run_script(self, tag="v0.0.1", **changes):
        answers = {
            "ref": f"tag {OBJECT}",
            "object": f"true v0.0.1 commit {COMMIT}",
            "place": "ahead",
            "run": f"{COMMIT} success",
        } | changes
        parts = {
            "ref": "/git/ref/tags/v0.0.1",
            "object": f"/git/tags/{OBJECT}",
            "place": f"/compare/{COMMIT}...main",
            "run": f"/workflows/harness.yml/runs?head_sha={COMMIT}&event=push&branch=main",
        }
        with tempfile.TemporaryDirectory() as folder:
            gh = Path(folder, "gh")
            gh.write_text(GH, encoding="utf-8")
            gh.chmod(0o755)
            env = {
                "PATH": f"{folder}:{os.environ['PATH']}",
                "ANSWERS": json.dumps({parts[name]: text for name, text in answers.items() if text is not None}),
            }
            return subprocess.run(["bash", str(SCRIPT), "owner/name", tag], env=env, capture_output=True, text=True, check=False)

    def test_a_signed_tag_on_a_green_commit_of_main(self):
        for place in ("ahead", "identical"):
            with self.subTest(place):
                result = self.run_script(place=place)
                self.assertEqual((result.returncode, result.stdout), (0, COMMIT + "\n"), result.stderr)

    def test_refusals(self):
        cases = {
            "no annotated tag": {"ref": f"commit {COMMIT}"},
            "no tag": {"ref": None},
            "no signature": {"object": f"false v0.0.1 commit {COMMIT}"},
            "no answer on the signature": {"object": None},
            "signed under another name": {"object": f"true v0.0.2 commit {COMMIT}"},
            "a tag of a tree": {"object": f"true v0.0.1 tree {COMMIT}"},
            "behind main": {"place": "behind"},
            "beside main": {"place": "diverged"},
            "no answer on main": {"place": None},
            "a failed run": {"run": f"{COMMIT} failure"},
            "an unfinished run": {"run": f"{COMMIT} null"},
            "no run": {"run": "null null"},
            "no answer on the run": {"run": None},
        }
        for name, change in cases.items():
            with self.subTest(name):
                result = self.run_script(**change)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")
                self.assertIn("::error::", result.stderr)

    def test_names_that_are_no_trial_version(self):
        for tag in ("0.0.1", "v0.0", "v0.0.0", "v0.0.01", "v0.0.1-rc", "v0.0.1\n", "v0.0.1/x", "v0.1.0", "v1.0.1", "main"):
            with self.subTest(tag):
                result = self.run_script(tag=tag)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("not v0.0. and a number", result.stderr)


if __name__ == "__main__":
    unittest.main()
