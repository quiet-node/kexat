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
import resource
import subprocess
import sys
import tempfile
import time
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
# blocking samples at the hook's minimum length and weakest boundary and passing samples just short of it.
# The parity tests below fail when the hook gains, loses or changes a pattern, so a change to the hook is
# always paired with a review of the CI scan.
HOOK_PATTERNS = {
    r"AGE-SECRET-KEY-(PQ-)?1[02-9AC-HJ-NP-Z]{58}": (
        ["xAGE-SECRET-" + "KEY-1" + bech32(58), "xAGE-SECRET-" + "KEY-PQ-1" + bech32(58)],
        ["AGE-SECRET-" + "KEY-PQ-1" + bech32(57)],
    ),
    r"age-secret-key-(pq-)?1[02-9ac-hj-np-z]{58}": (
        ["xage-secret-" + "key-1" + bech32(58, False), "xage-secret-" + "key-pq-1" + bech32(58, False)],
        ["age-secret-" + "key-1" + bech32(57, False)],
    ),
    r"(^|[^A-Za-z0-9])gh[pousr]_[A-Za-z0-9]{36}": (
        ["_gh" + kind + "_" + alnum(36) for kind in "pousr"],
        ["_gh" + "p_" + alnum(35)],
    ),
    r"github_pat_[A-Za-z0-9]{22}_[A-Za-z0-9]{59}": (
        ["xgithub" + "_pat_" + alnum(22) + "_" + alnum(59)],
        ["github" + "_pat_" + alnum(22) + "_" + alnum(20)],
    ),
    r"(^|[^A-Za-z0-9])(AKIA|ASIA)[A-Z0-9]{16}([^A-Za-z0-9]|$)": (
        ["_AK" + "IA" + UPPER[:16] + "_", "_AS" + "IA" + UPPER[:16]],
        ["_AK" + "IA" + UPPER[:15]],
    ),
    r"""[Aa][Ww][Ss]_?[Ss][Ee][Cc][Rr][Ee][Tt]_?([Aa][Cc][Cc][Ee][Ss][Ss]_?)?[Kk][Ee][Yy]["']?[[:space:]]*[:=]>?[[:space:]]*["']?[A-Za-z0-9/+]{40}([^A-Za-z0-9/+]|$)""": (
        ["AwS_SeCrEt_KeY'=> '" + alnum(40, "/+") + "'", "awssecretaccesskey:" + alnum(40)],
        ["aws_secret" + "_key = " + alnum(39)],
    ),
    r"(^|[^A-Za-z0-9])xox[abposr]-[A-Za-z0-9-]{10,}": (
        ["_xox" + kind + "-" + alnum(10, "-") for kind in "abposr"],
        ["xo" + "xb-" + alnum(9)],
    ),
    r"xapp-[0-9]+-[A-Za-z0-9]+-[0-9]+-[A-Za-z0-9]{40,}": (
        ["xxa" + "pp-1-A-1-" + alnum(40)],
        ["xa" + "pp-1-" + "AAA"],
    ),
    r"hooks\.slack\.com/services/T[A-Za-z0-9_]+/B[A-Za-z0-9_]+/[A-Za-z0-9_]{20,}": (
        ["xhooks.slack" + ".com/services/T_/B_/" + "_" * 20],
        ["hooks.slack" + ".com/services/T0/B0/" + alnum(19)],
    ),
    r"(^|[^A-Za-z0-9])[rs]k_live_[A-Za-z0-9]{24,}": (
        ["_" + kind + "k_live_" + alnum(24) for kind in "rs"],
        ["s" + "k_live_" + alnum(23)],
    ),
    r"(^|[^A-Za-z0-9_-])sk-(ant-|proj-)?[A-Za-z0-9_-]{32,}": (
        [".s" + "k-" + "_-" * 16, ".s" + "k-ant-" + alnum(32), ".s" + "k-proj-" + alnum(32)],
        ["s" + "k-" + alnum(31)],
    ),
    r"AIza[0-9A-Za-z_-]{35}": (["xAI" + "za" + alnum(35, "_-")], ["AI" + "za" + alnum(34)]),
    r"glpat-[A-Za-z0-9_-]{20}": (["xglp" + "at-" + alnum(20, "_-")], ["glp" + "at-" + alnum(19)]),
    r"(^|[^A-Za-z0-9_])npm_[A-Za-z0-9]{36}": (["-np" + "m_" + alnum(36)], ["np" + "m_" + alnum(35)]),
    r"pypi-AgEIcHlwaS5vcmc[A-Za-z0-9_-]{50,}": (
        ["xpy" + "pi-AgEIcHlwaS5vcmc" + alnum(50, "_-")],
        ["py" + "pi-" + alnum(39)],
    ),
    r"(^|[^A-Za-z0-9_])hf_[A-Za-z0-9]{34}": (["-h" + "f_" + alnum(34)], ["h" + "f_" + alnum(33)]),
    r"dckr_pat_[A-Za-z0-9_-]{27}": (["xdck" + "r_pat_" + alnum(27, "_-")], ["dck" + "r_pat_" + alnum(26)]),
    r"(^|[^A-Za-z0-9])SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}": (
        ["_S" + "G." + alnum(22, "_-") + "." + alnum(43, "_-")],
        ["S" + "G." + alnum(22) + "." + alnum(42)],
    ),
    r"LS0tLS1CRUdJTi[A-Za-z0-9+/]{0,60}(UFJJVkFURSBL|SVZBVEUgS0VZ|UklWQVRFIEtF)[A-Za-z0-9+/]{40,}": (
        ["xLS0tLS1CRUdJ" + "Ti" + marker + "A" * 40 for marker in B64_MARKERS],
        ["LS0tLS1CRUdJ" + "Ti" + "A" * 30],
    ),
}

