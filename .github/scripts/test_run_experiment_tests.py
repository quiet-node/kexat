"""Tests for run_experiment_tests.py, on made-up test files and a stub cargo in a temporary folder.

No file of the real experiments/ folder is started here.
"""

import hashlib
import os
import shutil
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

    def run_check(self, mode, base=None, runner="github-hosted"):
        """Commit, run the script against `base` or that commit, and return its status and output."""
        head = self.commit()
        return self.start(mode, base or head, runner=runner)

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
    """The mode `scripts`."""

    def test_runs_every_test_script_and_names_it(self):
        self.write("experiments/test-top.sh", PASSES)
        self.write("experiments/F9-S-1/test-guest.sh", PASSES)
        self.write("experiments/F9-S-1/deep/test-deep.sh", PASSES)
        status, output = self.run_check("scripts")
        self.assertEqual(status, 0, output)
        for name in ("test-top.sh", "F9-S-1/test-guest.sh", "F9-S-1/deep/test-deep.sh"):
            self.assertIn(f"passed: experiments/{name}\n", output)
        self.assertIn("3 passed, 0 failed, 0 not run", output)

    def test_starts_a_test_with_the_shell_of_its_first_line(self):
        self.write("stub/sh", '#!/bin/bash\necho "ok: started by sh"\n', 0o755)
        self.write("stub/bash", '#!/bin/sh\necho "ok: started by bash"\n', 0o755)
        self.write("experiments/test-a.sh", "#!/bin/sh\n")
        self.write("experiments/test-b.sh", "#!/bin/bash\n")
        status, output = self.run_check("scripts")
        self.assertEqual(status, 0, output)
        self.assertIn("ok: started by sh\npassed: experiments/test-a.sh\n", output)
        self.assertIn("ok: started by bash\npassed: experiments/test-b.sh\n", output)

    def test_another_first_line_fails(self):
        for first in ("#!/usr/bin/env python3", "#!/bin/zsh", 'echo "ok: no first line"', ""):
            with self.subTest(first=first):
                self.write("experiments/test-a.sh", first + "\n")
                status, output = self.run_check("scripts")
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/test-a.sh", output)

    def test_a_failed_test_fails_the_run_and_the_others_still_run(self):
        self.write("experiments/test-a.sh", '#!/bin/sh\necho "ok: one"\necho "FAILED: two"\nexit 1\n')
        self.write("experiments/test-b.sh", PASSES)
        status, output = self.run_check("scripts")
        self.assertEqual(status, 1, output)
        self.assertIn("FAILED: two", output)
        self.assertIn("::error::experiments/test-a.sh ended with status 1.", output)
        self.assertIn("passed: experiments/test-b.sh\n", output)
        self.assertIn("1 passed, 1 failed, 0 not run", output)

    def test_a_test_that_reports_no_check_fails(self):
        self.write("experiments/test-a.sh", '#!/bin/sh\necho "all fine, not ok: at all"\n')
        status, output = self.run_check("scripts")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/test-a.sh reports no check that passed.", output)

    def test_a_test_that_exists_for_macos_only_is_named_and_not_run(self):
        self.write("experiments/test-a.sh", PASSES)
        self.write("experiments/F3-S3/test-scripts.sh", '#!/bin/bash\ntouch "$0.ran"\n')
        status, output = self.run_check("scripts")
        self.assertEqual(status, 0, output)
        self.assertIn("not run: experiments/F3-S3/test-scripts.sh: ", output)
        self.assertIn("1 passed, 0 failed, 1 not run", output)
        self.assertFalse((self.root / "experiments/F3-S3/test-scripts.sh.ran").exists())

    def test_a_new_folder_with_the_same_file_name_runs(self):
        self.write("experiments/F9-S-1/test-scripts.sh", PASSES)
        status, output = self.run_check("scripts")
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/test-scripts.sh\n", output)

    def test_a_python_test_runs_alone_and_can_import_the_file_beside_it(self):
        self.write("experiments/F9-S-1/judge.py", "import sys\nFOLDER = sys.path[0]\n")
        body = "import judge, sys; self.assertTrue(judge.FOLDER.endswith('F9-S-1')); self.assertNotIn('judged', sys.modules)"
        self.write("experiments/F9-S-1/test_judge.py", PYTHON.format(body))
        self.write("experiments/F9-S-2/judge.py", "raise SystemExit('the other judge.py')\n")
        self.write("experiments/F9-S-2/test_other.py", PYTHON.format("import sys; self.assertNotIn('judge', sys.modules)"))
        status, output = self.run_check("scripts")
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/test_judge.py\n", output)
        self.assertIn("passed: experiments/F9-S-2/test_other.py\n", output)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_a_python_test_gets_no_outside_package_and_no_python_setting(self):
        body = "import sys; self.assertEqual((sys.flags.no_site, sys.flags.ignore_environment), (1, 1))"
        self.write("experiments/test_a.py", PYTHON.format(body))
        status, output = self.run_check("scripts")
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
                status, output = self.run_check("scripts")
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/F9-S-1/test_judge.py ", output)
                self.assertIn("1 passed, 1 failed, 0 not run", output)

    def test_a_python_test_that_skips_a_part_passes(self):
        both = PYTHON.format("self.skipTest('no')\n\n    def test_more(self):\n        pass")
        self.write("experiments/test_a.py", both)
        status, output = self.run_check("scripts")
        self.assertEqual(status, 0, output)

    def test_nothing_to_run_fails(self):
        self.write("experiments/README.md", "text\n")
        self.assertEqual(self.run_check("scripts")[0], 1)
        self.write("experiments/F3-S3/test-scripts.sh", PASSES)
        status, output = self.run_check("scripts")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::No test ran.", output)

    def test_a_missing_folder_fails(self):
        self.assertEqual(self.run_check("scripts")[0], 1)

    def test_a_test_that_the_base_has_and_the_head_lacks_fails(self):
        gone = ("test-b.sh", "F9-S-1/test-guest.sh", "F3-S3/test-scripts.sh", "F9-S-1/test_judge.py")
        self.write("experiments/test-a.sh", PASSES)
        for name in gone:
            self.write(f"experiments/{name}", PASSES)
        self.write("experiments/F9-S-1/run.sh", PASSES)
        base = self.commit()
        for name in (*gone, "F9-S-1/run.sh"):
            (self.root / "experiments" / name).unlink()
        status, output = self.run_check("scripts", base)
        self.assertEqual(status, 1, output)
        for name in gone:
            self.assertIn(f"::error::experiments/{name} exists at the base commit but not", output)
        self.assertNotIn("run.sh", output)
        self.assertIn("passed: experiments/test-a.sh\n", output)

    def test_a_test_that_only_the_head_has_runs(self):
        base = self.commit()
        self.write("experiments/test-a.sh", PASSES)
        self.assertEqual(self.run_check("scripts", base)[0], 0)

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
        status, output = self.run_check("scripts", base)
        self.assertEqual(status, 0, output)
        self.assertIn("3 passed, 0 failed, 0 not run", output)
        (self.root / "experiments/test-b.sh").unlink()
        status, output = self.run_check("scripts", base)
        self.assertEqual(status, 1, output)
        self.assertEqual(output.count("exists at the base commit but not"), 1)
        self.assertIn("::error::experiments/test-b.sh exists", output)


