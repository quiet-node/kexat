"""Tests for check_secrets.py, each case built as commits in a temporary git repository.

Every secret-shaped value is built at run time from parts, so this file holds no value that
a secret scanner, this one included, would flag. The values are throwaway test data.

Run: PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .github/scripts -p 'test_*.py'
"""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check_secrets.py")
CAP = 8 << 20
BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l".upper()
BODY64 = "b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtz"
DASHES = "-" * 5


def pem(kind):
    return f"{DASHES}BEGIN {kind}PRIV" + f"ATE KEY{DASHES}\n{BODY64}\n{BODY64}\n{DASHES}END {kind}PRIVATE KEY{DASHES}\n"


SECRETS = {
    "OpenSSH private key": pem("OPENSSH "),
    "RSA private key": pem("RSA "),
    "PKCS8 private key": pem(""),
    "private key in a JSON string": '{"key": "' + f"{DASHES}BEGIN RSA PRIV" + f"ATE KEY{DASHES}\\n{BODY64}" + '"}\n',
    "base64-wrapped PEM": "value: " + "LS0tLS1CRUdJ" + "TiBPUEVOU1NIIFBSSVZBVEUgS0VZLS0tLS0K" + "QUJD" * 10 + "\n",
    "PuTTY private key": "PuTTY-User-Key-" + "File-3: ssh-ed25519\nEncryption: none\n",
    "age secret key": "AGE-SECRET-" + "KEY-1" + (BECH32 * 2)[:58] + "\n",
    "GitHub classic token": "token = gh" + "p_" + "A1b2C3d4E5" * 3 + "F6g7H8\n",
    "GitHub OAuth token": "gh" + "o_" + "Z9y8X7w6V5" * 3 + "u4T3s2\n",
    "GitHub server token": "gh" + "s_" + "Q1w2E3r4T5" * 3 + "y6U7i8\n",
    "GitHub fine-grained token": "github" + "_pat_" + "11ABCDEFG0" * 3 + "_" + "abcdefghij" * 6 + "\n",
    "AWS access key id": "id = AK" + "IA" + "Q3EGRIQ7ZJ5TNVXW" + "\n",
    "AWS secret access key": "aws_secret_" + "access_key = " + "wJalrXUtnFEMIK7MDENGbPxRfiCY" + "zQ9aB1cD2eF3" + "\n",
    "Slack bot token": "xo" + "xb-" + "1234567890-abcdefghijkl\n",
    "Slack app token": "xa" + "pp-1-" + "A01234567-abcdefghij\n",
    "Slack webhook": "https://hooks.slack" + ".com/services/T0123ABCD/B0123ABCD/" + "aBcDeFgHiJkLmNoPqRsTuVwX\n",
    "sk- key": "OPENAI=s" + "k-" + "proj-" + "aB3dE5gH7jK9mN1pQ3sT5vW7yZ" + "9bC1dE3fG5\n",
    "PyPI token": "py" + "pi-" + "AgEIcHlwaS5vcmcCJ" + "Dk0ZjUwYzM3LTM5OWQtNGQ0Zi1iN2Q5" + "\n",
    "Hugging Face token": "h" + "f_" + "aBcDeFgHiJkLmNoPqRsTuVwXyZ01234567" + "\n",
    "Docker Hub token": "dck" + "r_pat_" + "aBcDeFgHiJkLmNoPqRsTuVwXyZ0" + "\n",
    "SendGrid key": "S" + "G." + "aBcDeFgHiJkLmNoPqRsTuV" + "." + "aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789abcdefg" + "\n",
}

PROSE = {
    "PEM header named in prose": f"An OpenSSH key starts with {DASHES}BEGIN OPENSSH PRIV" + f"ATE KEY{DASHES}\nand then data.\n",
    "base64 prefix alone": "The base64 form begins LS0tLS1CRUdJ" + "Ti and continues.\n",
    "PuTTY header name alone": "PuTTY files start with PuTTY-User-Key-" + "File-3 headers.\n",
    "age prefix alone": "An age identity starts with AGE-SECRET-" + "KEY-1 and is bech32.\n",
    "GitHub prefix alone": "Classic tokens start with gh" + "p_ and fine-grained ones with github" + "_pat_.\n",
    "AWS prefix alone": "Access key ids start with AK" + "IA.\n",
    "short sk- word": "The s" + "k-short value is not a key.\n",
    "Slack prefix alone": "Bot tokens start with xo" + "xb- and app tokens with xa" + "pp-.\n",
    "SendGrid prefix alone": "SendGrid keys start with S" + "G. and two parts.\n",
}


