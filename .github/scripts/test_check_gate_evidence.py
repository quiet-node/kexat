"""Tests for check_gate_evidence.py, each case built as a commit in a temporary git repository.

The ignored-test markers are built from parts, so this file does not add markers itself.
"""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check_gate_evidence.py")
IGNORE = "#[" + "ignore"
SKIP_SWIFT = "XCT" + "Skip"
SKIP_CALL = "." + "skip("
CAP = 8 << 20
TEST_ATTR = "#[" + "test]"
CFG_TEST = "#[" + "cfg(test)]"
CFG_OFF = "#[" + "cfg(any())]"
CFG_OFF_INNER = "#![" + "cfg(any())]"
CFG_ATTR_IGNORE = "#[" + "cfg_attr(not(feature = \"x\"), ign" + "ore)]"
SHOULD_PANIC = "#[" + "should_panic]"
PYTEST_SKIP = "@pytest.mark." + "skip"
SWIFT_TESTS = "func testA() {}\nfunc testB() {}\n"
CRATE = "[package]\nname = \"x\"\n\n[lib]\npath = \"src/lib.rs\"\n"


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

    def build(self, parent, changes, message="change"):
        """Commit the parent's tree with the changes applied and return the new commit."""
        if parent:
            self.git("read-tree", parent)
        else:
            self.git("read-tree", "--empty")
        for path, change in changes.items():
            if change is None:
                self.git("rm", "--cached", "-q", "--", path)
            elif isinstance(change, tuple) and change[0] == "symlink":
                self.git("rm", "--cached", "-q", "--ignore-unmatch", "--", path)
                self.stage(path, change[1], mode="120000")
            elif isinstance(change, tuple) and change[0] == "mode":
                self.stage(path, change[2], mode=change[1])
            elif isinstance(change, tuple) and change[0] == "rename":
                blob = self.git("rev-parse", f"{parent}:{path}").decode().strip()
                self.git("rm", "--cached", "-q", "--", path)
                self.git("update-index", "--add", "--cacheinfo", f"100644,{blob},{change[1]}")
            else:
                self.stage(path, change)
        tree = self.git("write-tree").decode().strip()
        args = ["commit-tree", tree, "-m", message]
        if parent:
            args += ["-p", parent]
        return self.git(*args).decode().strip()


def run_check(cwd, *args):
    result = subprocess.run(
        [sys.executable, "-I", str(CHECK), *args], cwd=cwd, env=ENV, capture_output=True, timeout=120,
    )
    return result.returncode, (result.stdout + result.stderr).decode("utf-8", "replace")


TEST_A = "fn a() {}\nfn b() {}\n"
LIB = f"#[test]\n{IGNORE} = \"slow\"]\nfn slow() {{}}\n\nfn other() {{}}\n"

BASE_FILES = {
    "tests/a.rs": TEST_A,
    "tests/short.rs": "x\n",
    "tests/a b.rs": TEST_A,
    "tests/new\nline.rs": TEST_A,
    "tests/-rf.rs": TEST_A,
    "tеsts/look.rs": TEST_A,
    "crates/core/tests/b.rs": "#[test]\nfn b() {}\n",
    "app/Tests/T.swift": "func t() {}\n",
    "fuzz/corpus/parse/seed1": b"abcdef",
    "Fixtures/compat/v1.bin": b"0123",
    "Fixtures/other/a.txt": "aaaa\n",
    "Vectors/hkdf.json": "{\"a\": 1}\n",
    "VECTORS/legacy.json": "{\"a\": 1}\n",
    "testsuite/a.rs": TEST_A,
    "src/lib.rs": LIB,
    "docs/notes.md": "x\n",
    "app/KexatTests/ATests.swift": SWIFT_TESTS,
    "app/Sources/Helper.swift": "func testHelper() {}\nfunc other() {}\n",
    "src/unit.rs": f"{CFG_TEST}\nmod tests {{\n    {TEST_ATTR}\n    fn a() {{}}\n}}\n",
    "crates/x/Cargo.toml": CRATE,
}