# What each awk program of the hook must block; the CI scan must block it too.
HOOK_AWK = {
    "pem_awk": [STRUCTURAL[name] for name in STRUCTURAL if "wrapped" not in name],
    "b64_awk": [STRUCTURAL["base64-wrapped private key wrapped at 20 characters"]],
}

# The hook's secret-scan code, pinned by SHA-256 so that any edit to it fails the parity tests: the patterns
# and rules, the commit-message scan, and the per-file scan of the staged blobs. Each region runs from a
# start marker line to an end marker that the hook holds today; a missing marker fails, never skips.
HOOK_REGIONS = {
    "patterns and rules": (
        "\n# (d) Key and token patterns", '\nif [ "$has_author"',
        "a1e7039e9549ea4e8f958e826cf14b6df28260689ad3a87e67ccb5af3a804498",
    ),
    "commit-message scan": (
        "\nif printf '%s\\n' \"$msg\" | grep -E -q \"${secret_args[@]}\"", "\nfi\n",
        "04bb9903c701f971060981b41bddfd02d0c40a8929b74671bb95c7d937b017f3",
    ),
    "staged blob scan": (
        "\n# (d) No key or token material", "\n# (e) ",
        "fa911d23dbaa5e68cf1b2820e156871f3a3922b8fde298cbd47505b55957522f",
    ),
}

# Every line of the whole hook that calls grep, awk or sed, or makes a [[ =~ ]] match, in order and with its
# outer whitespace removed (comment lines are skipped), pinned by SHA-256 of the lines joined by newlines.
# A scan call added, removed or changed anywhere in the hook fails, even outside the regions above.
SCAN_CALL = re.compile(r"(?:^|[\s|(;&!])(?:grep|awk|sed)(?=\s)|\[\[.*=~")
HOOK_SCAN_CALLS_DIGEST = "b9b0bf374e65274217d85e71073cd0dfcba8e495d47ea3fdaf54983559c67d31"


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