CARGO = """#!/bin/sh
echo "cargo $*"
cat result
exit "$(cat status)"
"""

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def locked(source=CRATES_IO):
    """Return the entry of one outside package in a lock file, without a checksum."""
    return f'[[package]]\nname = "part"\nversion = "1.0.0"\nsource = "{source}"\n'


class CrateTests(ExperimentTests):
    """The mode `crates`."""

    def setUp(self):
        super().setUp()
        self.write("stub/cargo", CARGO, 0o755)
        self.main()

    def crate(self, name, passed=1, status=0, lock=True):
        folder = f"experiments/{name}"
        self.write(f"{folder}/Cargo.toml", "")
        if lock:
            self.write(f"{folder}/Cargo.lock", "")
        self.write(f"{folder}/result", f"test result: ok. {passed} passed; 0 failed; 0 ignored\n")
        self.write(f"{folder}/status", f"{status}\n")

    def test_runs_cargo_in_every_folder_with_a_manifest(self):
        self.crate("F9-S-1")
        self.crate("F9-S-2")
        self.write("experiments/F9-S-2/crates/part/Cargo.toml", "")
        status, output = self.run_check("crates")
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/Cargo.toml\n", output)
        self.assertIn("passed: experiments/F9-S-2/Cargo.toml\n", output)
        self.assertEqual(output.count("cargo test --workspace --locked\n"), 2)

    def test_a_failed_test_fails_the_run_and_the_others_still_run(self):
        self.crate("F9-S-1", status=101)
        self.crate("F9-S-2")
        status, output = self.run_check("crates")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/F9-S-1/Cargo.toml ended with status 101.", output)
        self.assertIn("passed: experiments/F9-S-2/Cargo.toml\n", output)

    def test_a_missing_lock_file_fails_and_cargo_does_not_start(self):
        self.crate("F9-S-1", lock=False)
        status, output = self.run_check("crates")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/F9-S-1/Cargo.toml has no Cargo.lock beside it.", output)
        self.assertNotIn("cargo test", output)

    def test_packages_of_the_repository_beside_an_outside_crate_are_accepted(self):
        own = '[[package]]\nname = "own"\nversion = "0.1.0"\n'
        self.audited(f"version = 4\n\n{own}\n{locked()}checksum = \"00\"\n")
        status, output = self.run_check("crates")
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/Cargo.toml\n", output)

    def test_packages_of_the_repository_need_no_entry(self):
        self.crate("F9-S-1")
        self.write("experiments/F9-S-1/Cargo.lock", '[[package]]\nname = "own"\nversion = "0.1.0"\n')
        status, output = self.run_check("crates")
        self.assertEqual(status, 0, output)
        self.assertIn("passed: experiments/F9-S-1/Cargo.toml\n", output)

    def test_a_package_from_elsewhere_or_without_a_checksum_fails_and_cargo_does_not_start(self):
        locks = {
            "git": locked("git+https://example.invalid/part?rev=00#00"),
            "git with a checksum": locked("git+https://example.invalid/part") + 'checksum = "00"\n',
            "other registry": locked("registry+https://example.invalid/index") + 'checksum = "00"\n',
            "similar address": locked(CRATES_IO + ".example.invalid") + 'checksum = "00"\n',
            "no checksum": locked(),
            "second package": locked() + 'checksum = "00"\n\n' + locked("git+https://example.invalid/part"),
        }
        for name, lock in locks.items():
            with self.subTest(name):
                self.crate("F9-S-1")
                self.write("experiments/F9-S-1/Cargo.lock", lock)
                status, output = self.run_check("crates")
                self.assertEqual(status, 1, output)
                self.assertIn("::error::experiments/F9-S-1/Cargo.toml uses part, which is no package", output)
                self.assertNotIn("cargo test", output)

    def test_a_lock_file_that_cannot_be_read_fails_and_cargo_does_not_start(self):
        self.crate("F9-S-1")
        self.write("experiments/F9-S-1/Cargo.lock", "[[package")
        status, output = self.run_check("crates")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/F9-S-1/Cargo.toml ", output)
        self.assertNotIn("cargo test", output)

    def test_a_folder_without_a_single_test_fails(self):
        self.crate("F9-S-1", passed=0)
        status, output = self.run_check("crates")
        self.assertEqual(status, 1, output)
        self.assertIn("reports no check that passed.", output)

    def test_one_test_beside_an_empty_target_is_enough(self):
        self.crate("F9-S-1")
        self.write(
            "experiments/F9-S-1/result",
            "test result: ok. 0 passed; 0 failed\ntest result: ok. 12 passed; 0 failed\n",
        )
        self.assertEqual(self.run_check("crates")[0], 0)

    def audited(self, lock=None, **entry):
        """Write a lock file with one outside crate and a list on main that names it."""
        self.crate("F9-S-1")
        lock = lock or locked() + 'checksum = "00"\n'
        self.write("experiments/F9-S-1/Cargo.lock", lock)
        entry = entry or {"record": "record.md", "sha256": hashlib.sha256(lock.encode()).hexdigest()}
        lines = "".join(f'{key} = "{value}"\n' for key, value in entry.items())
        self.write(".github/experiment-crates.toml", f'["experiments/F9-S-1/Cargo.lock"]\n{lines}')
        self.main()

    def main(self):
        """Commit, make that commit the newest one of main, and return it."""
        head = self.commit()
        self.git("update-ref", "refs/remotes/origin/main", head)
        return head

    def test_outside_crates_of_an_audited_lock_file_are_built(self):
        self.audited()
        status, output = self.run_check("crates")
        self.assertEqual(status, 0, output)
        self.assertIn("audited: experiments/F9-S-1/Cargo.lock: record.md\n", output)
        self.assertIn("passed: experiments/F9-S-1/Cargo.toml\n", output)

    def assert_not_built(self, base=None):
        status, output = self.run_check("crates", base)
        self.assertEqual(status, 0, output)
        self.assertIn("not run: experiments/F9-S-1/Cargo.toml: ", output)
        self.assertIn("0 passed, 0 failed, 1 not run", output)
        self.assertNotIn("cargo test", output)

    def test_outside_crates_that_no_list_names_are_not_built(self):
        self.audited()
        self.write(".github/experiment-crates.toml", "# empty\n")
        self.main()
        self.assert_not_built()
        (self.root / ".github/experiment-crates.toml").unlink()
        self.main()
        self.assert_not_built()

    def test_an_entry_counts_only_while_it_is_on_main(self):
        self.audited()
        listed = self.git("rev-parse", "HEAD")
        self.git("rm", "-q", ".github/experiment-crates.toml")
        self.main()
        self.git("checkout", "-q", listed)
        self.assert_not_built()
        self.assert_not_built(listed)

    def test_a_missing_main_stops_the_run(self):
        self.audited()
        self.git("update-ref", "-d", "refs/remotes/origin/main")
        status, output = self.run_check("crates")
        self.assertEqual(status, 2, output)
        self.assertNotIn("cargo test", output)

    def test_a_lock_file_that_changed_after_its_audit_is_not_built(self):
        self.audited()
        self.write("experiments/F9-S-1/Cargo.lock", locked() + 'checksum = "01"\n')
        self.assert_not_built()

    def test_a_list_that_is_damaged_stops_the_run(self):
        for entry in ({"record": "record.md"}, {"sha256": "00"}, {"record": "a", "sha256": "00", "more": "b"}):
            with self.subTest(entry):
                self.audited(**entry)
                status, output = self.run_check("crates")
                self.assertEqual(status, 2, output)
                self.assertNotIn("cargo test", output)
        for text in ("[", '"experiments/F9-S-1/Cargo.lock" = "00"\n'):
            with self.subTest(text):
                self.write(".github/experiment-crates.toml", text)
                self.main()
                status, output = self.run_check("crates")
                self.assertEqual(status, 2, output)
                self.assertNotIn("cargo test", output)

    def test_a_workspace_deeper_in_a_folder_is_found_by_its_lock_file(self):
        self.crate("F9-S-2/part")
        self.crate("F9-S-1/part", status=101)
        status, output = self.run_check("crates")
        self.assertEqual(status, 1, output)
        self.assertIn("passed: experiments/F9-S-2/part/Cargo.toml\n", output)
        self.assertIn("::error::experiments/F9-S-1/part/Cargo.toml ended with status 101.", output)

    def test_a_workspace_with_features_is_tested_again_with_all_of_them(self):
        self.crate("F9-S-1")
        self.write("experiments/F9-S-1/bins/part/Cargo.toml", "[package]\n\n[features]\nhostile = []\n")
        self.crate("F9-S-2")
        status, output = self.run_check("crates")
        self.assertEqual(status, 0, output)
        self.assertEqual(output.count("cargo test --workspace --locked\n"), 2)
        self.assertEqual(output.count("cargo test --workspace --locked --all-features\n"), 1)
        fails = CARGO.replace("cat result", 'case "$*" in *--all-features) exit 101 ;; esac\ncat result')
        self.write("stub/cargo", fails, 0o755)
        status, output = self.run_check("crates")
        self.assertEqual(status, 1, output)
        self.assertIn("::error::experiments/F9-S-1/Cargo.toml ended with status 101.", output)
        self.assertIn("passed: experiments/F9-S-2/Cargo.toml\n", output)

    def test_no_crate_to_test_is_printed_and_passes(self):
        self.write("experiments/README.md", "text\n")
        status, output = self.run_check("crates")
        self.assertEqual(status, 0, output)
        self.assertIn("No crate to test.\n", output)

    def test_a_folder_that_the_base_has_and_the_head_lacks_fails(self):
        self.crate("F2-S-5")
        self.crate("F9-S-1")
        self.crate("F9-S-2")
        self.write("experiments/F9-S-2/crates/part/Cargo.toml", "")
        base = self.commit()
        shutil.rmtree(self.root / "experiments/F2-S-5")
        shutil.rmtree(self.root / "experiments/F9-S-1")
        shutil.rmtree(self.root / "experiments/F9-S-2/crates")
        status, output = self.run_check("crates", base)
        self.assertEqual(status, 1, output)
        self.assertEqual(output.count("exists at the base commit but not"), 2)
        self.assertIn("::error::experiments/F2-S-5/Cargo.toml exists", output)
        self.assertIn("::error::experiments/F9-S-1/Cargo.toml exists", output)
        self.assertIn("passed: experiments/F9-S-2/Cargo.toml\n", output)


class PlaceTests(ExperimentTests):
    """The script starts nothing outside a GitHub-hosted runner, and nothing on a wrong call."""

    def test_refuses_every_other_machine(self):
        self.write("experiments/test-a.sh", '#!/bin/sh\ntouch "$0.ran"\necho "ok: ran"\n')
        for runner in (None, "", "self-hosted"):
            with self.subTest(runner=runner):
                self.assertEqual(self.run_check("scripts", runner=runner)[0], 2)
        self.assertFalse((self.root / "experiments/test-a.sh.ran").exists())

    def test_a_wrong_call_is_a_usage_error(self):
        self.write("experiments/test-a.sh", PASSES)
        head = self.commit()
        for args in ((), ("scripts",), ("other", head), ("scripts", head, head), ("scripts", "--help")):
            with self.subTest(args=args):
                self.assertEqual(self.start(*args)[0], 2)

    def test_a_base_that_git_does_not_know_stops_the_run(self):
        self.write("experiments/test-a.sh", PASSES)
        status, output = self.run_check("scripts", "0" * 40)
        self.assertEqual(status, 2, output)
        self.assertNotIn("passed: ", output)


if __name__ == "__main__":
    unittest.main()
