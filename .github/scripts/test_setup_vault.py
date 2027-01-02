"""Tests of setup_vault.py. Shell scripts take the place of `kexat setup`."""

import contextlib
import io
import os
import sys
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import setup_vault  # noqa: E402

FIRST, AGAIN = (prompt.decode() for prompt in setup_vault.PROMPTS)
ASK = 'ask() { stty -echo; printf "%s" "$1"; read -r answer; stty echo; echo; }\n'
HINT = 'echo "Choose a master password of 15 characters or more."\n'


class Setup(unittest.TestCase):
    def setup_with(self, script, seconds=20):
        """Return the exit code and what the run shows."""
        shown = io.TextIOWrapper(io.BytesIO())
        with contextlib.redirect_stdout(shown), contextlib.redirect_stderr(io.StringIO()):
            code = setup_vault.run(["/bin/sh", "-c", script], seconds)
        return code, shown.buffer.getvalue().decode()

    def test_a_setup_without_a_prompt_keeps_its_exit_code(self):
        for code in (0, 3):
            with self.subTest(code):
                self.assertEqual(self.setup_with(f"echo done; exit {code}"), (code, "done\r\n"))

    def test_both_prompts_get_the_same_made_up_password(self):
        made_up = setup_vault.MADE_UP.decode()
        self.assertTrue(15 <= len(made_up) <= 128 and made_up.isascii() and made_up.isprintable())
        both = ASK + HINT + f'ask "{FIRST}"; first=$answer; ask "{AGAIN}"\n[ "$first" = "{made_up}" ] && [ "$answer" = "$first" ] || exit 9\n'
        for code in (0, 3):
            with self.subTest(code):
                found, shown = self.setup_with(both + f"exit {code}")
                self.assertEqual(found, code)
                self.assertNotIn(made_up, shown)

    def test_a_setup_that_goes_wrong_fails(self):
        for name, script, code in (
            ("one prompt only", ASK + f'ask "{FIRST}"', 1),
            ("one prompt only, with a code of its own", ASK + f'ask "{FIRST}"; exit 3', 1),
            ("the second prompt only", f'printf %s "{AGAIN}"', 1),
            ("ended by a signal", "kill -9 $$", 1),
            ("no such command", "exec /nonexistent/kexat", 127),
        ):
            with self.subTest(name):
                self.assertEqual(self.setup_with(script)[0], code)

    def test_a_missing_program_fails(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(setup_vault.run(["/nonexistent/kexat"], 20), 127)

    def test_a_terminal_that_is_closed_early_does_not_end_the_time_limit(self):
        closed = "exec </dev/null >/dev/null 2>&1; "
        for name, script, seconds, code in (("sleeps on", closed + "sleep 8", 1, 1), ("ends in time", closed + "sleep 1; exit 3", 20, 3)):
            with self.subTest(name):
                start = time.monotonic()
                self.assertEqual(self.setup_with(script, seconds)[0], code)
                self.assertLess(time.monotonic() - start, 6)

    def test_a_process_that_keeps_the_terminal_does_not_hold_up_the_end(self):
        start = time.monotonic()
        self.assertEqual(self.setup_with('trap "" HUP; sleep 8 & exit 3')[0], 3)
        self.assertLess(time.monotonic() - start, 6)

    def test_the_time_limit_ends_the_children_too(self):
        code, shown = self.setup_with('trap "" HUP; sleep 30 & echo $!; wait', 1)
        self.assertEqual(code, 1)
        end = time.monotonic() + 5
        with self.assertRaises(ProcessLookupError):
            while time.monotonic() < end:
                os.kill(int(shown), 0)
                time.sleep(0.05)

    def test_an_answer_to_a_closed_terminal_is_no_crash(self):
        with mock.patch.object(setup_vault.os, "write", side_effect=OSError):
            self.assertEqual(self.setup_with(f'printf "%s" "{FIRST}"; exit 3')[0], 1)

    def test_a_prompt_that_is_not_known_gets_no_answer(self):
        for name, script in (
            ("other text", ASK + 'ask "Password: "'),
            ("a third time", ASK + f'ask "{FIRST}"; ask "{AGAIN}"; ask "{FIRST}"'),
        ):
            with self.subTest(name):
                self.assertEqual(self.setup_with(script, seconds=2)[0], 1)


if __name__ == "__main__":
    unittest.main()