LINK_A, LINK_B = "1" * 40, "2" * 40
GITLINK_PATH = "scripts/s"
GITMODULES = f'[submodule "s"]\n\tpath = {GITLINK_PATH}\n\turl = ./s\n\tignore = all\n'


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
            elif isinstance(change, tuple) and change[0] == "gitlink":
                self.git("update-index", "--add", "--cacheinfo", f"160000,{change[1]},{path}")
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


def child_processor_seconds():
    """Return the processor time, user and system, of every child process that has ended and been waited for."""
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


class CheckSecretsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))
        cls.base = cls.repo.build([], {"README.md": "# Kexat\n", "old.env": SECRETS["Slack bot token"]})

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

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

    def check(self, changes, message="change"):
        head = self.repo.build(self.base, changes, message)
        return run_check(self.repo.root, self.base, head)

    def gitlink_cases(self):
        """Return (name, old commit, new commit) for a gitlink added, changed and removed, with the
        work tree's .gitmodules telling git to ignore it."""
        linked = self.repo.build(self.base, {GITLINK_PATH: ("gitlink", LINK_A)})
        cases = (
            ("added", self.base, linked),
            ("changed", linked, self.repo.build(linked, {GITLINK_PATH: ("gitlink", LINK_B)})),
            ("removed", linked, self.repo.build(linked, {GITLINK_PATH: None})),
        )
        modules = Path(self.repo.root, ".gitmodules")
        modules.write_text(GITMODULES, encoding="utf-8")
        self.addCleanup(modules.unlink)
        return cases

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

    def test_deleting_lines_that_assemble_a_key_fails(self):
        head = '[\n  "' + PEM_HEAD + '",\n'
        body = '  "' + BODY64 + '",\n]\n'
        end_line = f"{DASHES}END RSA PRIVATE KEY{DASHES}\n"
        wrapped = [WRAPPED[start:start + 20] + "\n" for start in range(0, len(WRAPPED), 20)]
        cases = {
            "END line between header and body": (head + end_line + body, head + body),
            "filler longer than the window": (head + "x\n" * 30 + body, head + body),
            "comment inside a wrapped base64 key": (
                "".join(wrapped[:3]) + "# note\n" + "".join(wrapped[3:]), "".join(wrapped),
            ),
        }
        for name, (split, joined) in cases.items():
            with self.subTest(name):
                first = self.repo.build(self.base, {"key.json": split})
                code, output = run_check(self.repo.root, self.base, first)
                self.assertEqual(code, 0, output)
                second = self.repo.build(first, {"key.json": joined})
                code, output = run_check(self.repo.root, first, second)
                self.assertEqual(code, 1, output)
                self.assert_not_leaked(BODY64, output)

    def test_moving_an_existing_key_passes(self):
        text = '[\n  "' + PEM_HEAD + '",\n  "' + BODY64 + '",\n]\n'
        first = self.repo.build(self.base, {"key.json": text})
        second = self.repo.build(first, {"key.json": "intro\n\n" + text})
        code, output = run_check(self.repo.root, first, second)
        self.assertEqual(code, 0, output)

    def test_wrapped_base64_certificate_passes(self):
        cert = f"{DASHES}BEGIN CERTIFICATE{DASHES}\n{BODY64}\n{BODY64}\n{DASHES}END CERTIFICATE{DASHES}\n"
        encoded = base64.b64encode(cert.encode()).decode()
        text = "\n".join(encoded[start:start + 20] for start in range(0, len(encoded), 20)) + "\n"
        code, output = self.check({"ca.b64": text})
        self.assertEqual(code, 0, output)

    def test_header_in_prose_then_public_key_line_blocks(self):
        # Current behaviour, shared with the local hook: a private key header named in prose and followed
        # within 30 lines by a long mixed base64 run, such as an SSH public key, blocks. CI must block at least
        # what the hook blocks, so narrowing this is owed to a change of the hook and this scan together.
        text = (f"A key file starts with {DASHES}BEGIN OPENSSH PRIV" + f"ATE KEY{DASHES}.\n\n"
                "Its public half looks like ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA" + alnum(44) + "\n")
        code, output = self.check({"docs/keys.md": text})
        self.assertEqual(code, 1, output)

    def test_many_base64_begin_prefixes_scan_in_linear_time(self):
        # 1 MB of lines that each hold only the base64 of "-----BEGIN" and a few more base64 characters, so
        # the joined run holds 50,000 prefixes: a scan that is quadratic in them runs past the job timeout.
        prefix = "LS0tLS1CRUdJ" + "Ti"
        shapes = {
            "prefix and 6 characters": (prefix + "AAAAAA\n") * 50000,
            "prefix, marker and padding": (prefix + "SVZBVEUgS0VZ" + "=\n") * 40000,
        }
        for name, text in shapes.items():
            with self.subTest(name):
                head = self.repo.build(self.base, {"big.b64": text})
                # Processor time, not elapsed time: a busy machine delays the scan without making it do more work.
                start = child_processor_seconds()
                code, output = run_check(self.repo.root, self.base, head)
                self.assertEqual(code, 0, output)
                self.assertLess(child_processor_seconds() - start, 5, "the base64 join search is too slow")

    def test_error_during_a_read_ends_git_quickly(self):
        module = load_check_module()
        oid = self.repo.git("hash-object", "-w", "--stdin", stdin=b"a" * (4 << 20)).strip()
        cwd = os.getcwd()
        os.chdir(self.repo.root)
        try:
            start = time.monotonic()
            with self.assertRaises(RuntimeError):
                with module.BlobReader() as reader:
                    # A blob requested and never read leaves git blocked on its output when the error is raised.
                    reader.proc.stdin.write(oid + b"\n")
                    reader.proc.stdin.flush()
                    raise RuntimeError("synthetic error")
            self.assertLess(time.monotonic() - start, 2)
            self.assertIsNotNone(reader.proc.returncode)
        finally:
            os.chdir(cwd)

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

    def test_gitmodules_cannot_hide_a_gitlink(self):
        # A gitlink is not a blob, so no scan result depends on it: only git's listing shows that it was seen.
        module = load_check_module()
        run_git, listings = module.git, []
        module.git = lambda *args: listings.append(run_git(*args)) or listings[-1]
        cases = self.gitlink_cases()
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(self.repo.root)
        for name, old, new in cases:
            with self.subTest(name):
                self.assertEqual(module.changed_entries(old, new), [])
                self.assertIn(GITLINK_PATH.encode(), listings[-1])
                code, output = run_check(self.repo.root, old, new)
                self.assertEqual(code, 0, output)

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