def hermetic_env():
    """Return an environment that ignores the user's git configuration and hooks."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(
        {
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "Test Author",
            "GIT_AUTHOR_EMAIL": "author@example.invalid",
            "GIT_COMMITTER_NAME": "Test Author",
            "GIT_COMMITTER_EMAIL": "author@example.invalid",
            "LC_ALL": "C",
        }
    )
    return env


ENV = hermetic_env()


class Repo:
    """A temporary repository whose commits are built from the index alone."""

    def __init__(self, root):
        self.root = root
        self.git("init", "-q", "-b", "main")

    def git(self, *args, stdin=None):
        return subprocess.run(
            ["git", "-c", "core.hooksPath=" + os.devnull, "-c", "commit.gpgsign=false",
             "-c", "core.ignorecase=false", "--literal-pathspecs", *args],
            cwd=self.root, env=ENV, input=stdin, capture_output=True, check=True,
        ).stdout

    def stage(self, path, data, mode="100644"):
        if isinstance(data, str):
            data = data.encode("utf-8")
        sha = self.git("hash-object", "-w", "--stdin", stdin=data).decode().strip()
        self.git("update-index", "--add", "--cacheinfo", f"{mode},{sha},{path}")

    def build(self, parents, changes, message="change"):
        """Commit the first parent's tree with the changes applied and return the new commit."""
        parents = [parents] if isinstance(parents, str) else list(parents)
        if parents:
            self.git("read-tree", parents[0])
        else:
            self.git("read-tree", "--empty")
        for path, change in changes.items():
            if change is None:
                self.git("rm", "--cached", "-q", "--", path)
            elif isinstance(change, tuple):
                self.stage(path, change[1], mode="120000")
            else:
                self.stage(path, change)
        tree = self.git("write-tree").decode().strip()
        args = ["commit-tree", tree]
        for parent in parents:
            args += ["-p", parent]
        return self.git(*args, stdin=message.encode()).decode().strip()


def run_check(cwd, *args):
    result = subprocess.run(
        [sys.executable, "-I", str(CHECK), *args], cwd=cwd, env=ENV, capture_output=True, timeout=120,
    )
    return result.returncode, (result.stdout + result.stderr).decode("utf-8", "replace")


class CheckSecretsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))
        cls.base = cls.repo.build([], {"README.md": "# Kexat\n", "old.env": SECRETS["Slack bot token"]})

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def check(self, changes, message="change"):
        head = self.repo.build(self.base, changes, message)
        return run_check(self.repo.root, self.base, head)

    def assert_not_leaked(self, value, output):
        material = value.strip().split("\n")[0]
        for start in range(4, max(5, len(material) - 7)):
            self.assertNotIn(material[start:start + 8], output)

    def test_each_secret_fails_without_leaking(self):
        for name, value in SECRETS.items():
            with self.subTest(name):
                code, output = self.check({"config/app.txt": "x = 1\n" + value})
                self.assertEqual(code, 1, output)
                self.assertIn('"config/app.txt":2', output)
                self.assert_not_leaked(value.split("= ")[-1], output)

    def test_prose_passes(self):
        for name, text in PROSE.items():
            with self.subTest(name):
                code, output = self.check({"docs/formats.md": text})
                self.assertEqual(code, 0, output)

    def test_secret_already_in_base_passes(self):
        code, output = self.check({"old.env": SECRETS["Slack bot token"] + "OTHER=1\n"})
        self.assertEqual(code, 0, output)

    def test_secret_added_then_removed_fails(self):
        first = self.repo.build(self.base, {"a.txt": SECRETS["GitHub classic token"]})
        second = self.repo.build(first, {"a.txt": None})
        code, output = run_check(self.repo.root, self.base, second)
        self.assertEqual(code, 1, output)
        self.assertIn(first, output)

    def test_secret_in_commit_message_fails(self):
        code, output = self.check({"a.txt": "x\n"}, "Add a check\n\n" + SECRETS["Hugging Face token"])
        self.assertEqual(code, 1, output)
        self.assertIn("message", output)
        self.assert_not_leaked(SECRETS["Hugging Face token"], output)

    def test_binary_and_non_utf8_files_are_scanned(self):
        token = SECRETS["GitHub classic token"].encode()
        for name, data in (("binary", b"\0\x89PNG\0" + token + b"\0"), ("non-UTF-8", b"\xff\xfe " + token)):
            with self.subTest(name):
                code, output = self.check({"blob.bin": data})
                self.assertEqual(code, 1, output)

    def test_symlink_target_is_scanned(self):
        code, output = self.check({"link": ("symlink", SECRETS["AWS access key id"].strip())})
        self.assertEqual(code, 1, output)

    def test_oversized_file_fails(self):
        code, output = self.check({"big.txt": b"a\n" * (CAP // 2 + 1)})
        self.assertEqual(code, 1, output)

    def test_hostile_names(self):
        for path in ("a b.txt", "new\nline.txt", "-rf.txt", "*.txt", "cіonfig.txt"):
            with self.subTest(path=path):
                code, output = self.check({path: SECRETS["SendGrid key"]})
                self.assertEqual(code, 1, output)
                self.assertNotIn("\nline.txt", output)

    def test_merge_does_not_rescan_the_other_parent(self):
        moved = self.repo.build(self.base, {"main.txt": SECRETS["PyPI token"]}, "main moves on")
        branch = self.repo.build(self.base, {"mine.txt": "x\n"})
        merge = self.repo.build([branch, moved], {"main.txt": SECRETS["PyPI token"]}, "Merge main")
        code, output = run_check(self.repo.root, moved, merge)
        self.assertEqual(code, 0, output)

    def test_merge_that_adds_a_secret_fails(self):
        moved = self.repo.build(self.base, {"main.txt": "x\n"}, "main moves on")
        branch = self.repo.build(self.base, {"mine.txt": "x\n"})
        merge = self.repo.build([branch, moved], {"main.txt": "x\n", "new.txt": SECRETS["Docker Hub token"]})
        code, output = run_check(self.repo.root, moved, merge)
        self.assertEqual(code, 1, output)

    def test_root_commit_in_range_is_scanned(self):
        orphan = self.repo.build([], {"a.txt": SECRETS["age secret key"]})
        code, output = run_check(self.repo.root, self.base, orphan)
        self.assertEqual(code, 1, output)

    def test_pem_body_added_after_its_header(self):
        header = f"{DASHES}BEGIN OPENSSH PRIV" + f"ATE KEY{DASHES}\n"
        first = self.repo.build(self.base, {"key.txt": header})
        second = self.repo.build(first, {"key.txt": header + BODY64 + "\n" + BODY64 + "\n"})
        code, output = run_check(self.repo.root, self.base, second)
        self.assertEqual(code, 1, output)
        self.assertIn(second, output)
        self.assert_not_leaked(BODY64, output)

    def test_pem_header_followed_by_a_blank_line(self):
        text = f"{DASHES}BEGIN RSA PRIV" + f"ATE KEY{DASHES}\n\n{BODY64}\n{DASHES}END RSA PRIVATE KEY{DASHES}\n"
        code, output = self.check({"key.pem": text})
        self.assertEqual(code, 1, output)

    def test_public_certificate_passes(self):
        text = f"{DASHES}BEGIN CERTIFICATE{DASHES}\n{BODY64}\n{BODY64}\n{DASHES}END CERTIFICATE{DASHES}\n"
        code, output = self.check({"cert.pem": text})
        self.assertEqual(code, 0, output)

    def test_open_stdin_does_not_hang(self):
        head = self.repo.build(self.base, {"a.txt": "x\n"})
        proc = subprocess.Popen(
            [sys.executable, "-I", str(CHECK), self.base, head],
            cwd=self.repo.root, env=ENV, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        try:
            self.assertEqual(proc.wait(timeout=30), 0)
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.stdin.close()
            proc.wait()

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
        code, output = run_check(self.repo.root, self.base)
        self.assertEqual(code, 2, output)


if __name__ == "__main__":
    unittest.main()
