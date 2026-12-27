"""Tests for lint_text.py, each case built as a commit in a temporary git repository.

The em dash and the to-do marker are built from parts, so this file passes its own lint.
"""

import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("lint_text.py")
EM = chr(0x2014)
MARK = "TO" + "DO"
CAP = 8 << 20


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

    def build(self, parent, changes, message="change"):
        """Commit the parent's tree with the changes applied and return the new commit."""
        if parent:
            self.git("read-tree", parent)
        else:
            self.git("read-tree", "--empty")
        for path, change in changes.items():
            if change is None:
                self.git("rm", "--cached", "-q", "--", path)
            elif isinstance(change, tuple) and change[0] == "gitlink":
                self.git("update-index", "--add", "--cacheinfo", f"160000,{change[1]},{path}")
            elif isinstance(change, tuple) and change[0] == "symlink":
                self.stage(path, change[1], mode="120000")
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


BASE_FILES = {
    "README.md": f"# Kexat\n\nAn old line {EM} kept.\n",
    "src/tool.py": f"x = 1\n# {MARK} an old note\n",
    "docs/notes.md": "first\nsecond\n",
}

CASES = [
    ("clean change", {"docs/notes.md": "first\nsecond\nthird\n"}, 0),
    ("em dash added to Markdown", {"docs/notes.md": f"first\nsecond {EM} more\n"}, 1),
    ("em dash in a YAML file", {"x.yml": f"a: b {EM} c\n"}, 1),
    ("old em dash kept, other line edited", {"README.md": f"# Kexat 2\n\nAn old line {EM} kept.\n"}, 0),
    ("lines reordered", {"README.md": f"An old line {EM} kept.\n\n# Kexat\n"}, 0),
    ("old em dash line duplicated", {"README.md": BASE_FILES["README.md"] + f"An old line {EM} kept.\n"}, 1),
    ("file with an em dash deleted", {"README.md": None}, 0),
    ("to-do without an issue in Python", {"src/new.py": f"# {MARK} fix this\n"}, 1),
    ("to-do with an issue number", {"src/new.py": f"# {MARK}(#12) fix this\n"}, 0),
    ("to-do with an issue link", {"src/new.py": f"# {MARK} see https://github.com/o/r/issues/3\n"}, 0),
    ("to-do in Rust", {"src/lib.rs": f"// {MARK}: later\n"}, 1),
    ("to-do in Swift", {"app/A.swift": f"// {MARK} later\n"}, 1),
    ("to-do in JavaScript", {"ext/a.js": f"// {MARK} later\n"}, 1),
    ("to-do in shell", {"tools/a.sh": f"# {MARK} later\n"}, 1),
    ("to-do in an upper-case extension", {"src/NEW.PY": f"# {MARK} later\n"}, 1),
    ("to-do in Markdown is allowed", {"docs/notes.md": f"first\nsecond\n{MARK} later\n"}, 0),
    ("lower-case and longer words are not to-do markers", {"src/new.py": "# todo later\n# " + MARK + "S list\n"}, 0),
    ("old to-do kept, line added", {"src/tool.py": f"x = 2\n# {MARK} an old note\n"}, 0),
    ("binary file with em dash bytes", {"img.bin": b"\x89PNG\0\0" + EM.encode() + b"\n"}, 0),
    ("NUL byte in a Markdown file", {"a.md": "x\0 y\n"}, 1),
    ("NUL byte cannot hide a to-do in shell", {"a.sh": "\0\n# " + MARK + " later\n"}, 1),
    ("NUL byte cannot hide an em dash in Markdown", {"b.md": "\0" + EM + "\n"}, 1),
    ("UTF-8 file without an extension is linted", {"NOTICE": f"x {EM}\n"}, 1),
    ("file with a NUL and an unknown extension is binary", {"data.bin": "\0" + EM + "\n"}, 0),
    ("invalid UTF-8 byte in a file with no extension", {"NOTES": b"\xff " + EM.encode() + b"\n"}, 1),
    ("invalid UTF-8 byte in an unknown extension", {"a.conf": b"ok\n\xc3 " + EM.encode() + b"\n"}, 1),
    ("NUL after the sniff window is still text", {"late.txt": b"a" * 9000 + b"\0\n" + EM.encode() + b"\n"}, 1),
    ("attributes cannot hide a file", {".gitattributes": "* -diff binary\n", "docs/notes.md": f"x {EM} y\n"}, 1),
    ("symlink target is not linted", {"link.md": ("symlink", f"a{EM}b")}, 0),
    ("invalid UTF-8 around an em dash", {"bad.txt": b"\xff\xfe " + EM.encode() + b"\n"}, 1),
    ("oversized text file", {"big.txt": b"a\n" * (CAP // 2 + 1)}, 1),
    ("oversized binary file", {"big.bin": b"\0" * (CAP + 1)}, 1),
    ("name with a space", {"a b.md": f"{EM}\n"}, 1),
    ("name with a newline", {"a\nb.md": f"{EM}\n"}, 1),
    ("name with a leading dash", {"-rf.md": f"{EM}\n"}, 1),
    ("name with glob characters", {"*.md": f"{EM}\n"}, 1),
    ("look-alike name", {"RЕADME.md": f"{EM}\n"}, 1),
    ("em dash only in a file name", {f"a{EM}b.md": "clean\n"}, 0),
]


def load_check_module():
    spec = importlib.util.spec_from_file_location("lint_text_under_test", CHECK)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class LintTextTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))
        cls.base = cls.repo.build(None, BASE_FILES, "base")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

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

    def test_cases(self):
        for name, changes, expected in CASES:
            with self.subTest(name):
                head = self.repo.build(self.base, changes)
                code, output = run_check(self.repo.root, self.base, head)
                self.assertEqual(code, expected, output)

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

    def test_binary_path_is_not_printed_as_a_runner_command(self):
        head = self.repo.build(self.base, {"##[add-mask]x.bin": b"\0"})
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 0, output)
        self.assertIn('skipped binary file "##\\u005badd-mask]x.bin"', output)
        self.assertNotIn("##[", output)

    def test_reports_path_and_line(self):
        head = self.repo.build(self.base, {"a\n::notice::x.md": f"ok\n{EM}\n"})
        code, output = run_check(self.repo.root, self.base, head)
        self.assertEqual(code, 1, output)
        self.assertIn('"a\\n::notice::x.md":2', output)
        self.assertNotIn("\n::notice::x.md", output)

    def test_gitmodules_cannot_hide_a_gitlink(self):
        # A gitlink holds no text to lint, so only the listing shows that it was seen.
        module = load_check_module()
        cases = self.gitlink_cases()
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(self.repo.root)
        for name, old, new in cases:
            with self.subTest(name):
                self.assertIn(GITLINK_PATH, [entry[0] for entry in module.changed_entries(old, new)])
                code, output = run_check(self.repo.root, old, new)
                self.assertEqual(code, 0, output)

    def test_unknown_base_exits_2(self):
        code, output = run_check(self.repo.root, "0" * 40, self.base)
        self.assertEqual(code, 2, output)

    def test_leading_dash_argument_exits_2(self):
        code, output = run_check(self.repo.root, "-p", self.base)
        self.assertEqual(code, 2, output)

    def test_wrong_argument_count_exits_2(self):
        code, output = run_check(self.repo.root, self.base, self.base, self.base)
        self.assertEqual(code, 2, output)


if __name__ == "__main__":
    unittest.main()
