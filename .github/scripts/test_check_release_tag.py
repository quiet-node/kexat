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
found = [text for part, text in answers.items() if part in " ".join(sys.argv[1:])]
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
            "run": f"{COMMIT} success 42",
            "item": "success",
            "nightly": "nightly-2026-09-26 1.100.0",
            "toolchain": '# A comment.\n\n[toolchain]\nchannel = "1.100.1"\n',
            "damaged": f"{COMMIT} success",
            "tags": "refs/tags/v0.0.1",
        } | changes
        parts = {
            "ref": f"/git/ref/tags/{tag}",
            "object": f"/git/tags/{OBJECT}",
            "place": f"/compare/{COMMIT}...main",
            "run": f"/workflows/harness.yml/runs?head_sha={COMMIT}&event=push&branch=main",
            "item": "/actions/runs/42/jobs",
            "nightly": f"/contents/.github/item-check/nightly.txt?ref={COMMIT}",
            "toolchain": f"/contents/rust-toolchain.toml?ref={COMMIT}",
            "damaged": f"/workflows/damaged-input.yml/runs?head_sha={COMMIT}&event=workflow_dispatch&branch=main",
            "tags": "/git/matching-refs/tags/v0.0.",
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

    def test_the_highest_number(self):
        changes = {"ref": f"tag {OBJECT}", "object": f"true v0.0.10 commit {COMMIT}", "tags": "refs/tags/v0.0.1\nrefs/tags/v0.0.10\nrefs/tags/v0.0.9"}
        self.assertEqual(self.run_script(tag="v0.0.10", **changes).stdout, COMMIT + "\n")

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
            "a failed run": {"run": f"{COMMIT} failure 42"},
            "an unfinished run": {"run": f"{COMMIT} null 42"},
            "no run": {"run": "null null null"},
            "no answer on the run": {"run": None},
            "a failed item check": {"item": "failure"},
            "a skipped item check": {"item": "skipped"},
            "a cancelled item check": {"item": "cancelled"},
            "two item checks, one failed": {"item": "success\nfailure"},
            "no item check": {"item": ""},
            "no answer on the item check": {"item": None},
            "an item check with an older compiler": {"nightly": "nightly-2026-09-26 1.99.0"},
            "an item check with a newer compiler": {"nightly": "nightly-2026-09-26 1.101.0"},
            "an item check with another major version": {"nightly": "nightly-2026-09-26 2.100.0"},
            "a compiler of the item check without a version": {"nightly": "nightly-2026-09-26"},
            "two compilers of the item check": {"nightly": "nightly-2026-09-26 1.100.0\nnightly-2026-09-27 1.100.0"},
            "no answer on the compiler of the item check": {"nightly": None},
            "a release with another compiler": {"toolchain": 'channel = "1.101.0"'},
            "a release with a compiler without a number": {"toolchain": 'channel = "stable"'},
            "a release with two compilers": {"toolchain": 'channel = "1.100.1"\nchannel = "1.100.1"'},
            "no answer on the compiler of the release": {"toolchain": None},
            "a failed run with damaged input": {"damaged": f"{COMMIT} failure"},
            "an unfinished run with damaged input": {"damaged": f"{COMMIT} null"},
            "no run with damaged input": {"damaged": "null null"},
            "no answer on the run with damaged input": {"damaged": None},
            "a higher number before": {"tags": "refs/tags/v0.0.1\nrefs/tags/v0.0.10"},
            "another tag that is no version": {"tags": "refs/tags/v0.0.1\nrefs/tags/v0.0.0-old"},
            "a list without the tag": {"tags": "refs/tags/v0.0.10"},
            "no answer on the tags": {"tags": None},
        }
        for name, change in cases.items():
            with self.subTest(name):
                result = self.run_script(**change)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")
                self.assertIn("::error::", result.stderr)

    def test_names_that_are_no_trial_version(self):
        for tag in ("0.0.1", "v0.0", "v0.0.0", "v0.0.01", "v0.0.1-rc", "v0.0.1\n", "v0.0.1/x", "v0.0.10000", "v0.1.0", "v1.0.1", "main"):
            with self.subTest(tag):
                result = self.run_script(tag=tag)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("not v0.0. and a number up to 9999", result.stderr)


if __name__ == "__main__":
    unittest.main()
