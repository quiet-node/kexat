"""Tests of setup_vault.py. Shell scripts take the place of `kexat setup`."""

import contextlib
import io
import sys
import unittest
from pathlib import Path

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
        for name, script in (
            ("one prompt only", ASK + f'ask "{FIRST}"'),
            ("ended by a signal", "kill -9 $$"),
            ("no such command", "exec /nonexistent/kexat"),
        ):
            with self.subTest(name):
                self.assertNotEqual(self.setup_with(script)[0], 0)

    def test_a_prompt_that_is_not_known_gets_no_answer(self):
        for name, script in (
            ("other text", ASK + 'ask "Password: "'),
            ("a third time", ASK + f'ask "{FIRST}"; ask "{AGAIN}"; ask "{FIRST}"'),
        ):
            with self.subTest(name):
                self.assertEqual(self.setup_with(script, seconds=2)[0], 1)


if __name__ == "__main__":
    unittest.main()
