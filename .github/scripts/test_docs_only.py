"""Tests of docs_only.py: only a change of listed documents may leave out the macOS leg."""

import os
import re
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

from docs_only import docs_only

SCRIPT = Path(__file__).with_name("docs_only.py")
REPOSITORY = SCRIPT.parents[2]
# A string in code or in a manifest that names a listed document. A path that is built at run time is not seen.
REFERENCE = re.compile(r'"[^"\n]*(?:\bdocs/[^"\n]*\.md|\.\./\.\./(?:README|CONTRIBUTING|SECURITY)\.md)')
# The root manifest can name a root document with no folder before it.
ROOT_REFERENCE = re.compile(r'"(?:\./)?(?:README|CONTRIBUTING|SECURITY)\.md"')
ENV = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")} | {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "Test Author",
    "GIT_AUTHOR_EMAIL": "author@example.invalid",
    "GIT_COMMITTER_NAME": "Test Author",
    "GIT_COMMITTER_EMAIL": "author@example.invalid",
}
START = ("docs/a.md", "docs/adr/b.md", "README.md", "CONTRIBUTING.md", "SECURITY.md", "AGENTS.md", "src/lib.rs", "docs/c.png")


class DocsOnlyTest(unittest.TestCase):
    """Run the script on small repositories."""

    def setUp(self):
        """Make a repository with one commit that holds documents and other files."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.git("init", "-q")
        for name in START:
            self.write(name, f"{name}\n")
        self.base = self.commit()

    def git(self, *args):
        """Run git in the repository and return its output."""
        return subprocess.run(["git", *args], cwd=self.root, env=ENV, check=True, capture_output=True, text=True).stdout.strip()

    def write(self, name, text):
        """Write a file of the work tree, with its folders."""
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def commit(self):
        """Commit the whole work tree and return the commit."""
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "change")
        return self.git("rev-parse", "HEAD")

    def answer(self, base, head):
        """Return what the script prints for two commits."""
        result = subprocess.run(["python3", "-I", str(SCRIPT), base, head], cwd=self.root, env=ENV, capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def assert_after(self, change, expected):
        """Apply a change on the first commit and check the answer."""
        self.git("checkout", "-q", "--detach", self.base)
        change()
        self.assertEqual(self.answer(self.base, self.commit()), f"docs_only={expected}\n")

    def test_listed_documents_alone_are_documents(self):
        """Editing, adding and removing listed documents, a rename among them included, leaves the leg out."""
        for name, change in (
            ("edit under docs", lambda: self.write("docs/a.md", "new\n")),
            ("edit of the root documents", lambda: [self.write(n, "new\n") for n in ("README.md", "CONTRIBUTING.md", "SECURITY.md")]),
            ("new nested file", lambda: self.write("docs/x/y-z_1.md", "new\n")),
            ("removal", lambda: (self.root / "docs/a.md").unlink()),
            ("rename within the list", lambda: (self.root / "docs/a.md").rename(self.root / "docs/d.md")),
        ):
            with self.subTest(name):
                self.assert_after(change, "true")

    def test_anything_else_runs_the_leg(self):
        """A path outside the list, a mixed change, a rename out of or into the list and a file that is not plain are not documents."""
        for name, change in (
            ("code", lambda: self.write("src/lib.rs", "new\n")),
            ("mixed", lambda: [self.write(n, "new\n") for n in ("docs/a.md", "src/lib.rs")]),
            ("rules file", lambda: self.write("AGENTS.md", "new\n")),
            ("readme of a package", lambda: self.write("crates/a/README.md", "new\n")),
            ("other file under docs", lambda: self.write("docs/c.png", "new\n")),
            ("similar folder", lambda: self.write("docsx/a.md", "new\n")),
            ("test vectors", lambda: self.write("Vectors/a.md", "new\n")),
            ("experiment", lambda: self.write("experiments/a/README.md", "new\n")),
            ("docs folder under another", lambda: self.write("x/docs/a.md", "new\n")),
            ("format document", lambda: self.write("docs/format/vectors.md", "new\n")),
            ("line break in a name", lambda: self.write("docs/a.md\nsrc.rs", "new\n")),
            ("name that is too long", lambda: self.write(f"docs/{'a' * 100}/{'b' * 100}.md", "new\n")),
            ("rename out of the list", lambda: (self.root / "docs/a.md").rename(self.root / "src/a.md")),
            ("rename into the list", lambda: (self.root / "src/lib.rs").rename(self.root / "docs/lib.md")),
            ("symbolic link", lambda: (self.root / "docs/link.md").symlink_to("../src/lib.rs")),
            ("executable", lambda: (self.root / "docs/a.md").chmod(0o755)),
            ("no change", lambda: None),
        ):
            with self.subTest(name):
                self.assert_after(change, "false")

    def test_names_and_modes_are_judged_as_git_prints_them(self):
        """Each side of a change must be absent or a plain file, and a name of another letter case or with other bytes is no document."""
        for old, new, path, answer in (
            (b"100644", b"100644", b"docs/a.md", True),
            (b"100755", b"100644", b"docs/a.md", False),
            (b"100755", b"000000", b"docs/a.md", False),
            (b"120000", b"100644", b"docs/a.md", False),
            (b"120000", b"000000", b"docs/a.md", False),
            (b"160000", b"000000", b"docs/a.md", False),
            (b"100644", b"100644", b"Docs/a.md", False),
            (b"100644", b"100644", b"docs/Format/vectors.md", False),
            (b"100644", b"100644", b"docs/\xff.md", False),
        ):
            with self.subTest(old=old, new=new, path=path):
                self.assertEqual(docs_only(b":" + b" ".join((old, new, b"a" * 40, b"b" * 40, b"M")) + b"\0" + path + b"\0"), answer)

    def test_a_submodule_is_never_hidden(self):
        """A submodule entry counts even where the settings of the repository tell git to overlook it."""
        self.write(".gitmodules", '[submodule "s"]\n\tpath = docs/s.md\n\turl = ./s\n\tignore = all\n')
        base = self.commit()
        self.git("update-index", "--add", "--cacheinfo", f"160000,{base},docs/s.md")
        self.write("docs/a.md", "new\n")
        self.git("add", "docs/a.md")
        self.git("commit", "-q", "-m", "change")
        self.assertEqual(self.answer(base, self.git("rev-parse", "HEAD")), "docs_only=false\n")

    def test_the_change_is_judged_from_the_merge_base(self):
        """Code that arrived on the base branch after the change left it does not count as part of the change."""
        self.write("docs/a.md", "new\n")
        head = self.commit()
        self.git("checkout", "-q", "--detach", self.base)
        self.write("src/lib.rs", "newer\n")
        self.assertEqual(self.answer(self.commit(), head), "docs_only=true\n")

    def test_the_merged_result_is_judged_too(self):
        """A document that the base moved off the list is no document once merged, and a change that conflicts with the base has no merged result."""
        self.write("docs/a.md", "new\n")
        head = self.commit()
        for name, change in (
            ("moved off the list", lambda: (self.root / "docs/a.md").rename(self.root / "src/a.txt")),
            ("conflict", lambda: self.write("docs/a.md", "other\n")),
        ):
            with self.subTest(name):
                self.git("checkout", "-q", "--detach", self.base)
                change()
                self.assertEqual(self.answer(self.commit(), head), "docs_only=false\n")

    def test_the_change_itself_is_still_judged(self):
        """Code that the base holds too is no part of the merged difference, but it stays part of the change."""
        self.write("src/lib.rs", "new\n")
        base = self.commit()
        self.git("checkout", "-q", "--detach", self.base)
        self.write("src/lib.rs", "new\n")
        self.write("docs/a.md", "new\n")
        self.assertEqual(self.answer(base, self.commit()), "docs_only=false\n")

    def test_a_diff_that_cannot_be_read_runs_the_leg(self):
        """An unknown commit or an argument that is no commit hash gives false."""
        for base, head in (("0" * 40, self.base), (self.base, "--output=x"), ("HEAD", self.base)):
            with self.subTest(base=base, head=head):
                self.assertEqual(self.answer(base, head), "docs_only=false\n")
        self.write("docs/a.md", "new\n")
        head = self.commit()
        self.assertEqual(self.answer(self.base, head), "docs_only=true\n")
        # The same change under a name that is no hash gives false.
        self.assertEqual(self.answer(self.base, "HEAD"), "docs_only=false\n")


class WorkspaceReadsNoDocumentTest(unittest.TestCase):
    """A listed document that the code of the workspace reads must leave the list in the same change."""

    def test_no_file_of_the_workspace_names_a_listed_document(self):
        """No tracked file of a member of the workspace, no Rust file or manifest outside the trees that are not part of it, and not its root manifest, names a document in a string."""
        manifest = tomllib.loads((REPOSITORY / "Cargo.toml").read_text(encoding="utf-8"))
        listed = subprocess.run(["git", "ls-files", "-z", "--", "Cargo.toml", *manifest["workspace"]["members"], ":(glob)**/*.rs", ":(glob)**/Cargo.toml"], cwd=REPOSITORY, env=ENV, check=True, capture_output=True, text=True).stdout
        # A path dependency makes a member of a package that the manifest does not list.
        names = [name for name in listed.split("\0") if name and not name.startswith(("experiments/", "fuzz/"))]
        self.assertGreater(len(names), 1)
        found = [name for name in names if REFERENCE.search((REPOSITORY / name).read_text(encoding="utf-8", errors="replace"))]
        if ROOT_REFERENCE.search((REPOSITORY / "Cargo.toml").read_text(encoding="utf-8")):
            found.append("Cargo.toml")
        self.assertEqual(found, [], "take the document off the list of docs_only.py")

    def test_the_pattern_sees_the_plain_forms(self):
        """The forms of a reference that Rust and Cargo use are found, and a readme of a package is not one."""
        for text, found in (
            ('include_str!("../../../docs/a.md")', True),
            ('concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/adr/b.md")', True),
            ('readme = "../../README.md"', True),
            ('include_str!("../../../SECURITY.md")', True),
            ('#![doc = include_str!("../README.md")]', False),
            ("// see docs/adr/b.md", False),
        ):
            with self.subTest(text):
                self.assertEqual(REFERENCE.search(text) is not None, found)
        for text, found in (('readme = "README.md"', True), ('license-file = "./SECURITY.md"', True), ('readme = "crates/a/README.md"', False)):
            with self.subTest(text):
                self.assertEqual(ROOT_REFERENCE.search(text) is not None, found)


if __name__ == "__main__":
    unittest.main()