CASES = [
    ("clean change", {"docs/notes.md": "y\n"}, 0),
    ("new test file", {"tests/c.rs": "fn c() {}\n"}, 0),
    ("new corpus file", {"fuzz/corpus/parse/seed2": b"xyz"}, 0),
    ("test file grows", {"tests/a.rs": TEST_A + "fn c() {}\n"}, 0),
    ("vector file grows", {"Vectors/hkdf.json": "{\"a\": 1, \"b\": 2}\n"}, 0),
    ("same size edit", {"tests/a.rs": TEST_A.replace("a()", "x()")}, 0),
    ("mode change only", {"tests/a.rs": ("mode", "100755", TEST_A)}, 0),
    ("test file deleted", {"tests/a.rs": None}, 1),
    ("nested test file deleted", {"crates/core/tests/b.rs": None}, 1),
    ("test file shrinks", {"tests/a.rs": "fn a() {}\n"}, 1),
    ("corpus file shrinks", {"fuzz/corpus/parse/seed1": b"abc"}, 1),
    ("corpus file deleted", {"fuzz/corpus/parse/seed1": None}, 1),
    ("compat fixture shrinks", {"Fixtures/compat/v1.bin": b"01"}, 1),
    ("vector file deleted", {"Vectors/hkdf.json": None}, 1),
    ("case-variant vectors directory", {"VECTORS/legacy.json": None}, 1),
    ("case-variant tests directory", {"app/Tests/T.swift": None}, 1),
    ("other fixture deleted", {"Fixtures/other/a.txt": None}, 0),
    ("testsuite is not tests", {"testsuite/a.rs": None}, 0),
    ("look-alike tests directory", {"tеsts/look.rs": None}, 0),
    ("test file renamed", {"tests/a.rs": ("rename", "tests/c.rs")}, 1),
    ("test file moved out", {"tests/a.rs": ("rename", "src/a.rs")}, 1),
    ("test file replaced by a symlink", {"tests/a.rs": ("symlink", "../src/lib.rs")}, 1),
    ("small test file replaced by a longer symlink",
     {"tests/short.rs": ("symlink", "../src/a-much-longer-target-name.rs")}, 1),
    ("name with a space deleted", {"tests/a b.rs": None}, 1),
    ("name with a newline deleted", {"tests/new\nline.rs": None}, 1),
    ("name with a leading dash deleted", {"tests/-rf.rs": None}, 1),
    ("ignore attribute added", {"src/new.rs": f"{IGNORE}]\nfn t() {{}}\n"}, 1),
    ("ignore attribute with a reason added", {"src/lib.rs": LIB + f"{IGNORE} = \"x\"]\nfn u() {{}}\n"}, 1),
    ("ignore attribute with spaces", {"src/new.rs": "# [ " + "ign" + "ore ]\nfn t() {}\n"}, 1),
    ("existing ignore kept", {"src/lib.rs": LIB + "fn more() {}\n"}, 0),
    ("existing ignore moved", {"src/lib.rs": "fn other() {}\n\n" + LIB.replace("\nfn other() {}\n", "")}, 0),
    ("existing ignore reason changed", {"src/lib.rs": LIB.replace("slow", "slower")}, 0),
    ("Swift skip added", {"app/Tests/T.swift": f"func t() throws {{ throw {SKIP_SWIFT}(\"x\") }}\n"}, 1),
    ("JavaScript skip added", {"ext/a.test.js": f"it{SKIP_CALL}'x', () => {{}});\n"}, 1),
    ("Python skip added", {"tools/test_a.py": f"@unittest{SKIP_CALL}'x')\n"}, 1),
    ("skip in Markdown is prose", {"docs/notes.md": f"x\nUse it{SKIP_CALL}) sparingly.\n"}, 0),
    ("skip in a text file is prose", {"docs/notes.txt": f"it{SKIP_CALL})\n"}, 0),
    ("inner cfg(any()) added", {"src/new.rs": CFG_OFF_INNER + "\nfn t() {}\n"}, 1),
    ("cfg(any()) on a test added", {"src/new.rs": CFG_OFF + "\nfn t() {}\n"}, 1),
    ("cfg_attr ignore added", {"src/new.rs": CFG_ATTR_IGNORE + "\nfn t() {}\n"}, 1),
    ("should_panic added", {"src/new.rs": SHOULD_PANIC + "\nfn t() {}\n"}, 1),
    ("autotests switched off", {"crates/x/Cargo.toml": CRATE + "autotests = false\n"}, 1),
    ("lib tests switched off", {"crates/x/Cargo.toml": CRATE + "test = false\n"}, 1),
    ("test harness switched off", {"crates/x/Cargo.toml": CRATE + "harness = false\n"}, 1),
    ("doctests switched off", {"crates/x/Cargo.toml": CRATE + "doctest = false\n"}, 1),
    ("root Cargo.toml test switch", {"Cargo.toml": "[package]\nname = \"y\"\nautotests = false\n"}, 1),
    ("pytest skip added", {"tools/test_b.py": PYTEST_SKIP + "\ndef test_b(): pass\n"}, 1),
    ("pytest skipif added", {"tools/test_b.py": PYTEST_SKIP + "if(True, reason='x')\n"}, 1),
    ("unittest skip-if helper added", {"tools/test_b.py": "@unittest." + "skip" + "If(True, 'x')\n"}, 1),
    ("unittest skip-test helper added", {"tools/test_b.py": "def test_b(self):\n    self." + "skip" + "Test('x')\n"}, 1),
    ("JavaScript xit added", {"ext/b.test.js": "x" + "it('a', () => {});\n"}, 1),
    ("JavaScript xdescribe added", {"ext/b.test.js": "x" + "describe('a', () => {});\n"}, 1),
    ("Rust test attribute removed", {"src/lib.rs": LIB.replace("#[test]\n", "// moved\n")}, 1),
    ("cfg(test) module removed", {"src/unit.rs": "mod tests {}\n" + "x" * 80 + "\n"}, 1),
    ("file with tests deleted outside tests/", {"src/unit.rs": None}, 1),
    ("Swift test method deleted, size kept", {"app/KexatTests/ATests.swift": SWIFT_TESTS.replace("testB", "helpB")}, 1),
    ("Swift test file deleted in a Tests directory", {"app/KexatTests/ATests.swift": None}, 1),
    ("Swift helper renamed outside a Tests directory", {"app/Sources/Helper.swift": "func helper() {}\nfunc other() {}\n"}, 0),
    ("test function edited, attribute kept", {"src/unit.rs": f"{CFG_TEST}\nmod tests {{\n    {TEST_ATTR}\n    fn b() {{}}\n}}\n"}, 0),
    ("Cargo.toml change without a test switch", {"crates/x/Cargo.toml": CRATE + "edition = \"2024\"\n"}, 0),
    ("oversized code file", {"src/big.rs": b"a\n" * (CAP // 2 + 1)}, 1),
]


class GateEvidenceTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))
        cls.base = cls.repo.build(None, BASE_FILES, "base")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_cases(self):
        for name, changes, expected in CASES:
            with self.subTest(name):
                head = self.repo.build(self.base, changes)
                code, output = run_check(self.repo.root, self.base, head)
                self.assertEqual(code, expected, output)

    def test_failure_states_the_override_is_undefined(self):
        head = self.repo.build(self.base, {"tests/a.rs": None})
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)
        self.assertIn("not defined yet", output)
        self.assertIn("agent-identity", output)

    def test_hostile_name_is_escaped(self):
        head = self.repo.build(self.base, {"tests/new\nline.rs": None})
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)
        self.assertIn('"tests/new\\nline.rs"', output)

    def test_unknown_base_exits_2(self):
        code, output = run_check(self.repo.root, "0" * 40, self.base)
        self.assertEqual(code, 2, output)

    def test_leading_dash_argument_exits_2(self):
        code, output = run_check(self.repo.root, self.base, "--stat")
        self.assertEqual(code, 2, output)

    def test_wrong_argument_count_exits_2(self):
        code, output = run_check(self.repo.root)
        self.assertEqual(code, 2, output)


if __name__ == "__main__":
    unittest.main()
