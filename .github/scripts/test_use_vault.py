"""Tests of use_vault.py. Shell scripts take the place of the commands of Kexat."""

import contextlib
import io
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import use_vault  # noqa: E402

ASK = 'ask() { stty -echo; printf "%s" "$1"; read -r answer; stty echo; echo; }\n'


class Use(unittest.TestCase):
    def test_each_question_gets_its_own_answer(self):
        script = ASK + 'ask "one: "; first=$answer; ask "two: "; echo "$first, $answer"; exit 3'
        found = use_vault.at_terminal(["/bin/sh", "-c", script], [(b"one: ", b"a"), (b"two: ", b"b")], 20)
        self.assertEqual(found, (3, b"one: \r\ntwo: \r\na, b\r\n"))

    def test_a_command_that_does_not_end_has_no_exit_code(self):
        found = use_vault.at_terminal(["/bin/sh", "-c", "echo waiting; sleep 60"], [], 0.5)
        self.assertEqual(found, (None, b"waiting\r\n"))

    def test_a_step_passes_only_with_exit_code_0_and_exactly_the_expected_output(self):
        with mock.patch.object(use_vault, "SHELL", ("/bin/sh", "-c")), contextlib.redirect_stdout(io.StringIO()):
            use_vault.use("a step", "echo done", [], b"done\r\n")
            for script in ("echo done; exit 3", "echo more; echo done", "echo done; echo more"):
                with self.subTest(script), self.assertRaisesRegex(SystemExit, "Step 'a step' failed"):
                    use_vault.use("a step", script, [], b"done\r\n")


if __name__ == "__main__":
    unittest.main()
