"""Tests for damaged_input.sh, with programs that only answer as a test program of Rust does."""

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("damaged_input.sh")
FILE = "tables::tests::damaged::damaged_input_file"
ROWS = "tables::tests::damaged::damaged_input_rows"
LINES = f"# A test and its smallest number of cases.\n{ROWS} 10000\n{FILE} 200000\n"
CASES = 'echo "test $2 ... damaged input, rows: 12000 cases"'


class DamagedInputTests(unittest.TestCase):
    def call(self, *arguments: str, programs: list[tuple[list[str], str]], build: int = 0, lines: str = LINES) -> subprocess.CompletedProcess[str]:
        """Run the script in a workspace whose build gives PROGRAMS: the tests that each one holds, and what it does when a test is run."""
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            messages = [json.dumps({"reason": "compiler-artifact", "executable": None, "profile": {"test": False}})]
            for number, (tests, body) in enumerate(programs):
                program = root / f"program-{number}"
                names = "".join(f"echo '{test}: test'\n" for test in tests)
                program.write_text(f'#!/bin/bash\nif [ "$1" = --list ]; then\n{names}exit; fi\n{body}\n')
                program.chmod(0o755)
                messages.append(json.dumps({"executable": str(program), "profile": {"test": True}}))
            scripts = root / ".github/scripts"
            scripts.mkdir(parents=True)
            (root / "messages").write_text("\n".join(messages) + "\n")
            (root / "crates").mkdir()
            (root / "crates/damaged_input.txt").write_text(lines)
            (scripts / "start_cargo.sh").write_text(f"cat messages\nexit {build}\n")
            environment = os.environ | {"KEXAT_DAMAGE_SECONDS": "1", "KEXAT_DAMAGE_START": "made-up"}
            return subprocess.run(["bash", str(SCRIPT), *arguments], cwd=root, env=environment, capture_output=True, text=True, timeout=60)

    def test_the_list_names_every_test_with_its_floor(self):
        result = self.call("list", programs=[([FILE, "other::test"], ""), ([ROWS], "")])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout), [{"test": FILE, "floor": "200000"}, {"test": ROWS, "floor": "10000"}])

    def test_a_line_without_a_number_of_cases_is_refused(self):
        for lines in ("", f"{ROWS}\n", f"{ROWS} 0\n", f"{ROWS} many\n", f"{ROWS} 1 2\n"):
            with self.subTest(lines=lines):
                self.assertEqual(self.call("list", programs=[([ROWS] if lines else [], CASES)], lines=lines).returncode, 1)

    def test_a_difference_between_list_and_tests_is_refused(self):
        for tests in ([FILE], [FILE, ROWS, "x::damaged_input_new"], [FILE, ROWS, ROWS], []):
            with self.subTest(tests=tests):
                result = self.call("list", programs=[(tests, "")])
                self.assertEqual((result.returncode, result.stdout), (1, ""))

    def test_a_failed_build_is_refused(self):
        programs = [([FILE, ROWS], CASES)]
        self.assertNotEqual(self.call("list", programs=programs, build=1).returncode, 0)
        self.assertNotEqual(self.call("run", ROWS, "1", programs=programs, build=1).returncode, 0)

    def test_only_a_run_with_enough_cases_passes(self):
        for body, floor, passes in (
            (CASES, "12000", True),
            (CASES, "12001", False),
            ("exit 0", "1", False),
            ("echo 'damaged input, file: 12000 cases'", "1", False),
            (f"{CASES}; exit 1", "1", False),
            ("echo 'damaged input, rows: failed'", "1", False),
        ):
            with self.subTest(body=body, floor=floor):
                result = self.call("run", ROWS, floor, programs=[([ROWS], body)])
                self.assertEqual(result.returncode == 0, passes, result.stderr)

    def test_a_test_in_no_program_or_in_two_is_refused(self):
        for programs in ([([FILE], CASES)], [([ROWS], CASES), ([ROWS], CASES)]):
            with self.subTest(programs=programs):
                self.assertEqual(self.call("run", ROWS, "1", programs=programs).returncode, 1)


if __name__ == "__main__":
    unittest.main()
