"""Tests for check_commits.py, with commits built byte for byte in a temporary git repository."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check_commits.py")
EM_DASH = chr(0x2014)
AUTHOR = ("Test Author", "author@example.invalid")
OTHER = ("Other Person", "other@example.invalid")
SIGN_OFF = b"Signed-off-by: Test Author <author@example.invalid>"
OTHER_SIGN_OFF = b"Signed-off-by: Other Person <other@example.invalid>"
WEB_FLOW = ("GitHub", "noreply@github.com")
TOOL = ("Claude", "noreply@anthropic.com")
TOOL_SIGN_OFF = b"Signed-off-by: Claude <noreply@anthropic.com>"
ROBOT = chr(0x1F916)


def hermetic_env():
    """Return an environment that ignores the user's git configuration and hooks."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update({"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "LC_ALL": "C"})
    return env


ENV = hermetic_env()


class Repo:
    """A temporary repository whose commits are written with exact messages and identities."""

    def __init__(self, root):
        self.root = root
        self.git("init", "-q", "-b", "main")
        blob = self.git("hash-object", "-w", "--stdin", stdin=b"# Kexat\n").decode().strip()
        self.git("update-index", "--add", "--cacheinfo", f"100644,{blob},README.md")
        self.tree = self.git("write-tree").decode().strip()

    def git(self, *args, stdin=None, env=None):
        return subprocess.run(
            ["git", "-c", "core.hooksPath=" + os.devnull, "-c", "commit.gpgsign=false", *args],
            cwd=self.root, env=env or ENV, input=stdin, capture_output=True, check=True,
        ).stdout

    def commit(self, message, parents=(), author=AUTHOR, committer=None, config=()):
        committer = committer or author
        env = {
            **ENV,
            "GIT_AUTHOR_NAME": author[0], "GIT_AUTHOR_EMAIL": author[1],
            "GIT_COMMITTER_NAME": committer[0], "GIT_COMMITTER_EMAIL": committer[1],
        }
        args = [item for pair in config for item in ("-c", pair)] + ["commit-tree", self.tree]
        for parent in parents:
            args += ["-p", parent]
        return self.git(*args, stdin=message, env=env).decode().strip()

    def raw_commit(self, body):
        """Write a commit object as given, without git's checks."""
        return self.git("hash-object", "-t", "commit", "-w", "--literally", "--stdin", stdin=body).decode().strip()


def run_check(cwd, *args):
    result = subprocess.run(
        [sys.executable, "-I", str(CHECK), *args], cwd=cwd, env=ENV, capture_output=True, timeout=120,
    )
    return result.returncode, (result.stdout + result.stderr).decode("utf-8", "replace")


def message(title, *trailers):
    return title.encode("utf-8") + b"\n\n" + b"\n".join(trailers) + b"\n"