def hook_text():
    if not HOOK.is_file():
        raise AssertionError(f"the local hook {HOOK} is missing, so the CI scan cannot be compared with it")
    return HOOK.read_text(encoding="utf-8")


def hook_region(text, name):
    """Return one pinned region of the hook text, from its start marker through its end marker."""
    start_marker, end_marker, _ = HOOK_REGIONS[name]
    start = text.find(start_marker)
    end = text.find(end_marker, start + 1) if start >= 0 else -1
    if start < 0 or end < 0:
        raise AssertionError(f"the hook's {name} markers were not found; update HOOK_REGIONS with the CI scan")
    return text[start + 1:end + len(end_marker)]


def hook_scan_calls(text):
    lines = (line.strip() for line in text.split("\n"))
    return [line for line in lines if line and not line.startswith("#") and SCAN_CALL.search(line)]


def changed_hook_regions(text):
    """Return the names of the pins that differ: the regions of HOOK_REGIONS, and "scan calls"."""
    changed = [
        name for name, (_, _, digest) in HOOK_REGIONS.items()
        if hashlib.sha256(hook_region(text, name).encode()).hexdigest() != digest
    ]
    if hashlib.sha256("\n".join(hook_scan_calls(text)).encode()).hexdigest() != HOOK_SCAN_CALLS_DIGEST:
        changed.append("scan calls")
    return changed


