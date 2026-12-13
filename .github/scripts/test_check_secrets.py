"""Tests for check_secrets.py, each case built as commits in a temporary git repository.

Every secret-shaped value is built at run time from parts, so this file holds no value that
a secret scanner, this one included, would flag. The values are throwaway test data.

Run: PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .github/scripts -p 'test_*.py'
"""

import base64
import hashlib
import importlib.util
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check_secrets.py")
HOOK = Path(__file__).resolve().parents[2] / ".claude" / "hooks" / "commit-checks.sh"
CAP = 8 << 20
BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l".upper()
BODY64 = "b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtz"
DASHES = "-" * 5
ALNUM = "aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bC1dE3fG5hJ7kL9mN1pQ3sT5vW7yZ9bC1dE3fG5"
UPPER = "Q3EGRIQ7ZJ5TNVXWQ3EGRIQ7ZJ5TNVXW"


def alnum(count, extra=""):
    """Return COUNT throwaway characters, mixing in EXTRA where a format allows more than letters and digits."""
    text = (extra + ALNUM) * (count // len(ALNUM) + 2)
    return text[:count]


def bech32(count, upper=True):
    text = (BECH32 * (count // len(BECH32) + 1))[:count]
    return text if upper else text.lower()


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
    "age post-quantum secret key": "AGE-SECRET-" + "KEY-PQ-1" + bech32(58) + "\n",
    "age secret key in lower case": "age-secret-" + "key-1" + bech32(58, upper=False) + "\n",
    "age post-quantum secret key in lower case": "age-secret-" + "key-pq-1" + bech32(58, upper=False) + "\n",
    "GitHub token after an underscore": "MY_gh" + "u_" + alnum(36) + "\n",
    "GitHub fine-grained token after a letter": "xgithub" + "_pat_" + alnum(22) + "_" + alnum(59) + "\n",
    "AWS access key id between underscores": "ID_AS" + "IA" + UPPER[:16] + "_X\n",
    "AWS secret key without access": "aws_secret" + "_key => " + alnum(40, "/+") + "\n",
    "Slack xoxo token": "_xo" + "xo-" + alnum(10) + "\n",
    "Slack app token after a letter": "xxa" + "pp-1-A0-1-" + alnum(40) + "\n",
    "Slack webhook without a scheme": "hooks.slack" + ".com/services/T0_ab/B0_cd/" + alnum(20, "_") + "\n",
    "Stripe secret key": "_s" + "k_live_" + alnum(24) + "\n",
    "Stripe restricted key": "r" + "k_live_" + alnum(24) + "\n",
    "Google API key": "xAI" + "za" + alnum(35, "_-") + "\n",
    "GitLab personal access token": "xglp" + "at-" + alnum(20, "_-") + "\n",
    "npm token": "-np" + "m_" + alnum(36) + "\n",
    "PyPI token after a letter": "xpy" + "pi-" + "AgEIcHlwaS5vcmc" + alnum(50, "_-") + "\n",
    "Docker Hub token after a letter": "xdck" + "r_pat_" + alnum(27, "_-") + "\n",
    "SendGrid key after an underscore": "_S" + "G." + alnum(22) + "." + alnum(43) + "\n",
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
    "age post-quantum and lower-case prefixes alone": "Also AGE-SECRET-" + "KEY-PQ-1 and age-secret-" + "key-pq-1.\n",
    "AWS secret key name alone": "Set aws_secret" + "_key => from the environment.\n",
    "Slack webhook host alone": "Webhooks post to hooks.slack" + ".com/services/ addresses.\n",
    "Stripe prefixes alone": "Live keys start with s" + "k_live_ or r" + "k_live_.\n",
    "Google prefix alone": "Google API keys start with AI" + "za.\n",
    "GitLab prefix alone": "GitLab tokens start with glp" + "at-.\n",
    "npm prefix alone": "npm tokens start with np" + "m_ and end in a checksum.\n",
    "PyPI prefix alone": "PyPI tokens start with py" + "pi- and a macaroon.\n",
    "Hugging Face prefix alone": "Hugging Face tokens start with h" + "f_ and letters.\n",
    "Docker Hub prefix alone": "Docker Hub tokens start with dck" + "r_pat_ and letters.\n",
    "PEM header with prose below it": f"{DASHES}BEGIN RSA PRIV" + f"ATE KEY{DASHES}\n\nThe base64 body follows, then the END line.\n",
    "PuTTY header with prose below it": "PuTTY-User-Key-" + "File-3:\nthen the Encryption line and the key lines.\n",
}


PEM_HEAD = f"{DASHES}BEGIN RSA PRIV" + f"ATE KEY{DASHES}"
PUTTY_HEAD = "PuTTY-User-Key-" + "File-3:"
WRAPPED = base64.b64encode((f"{DASHES}BEGIN OPENSSH PRIV" + f"ATE KEY{DASHES}\n" + BODY64 + "\n").encode()).decode()
B64_MARKERS = ("UFJJVkFURSBL", "SVZBVEUgS0VZ", "UklWQVRFIEtF")

# Keys whose body is not a line of its own: the local hook blocks each of these, so the CI scan must too.
STRUCTURAL = {
    "private key in concatenated string literals": '"' + PEM_HEAD + '\\n" +\n"' + BODY64 + '\\n" +\n',
    "private key as a JSON array of lines": '[\n  "' + PEM_HEAD + '",\n  "' + BODY64 + '",\n]\n',
    "PuTTY key whose header names no algorithm": PUTTY_HEAD + "\nEncryption: none\n" + BODY64 + "\n",
    "base64-wrapped private key wrapped at 20 characters": "\n".join(
        WRAPPED[start:start + 20] for start in range(0, len(WRAPPED), 20)
    ) + "\n",
}

# Every pattern of the local hook's secret_res array, spelled exactly as the shell gives it to grep, with
# samples at the hook's minimum length and weakest boundary. The drift guard below fails when the hook gains,
# loses or changes a pattern, so a change to the hook is always paired with a review of the CI scan.
HOOK_PATTERNS = {
    r"AGE-SECRET-KEY-(PQ-)?1[02-9AC-HJ-NP-Z]{58}": [
        "xAGE-SECRET-" + "KEY-1" + bech32(58), "xAGE-SECRET-" + "KEY-PQ-1" + bech32(58),
    ],
    r"age-secret-key-(pq-)?1[02-9ac-hj-np-z]{58}": [
        "xage-secret-" + "key-1" + bech32(58, False), "xage-secret-" + "key-pq-1" + bech32(58, False),
    ],
    r"(^|[^A-Za-z0-9])gh[pousr]_[A-Za-z0-9]{36}": ["_gh" + kind + "_" + alnum(36) for kind in "pousr"],
    r"github_pat_[A-Za-z0-9]{22}_[A-Za-z0-9]{59}": ["xgithub" + "_pat_" + alnum(22) + "_" + alnum(59)],
    r"(^|[^A-Za-z0-9])(AKIA|ASIA)[A-Z0-9]{16}([^A-Za-z0-9]|$)": [
        "_AK" + "IA" + UPPER[:16] + "_", "_AS" + "IA" + UPPER[:16],
    ],
    r"""[Aa][Ww][Ss]_?[Ss][Ee][Cc][Rr][Ee][Tt]_?([Aa][Cc][Cc][Ee][Ss][Ss]_?)?[Kk][Ee][Yy]["']?[[:space:]]*[:=]>?[[:space:]]*["']?[A-Za-z0-9/+]{40}([^A-Za-z0-9/+]|$)""": [
        "AwS_SeCrEt_KeY'=> '" + alnum(40, "/+") + "'", "awssecretaccesskey:" + alnum(40),
    ],
    r"(^|[^A-Za-z0-9])xox[abposr]-[A-Za-z0-9-]{10,}": ["_xox" + kind + "-" + alnum(10, "-") for kind in "abposr"],
    r"xapp-[0-9]+-[A-Za-z0-9]+-[0-9]+-[A-Za-z0-9]{40,}": ["xxa" + "pp-1-A-1-" + alnum(40)],
    r"hooks\.slack\.com/services/T[A-Za-z0-9_]+/B[A-Za-z0-9_]+/[A-Za-z0-9_]{20,}": [
        "xhooks.slack" + ".com/services/T_/B_/" + "_" * 20,
    ],
    r"(^|[^A-Za-z0-9])[rs]k_live_[A-Za-z0-9]{24,}": ["_" + kind + "k_live_" + alnum(24) for kind in "rs"],
    r"(^|[^A-Za-z0-9_-])sk-(ant-|proj-)?[A-Za-z0-9_-]{32,}": [
        ".s" + "k-" + "_-" * 16, ".s" + "k-ant-" + alnum(32), ".s" + "k-proj-" + alnum(32),
    ],
    r"AIza[0-9A-Za-z_-]{35}": ["xAI" + "za" + alnum(35, "_-")],
    r"glpat-[A-Za-z0-9_-]{20}": ["xglp" + "at-" + alnum(20, "_-")],
    r"(^|[^A-Za-z0-9_])npm_[A-Za-z0-9]{36}": ["-np" + "m_" + alnum(36)],
    r"pypi-AgEIcHlwaS5vcmc[A-Za-z0-9_-]{50,}": ["xpy" + "pi-AgEIcHlwaS5vcmc" + alnum(50, "_-")],
    r"(^|[^A-Za-z0-9_])hf_[A-Za-z0-9]{34}": ["-h" + "f_" + alnum(34)],
    r"dckr_pat_[A-Za-z0-9_-]{27}": ["xdck" + "r_pat_" + alnum(27, "_-")],
    r"(^|[^A-Za-z0-9])SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}": [
        "_S" + "G." + alnum(22, "_-") + "." + alnum(43, "_-"),
    ],
    r"LS0tLS1CRUdJTi[A-Za-z0-9+/]{0,60}(UFJJVkFURSBL|SVZBVEUgS0VZ|UklWQVRFIEtF)[A-Za-z0-9+/]{40,}": [
        "xLS0tLS1CRUdJ" + "Ti" + marker + "A" * 40 for marker in B64_MARKERS
    ],
}

# The other detectors of the hook's secret section. The awk programs are pinned by digest because they are
# rules, not patterns: when one changes, the CI rule in check_secrets.py that mirrors it is reviewed and the
# digest updated. The samples are what each program must block, and the CI scan must block them too.
HOOK_SCALARS = {
    "key_head_re": "-----BEGIN ([A-Z0-9]+ )*PRIVATE KEY( BLOCK)?-----|PuTTY-User-Key-File-[0-9]+:",
    "b64_head": "LS0tLS1CRUdJTi",
}
HOOK_AWK = {
    "pem_awk": (
        "a294f285ea2965bda6b94a935e1ac03d9959fcb0e27b30c435152acae95d010a",
        [STRUCTURAL[name] for name in STRUCTURAL if "wrapped" not in name],
    ),
    "b64_awk": (
        "ebb1538b7eeafa46fb786c41376d1dddc03690a4da1299d2b3914463af849dcb",
        [STRUCTURAL["base64-wrapped private key wrapped at 20 characters"]],
    ),
}
HOOK_NAMES = {"secret_res", "secret_args", *HOOK_SCALARS, *HOOK_AWK}
# The hook's per-file scan, which applies the detectors above to every staged blob, pinned the same way.
HOOK_BLOB_SCAN_DIGEST = "90549e4f81f25bdd39f4aa6c36ad4d64bcd52571978ae7349317c8e22a56f579"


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

    def test_key_body_off_its_own_line_fails_without_leaking(self):
        for name, value in STRUCTURAL.items():
            with self.subTest(name):
                code, output = self.check({"config/key.txt": value})
                self.assertEqual(code, 1, output)
                self.assert_not_leaked(BODY64, output)
                self.assert_not_leaked(WRAPPED[14:], output)

    def test_key_body_added_below_an_existing_header_fails(self):
        first = self.repo.build(self.base, {"key.json": "[\n  " + '"' + PEM_HEAD + '",\n]\n'})
        second = self.repo.build(first, {"key.json": "[\n  " + '"' + PEM_HEAD + '",\n  "' + BODY64 + '",\n]\n'})
        code, output = run_check(self.repo.root, first, second)
        self.assertEqual(code, 1, output)

    def test_key_header_added_above_an_existing_body_fails(self):
        first = self.repo.build(self.base, {"key.json": '[\n  "' + BODY64 + '",\n]\n'})
        second = self.repo.build(first, {"key.json": '[\n  "' + PEM_HEAD + '",\n  "' + BODY64 + '",\n]\n'})
        code, output = run_check(self.repo.root, first, second)
        self.assertEqual(code, 1, output)

    def test_key_body_beyond_the_window_or_after_end_passes(self):
        far = '"' + PEM_HEAD + '",\n' + "x\n" * 30 + '"' + BODY64 + '",\n'
        ended = '"' + PEM_HEAD + '",\n' + f"{DASHES}END RSA PRIVATE KEY{DASHES}\n" + '"' + BODY64 + '",\n'
        for name, text in (("beyond 30 lines", far), ("after the END line", ended)):
            with self.subTest(name):
                code, output = self.check({"docs/key.md": text})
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


def load_check_module():
    spec = importlib.util.spec_from_file_location("check_secrets_under_test", CHECK)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def shell_word(word):
    """Return the value of one quoted shell word, refusing any quoting or expansion this parser does not know."""
    if len(word) >= 2 and word[0] == word[-1] == "'" and "'" not in word[1:-1]:
        return word[1:-1]
    if not (len(word) >= 2 and word[0] == word[-1] == '"'):
        raise AssertionError(f"hook pattern is not a single quoted word: {word[:40]}")
    body, out, index = word[1:-1], [], 0
    while index < len(body):
        char = body[index]
        if char == "\\" and index + 1 < len(body) and body[index + 1] in '"$\\`':
            out.append(body[index + 1])
            index += 2
        elif char == "$" and re.match(r"\$sq(?![A-Za-z0-9_])", body[index:]):
            out.append("'")
            index += 3
        elif char in '$"`':
            raise AssertionError(f"hook pattern uses an expansion this test cannot resolve: {word[:40]}")
        else:
            out.append(char)
            index += 1
    return "".join(out)


def hook_secret_section():
    """Return the hook's key and token section: from its (d) comment to the author check that follows it."""
    if not HOOK.is_file():
        raise AssertionError(f"the local hook {HOOK} is missing, so the CI scan cannot be compared with it")
    text = HOOK.read_text(encoding="utf-8")
    if not re.search(r"""^sq="'"$""", text, re.M):
        raise AssertionError("the hook no longer defines sq as a single quote, so its patterns cannot be read")
    start = text.find("\n# (d) Key and token patterns")
    end = text.find('\nif [ "$has_author"', start)
    if start < 0 or end < 0:
        raise AssertionError("the hook's key and token section was not found; update hook_secret_section")
    return text[start + 1:end]


def hook_patterns(section):
    match = re.search(r"^secret_res=\(\n(.*?)^\)$", section, re.S | re.M)
    if not match:
        raise AssertionError("the hook's secret_res array was not found")
    entries = [shell_word(line.strip()) for line in match.group(1).split("\n") if line.strip()]
    if not entries:
        raise AssertionError("the hook's secret_res array is empty")
    return entries


def hook_scalar(section, name):
    match = re.search(rf"^{name}=(?:'([^']*)'|([A-Za-z0-9+/_-]+))$", section, re.M)
    if not match:
        raise AssertionError(f"the hook's {name} was not found as a single-quoted or plain assignment")
    return match.group(1) if match.group(1) is not None else match.group(2)


def hook_awk(section, name):
    match = re.search(rf"^{name}='(.*?)'$", section, re.S | re.M)
    if not match:
        raise AssertionError(f"the hook's {name} program was not found")
    return match.group(1)


def blocks(command, sample):
    """Return whether a grep or awk command, given the sample on standard input, reports a match."""
    result = subprocess.run(command, input=sample.encode() + b"\n", env=ENV, capture_output=True, timeout=30)
    if result.returncode > 1:
        raise AssertionError(f"{command[0]} failed: {result.stderr.decode('utf-8', 'replace')}")
    return result.returncode == 0


class HookParityTest(unittest.TestCase):
    """The binding CI scan must block everything the advisory local hook blocks (AGENTS.md section 3 rule 4).

    The hook is read as text and never run: its patterns go to grep -E and its awk programs to awk, as the
    hook itself passes them, so each sample is shown to be one the hook blocks before the CI scan is checked.
    """

    @classmethod
    def setUpClass(cls):
        cls.section = hook_secret_section()
        cls.module = load_check_module()

    def ci_blocks(self, sample):
        lines = sample.encode().split(b"\n")
        return bool(self.module.findings_in(lines, range(1, len(lines) + 1)))

    def test_hook_section_holds_only_known_detectors(self):
        names = set(re.findall(r"^([A-Za-z_][A-Za-z0-9_]*)=", self.section, re.M))
        self.assertEqual(names, HOOK_NAMES, "the hook's secret section gained or lost a detector; add it here and to check_secrets.py")

    def test_every_hook_pattern_is_known(self):
        entries = hook_patterns(self.section)
        unknown = [entry for entry in entries if entry not in HOOK_PATTERNS]
        stale = [entry for entry in HOOK_PATTERNS if entry not in entries]
        self.assertEqual(unknown, [], "the hook has patterns this test does not know; cover each in check_secrets.py and add it to HOOK_PATTERNS")
        self.assertEqual(stale, [], "HOOK_PATTERNS lists patterns the hook no longer has; update it from the hook")

    def test_ci_blocks_every_hook_pattern_sample(self):
        for regex in hook_patterns(self.section):
            for sample in HOOK_PATTERNS.get(regex, []):
                with self.subTest(pattern=regex[:40], sample=sample[:6]):
                    self.assertTrue(blocks(["grep", "-E", "-q", "-e", regex], sample), "the sample does not match the hook pattern")
                    self.assertTrue(self.ci_blocks(sample), "the CI scan misses what the hook blocks")

    def test_hook_scalars_are_known(self):
        for name, value in HOOK_SCALARS.items():
            with self.subTest(name):
                self.assertEqual(hook_scalar(self.section, name), value)

    def test_hook_blob_scan_is_known(self):
        text = HOOK.read_text(encoding="utf-8")
        start = text.find("\n# (d) No key or token material")
        end = text.find("\n# (e) ", start)
        self.assertTrue(start >= 0 and end >= 0, "the hook's blob scan was not found; update this test")
        self.assertEqual(
            hashlib.sha256(text[start + 1:end].encode()).hexdigest(), HOOK_BLOB_SCAN_DIGEST,
            "the hook's blob scan changed; check that check_secrets.py still applies every detector it uses, then update HOOK_BLOB_SCAN_DIGEST",
        )

    def test_ci_blocks_every_hook_awk_sample(self):
        for name, (digest, samples) in HOOK_AWK.items():
            program = hook_awk(self.section, name)
            # A changed program is never run: awk can start processes, and the test must not run hook code it has not pinned.
            if hashlib.sha256(program.encode()).hexdigest() != digest:
                self.fail(f"the hook's {name} changed; review the matching rule in check_secrets.py, then update its digest in HOOK_AWK")
            for sample in samples:
                with self.subTest(name, sample=sample[:6]):
                    self.assertTrue(blocks(["awk", program], sample), "the sample does not trip the hook program")
                    self.assertTrue(self.ci_blocks(sample), "the CI scan misses what the hook blocks")


if __name__ == "__main__":
    unittest.main()