# Each case: name, message bytes, author, committer, expected exit code.
CASES = [
    ("title and sign-off", message("Add the harness workflow", SIGN_OFF), AUTHOR, None, 0),
    ("no final newline", b"Add a check\n\n" + SIGN_OFF, AUTHOR, None, 0),
    ("committer-only sign-off", message("Add a check", SIGN_OFF), OTHER, AUTHOR, 1),
    ("author signs off but another committer does not", message("Add a check", OTHER_SIGN_OFF), OTHER, AUTHOR, 1),
    ("author and another committer both sign off", message("Add a check", OTHER_SIGN_OFF, SIGN_OFF), OTHER, AUTHOR, 0),
    ("GitHub squash committer with the author's sign-off", message("Add a check (#12)", SIGN_OFF), AUTHOR, WEB_FLOW, 0),
    ("GitHub squash committer without a sign-off", b"Add a check (#12)\n", AUTHOR, WEB_FLOW, 1),
    ("look-alike GitHub committer", message("Add a check", SIGN_OFF), AUTHOR, ("GitHub", "noreply@github.com.example"), 1),
    ("e-mail compared without case", message("Add a check", b"Signed-off-by: Test Author <Author@Example.INVALID>"),
     AUTHOR, None, 0),
    ("another trailer beside the sign-off", message("Add a check", b"Reviewed-by: R <r@example.invalid>", SIGN_OFF),
     AUTHOR, None, 1),
    ("body prose shaped like a trailer", message("Add a check", b"Note: this explains the change", SIGN_OFF),
     AUTHOR, None, 1),
    ("generated with mid-title is not attribution", message("Use keys generated with getrandom", SIGN_OFF),
     AUTHOR, None, 0),
    ("no sign-off", b"Add a check\n", AUTHOR, None, 1),
    ("sign-off by someone else", message("Add a check", b"Signed-off-by: Other Person <other@example.invalid>"),
     AUTHOR, None, 1),
    ("sign-off e-mail differs", message("Add a check", b"Signed-off-by: Test Author <author@example.org>"),
     AUTHOR, None, 1),
    ("sign-off name differs", message("Add a check", b"Signed-off-by: Test Autor <author@example.invalid>"),
     AUTHOR, None, 1),
    ("sign-off with no e-mail", message("Add a check", b"Signed-off-by: Test Author"), AUTHOR, None, 1),
    ("body paragraph", b"Add a check\n\nIt explains things.\n\n" + SIGN_OFF + b"\n", AUTHOR, None, 1),
    ("no blank line before the trailer", b"Add a check\n" + SIGN_OFF + b"\n", AUTHOR, None, 1),
    ("blank line inside the trailers", b"Add a check\n\n" + SIGN_OFF + b"\n\nX-A: b\n", AUTHOR, None, 1),
    ("empty title", b"\n\n" + SIGN_OFF + b"\n", AUTHOR, None, 1),
    ("whitespace title", b"   \n\n" + SIGN_OFF + b"\n", AUTHOR, None, 1),
    ("empty message", b"", AUTHOR, None, 1),
    ("Co-Authored-By trailer", message("Add a check", SIGN_OFF, b"Co-Authored-By: Bot <bot@example.invalid>"),
     AUTHOR, None, 1),
    ("co-authored-by in lower case", message("Add a check", SIGN_OFF, b"co-authored-by: Bot <bot@example.invalid>"),
     AUTHOR, None, 1),
    ("Generated with as a trailer", message("Add a check", SIGN_OFF, b"Generated-with: a tool"), AUTHOR, None, 1),
    ("Generated with title", message("Generated with a tool", SIGN_OFF), AUTHOR, None, 1),
    ("Generated by after a symbol", message("\U0001F916 Generated by a tool", SIGN_OFF), AUTHOR, None, 1),
    ("a tool as author", message("Add a check", TOOL_SIGN_OFF), TOOL, None, 1),
    ("a tool as committer", message("Add a check", SIGN_OFF, TOOL_SIGN_OFF), AUTHOR, TOOL, 1),
    ("a tool as second signer", message("Add a check", SIGN_OFF, TOOL_SIGN_OFF), AUTHOR, None, 1),
    ("the address of a tool in capitals", message("Add a check for NoReply@Anthropic.COM", SIGN_OFF), AUTHOR, None, 1),
    ("the robot symbol in the title", message("Add a check " + ROBOT, SIGN_OFF), AUTHOR, None, 1),
    ("the robot symbol in the name of the author", message("Add a check", f"Signed-off-by: {ROBOT} <a@example.invalid>".encode()),
     (ROBOT, "a@example.invalid"), None, 1),
    ("Generated with as a line of the body", message("Add a check", b"It was generated with a tool", SIGN_OFF), AUTHOR, None, 1),
    ("Generated with inside a sign-off line", message("Add a check", SIGN_OFF, b"Signed-off-by: a check generated with a tool"),
     AUTHOR, None, 1),
    ("Generated by inside a sign-off line", message("Add a check", SIGN_OFF, b"Signed-off-by: a check generated by a tool"),
     AUTHOR, None, 1),
    ("emphasis inside a sign-off line", message("Add a check", SIGN_OFF, b"Signed-off-by: _Generated with_ a tool <b@example.invalid>"),
     AUTHOR, None, 1),
    ("emphasis on one word inside a sign-off line", message("Add a check", SIGN_OFF, b"Signed-off-by: **Generated** _by_ a tool <b@example.invalid>"),
     AUTHOR, None, 1),
    ("emphasis in the title", message("_Generated with_ a tool", SIGN_OFF), AUTHOR, None, 1),
    ("emphasis on one word in the title", message("**Generated** by a tool", SIGN_OFF), AUTHOR, None, 1),
    ("a title that starts with a longer word", message("Generated bytes are compared", SIGN_OFF), AUTHOR, None, 0),
    ("Co-Authored-By inside a sign-off line", message("Add a check", SIGN_OFF, b"Signed-off-by: Co-Authored-By: Bot <bot@example.invalid>"),
     AUTHOR, None, 1),
    ("em dash in the title", message("Add a check " + EM_DASH + " now", SIGN_OFF), AUTHOR, None, 1),
    ("em dash in a trailer", message("Add a check", SIGN_OFF, ("X-Note: a " + EM_DASH + " b").encode()),
     AUTHOR, None, 1),
    ("carriage return", b"Add a check\r\n\r\n" + SIGN_OFF + b"\r\n", AUTHOR, None, 1),
    ("GitHub default squash message", b"Add a check (#12)\n\n* Add a check\n\n* Fix it\n\n" + SIGN_OFF + b"\n",
     AUTHOR, WEB_FLOW, 1),
    ("forged log line in the message", b"Add a check\n::notice::forged\n\n" + SIGN_OFF + b"\n", AUTHOR, None, 1),
]


class CheckCommitsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))
        cls.base = cls.repo.commit(message("Base", SIGN_OFF))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_a_tool_is_found_in_each_identity(self):
        """The message holds no mark here, so only the identity can give the finding."""
        for tool in (TOOL, ("A Tool", "NoReply@Anthropic.COM"), (ROBOT, "a@example.invalid")):
            for name, author, committer in (("author", tool, AUTHOR), ("committer", AUTHOR, tool)):
                with self.subTest(name, tool=tool):
                    head = self.repo.commit(message("Add a check", SIGN_OFF), [self.base], author, committer)
                    code, output = run_check(self.repo.root, self.base, head)
                    self.assertEqual(code, 1)
                    self.assertIn("the author, the committer or the message names a tool", output)

    def test_cases(self):
        for name, body, author, committer, expected in CASES:
            with self.subTest(name):
                head = self.repo.commit(body, [self.base], author, committer)
                code, output = run_check(self.repo.root, self.base, head)
                self.assertEqual(code, expected, output)

    def test_one_bad_commit_among_good_ones(self):
        good = self.repo.commit(message("Good", SIGN_OFF), [self.base])
        bad = self.repo.commit(b"Bad\n", [good])
        head = self.repo.commit(message("Good again", SIGN_OFF), [bad])
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)
        self.assertIn(bad, output)
        self.assertIn("squash merge", output)

    def test_forged_log_line_is_escaped(self):
        head = self.repo.commit(b"Add a check\n::notice::forged\n\n" + SIGN_OFF + b"\n", [self.base])
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)
        self.assertNotIn("\n::notice::forged", output)

    def test_title_is_not_printed_as_a_runner_command(self):
        # A carriage return breaks the commit rules, so only the failing title can hold one.
        passing = "Add ##[add-mask]x ::add-mask::x"
        failing = "Add ##[add-mask]x\r::add-mask::x"
        cases = (
            ("ok    ", passing, 0, '"Add ##\\u005badd-mask]x ::add-mask::x"'),
            ("FAIL  ", failing, 1, '"Add ##\\u005badd-mask]x\\r::add-mask::x"'),
        )
        for label, title, expected, printed in cases:
            with self.subTest(label):
                head = self.repo.commit(message(title, SIGN_OFF), [self.base])
                code, output = run_check(self.repo.root, self.base, head)
                self.assertEqual(code, expected, output)
                self.assertIn(f"{label}{head} {printed}", output)
                self.assertNotIn("##[", output)
                self.assertFalse([line for line in output.splitlines() if line.startswith("::add-mask")], output)

    def test_git_error_is_not_printed_as_a_runner_command(self):
        # git quotes a bad config value, line break included, in its error text.
        config = Path(self.repo.root, ".git", "config")
        original = config.read_bytes()
        self.addCleanup(config.write_bytes, original)
        config.write_bytes(original + b'[core]\n\tcompression = "bad\\n##[add-mask]x"\n')
        code, output = run_check(self.repo.root, self.base, self.base)
        self.assertEqual(code, 2, output)
        self.assertIn("git rev-parse failed: ", output)
        self.assertIn("add-mask]x", output)
        self.assertNotIn("##[", output)
        self.assertEqual(len(output.splitlines()), 1, output)

    def test_merge_commit_needs_a_sign_off(self):
        side = self.repo.commit(message("Side", SIGN_OFF), [self.base])
        for body, expected in ((b"Merge branch 'main'\n", 1), (message("Merge branch 'main'", SIGN_OFF), 0)):
            with self.subTest(body=body):
                own = self.repo.commit(message("Own", SIGN_OFF), [self.base])
                merge = self.repo.commit(body, [own, side])
                code, output = run_check(self.repo.root, self.base, merge)
                self.assertEqual(code, expected, output)
                if expected:
                    self.assertIn("Update branch", output)
                    self.assertIn("git merge --signoff", output)

    def test_non_utf8_encoding_header(self):
        head = self.repo.commit(message("Add a check", SIGN_OFF), [self.base],
                                config=("i18n.commitEncoding=ISO-8859-1",))
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)

    def test_malformed_author_header(self):
        body = (f"tree {self.repo.tree}\nparent {self.base}\nauthor nobody\n"
                "committer Test Author <author@example.invalid> 0 +0000\n\n").encode() + message("Add", SIGN_OFF)
        head = self.repo.raw_commit(body)
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)

    def test_invalid_utf8_message(self):
        body = (f"tree {self.repo.tree}\nparent {self.base}\n"
                "author Test Author <author@example.invalid> 0 +0000\n"
                "committer Test Author <author@example.invalid> 0 +0000\n\n").encode()
        head = self.repo.raw_commit(body + b"Add a \xff check\n\n" + SIGN_OFF + b"\n")
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)

    def test_oversized_commit(self):
        head = self.repo.commit(message("Add " + "x" * (1 << 20), SIGN_OFF), [self.base])
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)

    def test_too_many_commits_exits_2(self):
        stream = [b"reset refs/heads/many\nfrom " + self.base.encode() + b"\n"]
        for number in range(1001):
            text = message(f"Commit {number}", SIGN_OFF)
            stream.append(b"commit refs/heads/many\ncommitter Test Author <author@example.invalid> 0 +0000\n"
                          + f"data {len(text)}\n".encode() + text + b"\n")
        self.repo.git("fast-import", "--quiet", stdin=b"".join(stream))
        code, output = run_check(self.repo.root, self.base, "many")
        self.assertEqual(code, 2, output)

    def test_empty_range_exits_2(self):
        code, output = run_check(self.repo.root, self.base, self.base)
        self.assertEqual(code, 2, output)

    def test_unknown_base_exits_2(self):
        code, output = run_check(self.repo.root, "0" * 40, self.base)
        self.assertEqual(code, 2, output)

    def test_leading_dash_argument_exits_2(self):
        code, output = run_check(self.repo.root, "--all", self.base)
        self.assertEqual(code, 2, output)

    def test_wrong_argument_count_exits_2(self):
        code, output = run_check(self.repo.root)
        self.assertEqual(code, 2, output)


if __name__ == "__main__":
    unittest.main()