def hook_patterns(section):
    if not re.search(r"""^sq="'"$""", hook_text(), re.M):
        raise AssertionError("the hook no longer defines sq as a single quote, so its patterns cannot be read")
    match = re.search(r"^secret_res=\(\n(.*?)^\)$", section, re.S | re.M)
    if not match:
        raise AssertionError("the hook's secret_res array was not found")
    entries = [shell_word(line.strip()) for line in match.group(1).split("\n") if line.strip()]
    if not entries:
        raise AssertionError("the hook's secret_res array is empty")
    return entries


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


# The POSIX awk features the hook's programs use: match with RSTART and RLENGTH, substr, index, sub, a
# bracket expression with an escaped slash and a character class. BSD awk, mawk and gawk all have them; an
# awk without them would make the parity test report the hook as blocking nothing, so it fails instead.
AWK_PROBE = (
    'BEGIN { s = "ab/c+d!"; if (!match(s, /[a-z+\\/]+/) || RSTART != 1 || RLENGTH != 6) exit 1;'
    ' t = " x "; sub(/^[[:space:]]+/, "", t); if (t != "x ") exit 1;'
    ' if (index("abc", "c") != 3 || substr("abc", 2, 1) != "b") exit 1; exit 0 }'
)


class HookParityTest(unittest.TestCase):
    """The binding CI scan must block everything the advisory local hook blocks (AGENTS.md section 3 rule 4).

    The hook is read as text and never run. Its secret-scan code is pinned by digest, so any edit to it fails
    here until the CI scan is reviewed and the digest updated in the same pull request. Its patterns go to
    grep -E and its pinned awk programs to awk, as the hook passes them, so each sample is shown to be one the
    hook blocks (or passes) before the CI scan is checked against it.
    """

    @classmethod
    def setUpClass(cls):
        cls.text = hook_text()
        cls.section = hook_region(cls.text, "patterns and rules")
        cls.module = load_check_module()

    def ci_blocks(self, sample):
        lines = sample.encode().split(b"\n")
        return bool(self.module.findings_in(lines, range(1, len(lines) + 1)))

    def test_hook_secret_code_is_pinned(self):
        self.assertEqual(
            changed_hook_regions(self.text), [],
            "the hook's secret-scan code or a hook line that calls grep, awk, sed or [[ =~ ]] changed; check whether "
            "check_secrets.py needs the same rule so it blocks everything the hook blocks, then update the digests "
            "(HOOK_REGIONS, HOOK_SCAN_CALLS_DIGEST) and the tables in this file in the same pull request",
        )

    def test_pins_catch_scan_calls_outside_the_regions(self):
        target = "export CARGO_TARGET_DIR=$tmp/target\n"
        mutants = {
            "message grep after the message scan": self.text.replace(
                "\n# git cleans a message",
                "\nprintf '%s\\n' \"$msg\" | grep -E -q -e 'xkey_[a-z]{30}' && block \"x\"\n# git cleans a message"),
            "new array and grep in section (e)": self.text.replace(
                target, target + "extra_res=('xkey_[a-z]{30}')\ngrep -r -l -a -E -e \"${extra_res[0]}\" \"$tree\" && block \"x\"\n"),
        }
        for name, mutant in mutants.items():
            with self.subTest(name):
                self.assertNotEqual(mutant, self.text, "the mutation did not apply; update this test")
                self.assertEqual(changed_hook_regions(mutant), ["scan calls"])

    def test_unrelated_hook_edits_pass_the_pins(self):
        edits = {
            "changed message string": self.text.replace(
                "the hook cannot enter the exported tree.", "the hook cannot enter the tree it exported."),
            "new comment": self.text.replace(
                "export CARGO_TARGET_DIR=$tmp/target\n", "# The build output stays in the temporary folder.\nexport CARGO_TARGET_DIR=$tmp/target\n"),
        }
        for name, edited in edits.items():
            with self.subTest(name):
                self.assertNotEqual(edited, self.text, "the edit did not apply; update this test")
                self.assertEqual(changed_hook_regions(edited), [])

    def test_pins_catch_patterns_added_outside_the_array(self):
        mutants = {
            "secret_args appended": self.text.replace(
                'secret_args+=(-e "$r"); done\n', 'secret_args+=(-e "$r"); done\nsecret_args+=(-e \'xkey_[a-z]{30}\')\n'),
            "secret_res appended": self.text.replace("\n)\nsecret_args=()", "\n)\nsecret_res+=('xkey_[a-z]{30}')\nsecret_args=()"),
            "message grep widened": self.text.replace(
                '"$msg" | grep -E -q "${secret_args[@]}"', '"$msg" | grep -E -q "${secret_args[@]}" -e \'xkey\''),
            "blob grep widened": self.text.replace(
                'grep -r -l -a --null -E "${secret_args[@]}"', 'grep -r -l -a --null -E -e \'xkey\' "${secret_args[@]}"'),
        }
        for name, mutant in mutants.items():
            with self.subTest(name):
                self.assertNotEqual(mutant, self.text, "the mutation did not apply; update this test")
                self.assertNotEqual(changed_hook_regions(mutant), [])

    def test_missing_marker_fails(self):
        for name, (start_marker, _, _) in HOOK_REGIONS.items():
            with self.subTest(name):
                with self.assertRaises(AssertionError):
                    changed_hook_regions(self.text.replace(start_marker, "\n# moved"))

    def test_every_hook_pattern_is_known(self):
        entries = hook_patterns(self.section)
        unknown = [entry for entry in entries if entry not in HOOK_PATTERNS]
        stale = [entry for entry in HOOK_PATTERNS if entry not in entries]
        self.assertEqual(unknown, [], "the hook has patterns this test does not know; cover each in check_secrets.py and add it to HOOK_PATTERNS")
        self.assertEqual(stale, [], "HOOK_PATTERNS lists patterns the hook no longer has; update it from the hook")

    def test_every_hook_pattern_has_blocking_and_passing_samples(self):
        for regex, (blocking, passing) in HOOK_PATTERNS.items():
            with self.subTest(pattern=regex[:40]):
                self.assertTrue(blocking and passing, "every pattern needs at least one blocking and one passing sample")

    def test_ci_matches_the_hook_on_every_pattern_sample(self):
        for regex in hook_patterns(self.section):
            blocking, passing = HOOK_PATTERNS.get(regex, ([], []))
            for sample in blocking:
                with self.subTest(pattern=regex[:40], sample=sample[:6]):
                    self.assertTrue(blocks(["grep", "-E", "-q", "-e", regex], sample), "the sample does not match the hook pattern")
                    self.assertTrue(self.ci_blocks(sample), "the CI scan misses what the hook blocks")
            for sample in passing:
                with self.subTest(pattern=regex[:40], passing=sample[:6]):
                    self.assertFalse(blocks(["grep", "-E", "-q", "-e", regex], sample), "the passing sample matches the hook pattern")
                    self.assertFalse(self.ci_blocks(sample), "the CI scan blocks a value too short for its format")

    def test_awk_has_the_features_the_hook_uses(self):
        self.assertTrue(blocks(["awk", AWK_PROBE], ""), "this awk lacks a POSIX feature the hook's programs use")

    def test_ci_blocks_every_hook_awk_sample(self):
        # A changed program is never run: awk can start processes, and the test runs only hook text it has pinned.
        if "patterns and rules" in changed_hook_regions(self.text):
            self.fail("the hook's patterns and rules changed, so its awk programs are not run; see test_hook_secret_code_is_pinned")
        for name, samples in HOOK_AWK.items():
            program = hook_awk(self.section, name)
            for sample in samples:
                with self.subTest(name, sample=sample[:6]):
                    self.assertTrue(blocks(["awk", program], sample), "the sample does not trip the hook program")
                    self.assertTrue(self.ci_blocks(sample), "the CI scan misses what the hook blocks")


if __name__ == "__main__":
    unittest.main()
