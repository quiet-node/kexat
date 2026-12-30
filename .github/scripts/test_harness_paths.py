"""Tests for harness_paths.py, each case built as a commit in a temporary git repository.

Files are staged straight into the index and never written to the working tree, so hostile
names (newlines, leading dashes, case variants) behave the same on every file system.
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("harness_paths.py")
ADR_0047 = "docs/adr/0047-engineering-process-and-harness.md"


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
        [sys.executable, "-I", str(CHECK), *args],
        cwd=cwd, env=ENV, capture_output=True, timeout=120,
    )
    return result.returncode, (result.stdout + result.stderr).decode("utf-8", "replace")


ROOT_CARGO = """[workspace]
members = ["crates/core"]

[workspace.lints.rust]
unsafe_code = "forbid"

[profile.release]
overflow-checks = true
"""

CRATE_CARGO = """[package]
name = "core"
version = "0.0.0"
edition = "2024"

[dependencies]

[lints.clippy]
unwrap_used = "deny"
"""

BASE_FILES = {
    "AGENTS.md": "# AGENTS\n",
    "README.md": "# Kexat\n",
    "Cargo.toml": ROOT_CARGO,
    "Cargo.lock": "version = 4\n",
    "crates/core/Cargo.toml": CRATE_CARGO,
    "crates/core/src/lib.rs": "//! Core.\n",
    ".github/workflows/harness.yml": "name: Harness\n",
    ".claude/settings.json": "{}\n",
    "deny.toml": "[bans]\n",
    "supply-chain/config.toml": "[cargo-vet]\n",
    "third_party/ALLOWLIST.md": "# Allowlist\n",
    "third_party/NOTICE.md": "# Notice\n",
    "clippy.toml": "\n",
    "scripts/check.sh": "#!/bin/sh\n",
    "docs/adr/README.md": "# ADRs\n",
    ADR_0047: "# ADR 0047\n",
    "docs/adr/0050-courier.md": "# ADR 0050\n",
    "docs/product/PRD.md": "# PRD\n",
    "docs/architecture/SYSTEM_ARCHITECTURE.md": "# SA\n",
    "docs/architecture/IMPLEMENTATION_PLAN.md": "# Plan\n",
    "docs/architecture/RISK_REGISTER.md": "# Risks\n",
    "docs/architecture/TESTING_STRATEGY.md": "# Testing\n",
    "docs/security/SECURITY_ARCHITECTURE.md": "# SEC\n",
    "docs/security/THREAT_MODEL.md": "# TM\n",
}

SRC = {"crates/core/src/lib.rs": "//! Changed.\n"}
GH = {".github/workflows/harness.yml": "name: Harness 2\n"}
CRATE_LINT = CRATE_CARGO.replace('"deny"', '"allow"')
CRATE_DEP = CRATE_CARGO.replace("[dependencies]\n", '[dependencies]\nlibc = "0.2"\n')
CRATE_LINT_AND_DEP = CRATE_DEP.replace('"deny"', '"allow"')
NEW_CRATE = CRATE_CARGO.replace('[lints.clippy]\nunwrap_used = "deny"\n', "[lints]\nworkspace = true\n")
CRATE_COMMENT = CRATE_CARGO.replace("[lints.clippy]\n", "[lints.clippy]\n# A comment.\n")
WS_LINT = ROOT_CARGO.replace('"forbid"', '"allow"')
WS_MEMBERS = ROOT_CARGO.replace('["crates/core"]', '["crates/core", "crates/x"]')
WS_PROFILE = ROOT_CARGO.replace("overflow-checks = true", "overflow-checks = false")
DOTTED_PROFILE = "profile.dev.overflow-checks = false\n\n" + ROOT_CARGO
PACKAGE_WS = '[package]\nname = "x"\nversion = "0.0.0"\n\n[workspace]\n'
PROFILE_ONE = '[package]\nname = "x"\n\n[package.metadata]\nflag = 1\n\n[profile.dev]\ndebug = 1\n'
PROFILE_TRUE = PROFILE_ONE.replace("debug = 1", "debug = true")
LOOK_ALIKE = ".gіthub/workflows/x.yml"

CASES = [
    ("harness only", GH, 0),
    ("other only", SRC, 0),
    ("no change", {}, 0),
    (".github and src", {**GH, **SRC}, 1),
    (".claude and README", {".claude/settings.json": "{\"a\": 1}\n", "README.md": "# Changed\n"}, 1),
    (".claude and .github together", {".claude/settings.json": "{\"a\": 1}\n", **GH}, 0),
    ("scripts/ and src", {"scripts/check.sh": "#!/bin/sh\nexit 0\n", **SRC}, 1),
    ("supply-chain/ and src", {"supply-chain/audits.toml": "[audits]\n", **SRC}, 1),
    ("third_party/ALLOWLIST.md and src", {"third_party/ALLOWLIST.md": "# Changed\n", **SRC}, 1),
    ("other third_party file is not harness", {"third_party/NOTICE.md": "# Changed\n", **SRC}, 0),
    ("AGENTS.md and src", {"AGENTS.md": "# Changed\n", **SRC}, 1),
    ("ADR 0047 and src", {ADR_0047: "# Changed\n", **SRC}, 1),
    ("deny.toml and src", {"deny.toml": "[bans]\nx = 1\n", **SRC}, 1),
    ("rust-toolchain.toml and src", {"rust-toolchain.toml": "[toolchain]\n", **SRC}, 1),
    ("rust-toolchain and src", {"rust-toolchain": "1.90.0\n", **SRC}, 1),
    ("clippy.toml and src", {"clippy.toml": "x = 1\n", **SRC}, 1),
    (".clippy.toml and src", {".clippy.toml": "x = 1\n", **SRC}, 1),
    (".cargo/config.toml and src", {".cargo/config.toml": "[build]\n", **SRC}, 1),
    ("regular file named .cargo and src", {".cargo": "[build]\n", **SRC}, 1),
    ("scripts.d is not harness", {"scripts.d/x": "x\n", **GH}, 1),
    ("root CODEOWNERS and src", {"CODEOWNERS": "* @owner\n", **SRC}, 1),
    ("docs/AGENTS.md is not harness", {"docs/AGENTS.md": "# Copy\n", **GH}, 1),
    (".githubx is not harness", {".githubx/file": "x\n", **GH}, 1),
    ("crate [lints] change only", {"crates/core/Cargo.toml": CRATE_LINT}, 0),
    ("crate [lints] change and src", {"crates/core/Cargo.toml": CRATE_LINT, **SRC}, 1),
    ("crate dependency change and src", {"crates/core/Cargo.toml": CRATE_DEP, **SRC}, 0),
    ("crate [lints] and dependency change together", {"crates/core/Cargo.toml": CRATE_LINT_AND_DEP}, 1),
    ("crate comment only, with src, fails closed", {"crates/core/Cargo.toml": CRATE_COMMENT, **SRC}, 1),
    ("new crate with a [lints] table is mixed", {"crates/x/Cargo.toml": CRATE_CARGO}, 1),
    ("crate Cargo.toml deleted", {"crates/core/Cargo.toml": None}, 1),
    ("[lints] removed with a dependency change", {"crates/core/Cargo.toml": CRATE_DEP.split("[lints", 1)[0]}, 1),
    ("[workspace.lints] change and src", {"Cargo.toml": WS_LINT, **SRC}, 1),
    ("workspace members change and src", {"Cargo.toml": WS_MEMBERS, **SRC}, 0),
    ("[workspace.lints] change only", {"Cargo.toml": WS_LINT}, 0),
    ("[workspace.lints] and members change together",
     {"Cargo.toml": WS_LINT.replace('["crates/core"]', '["crates/core", "crates/x"]')}, 1),
    ("new package with an empty [workspace], with src", {"x/Cargo.toml": PACKAGE_WS, **SRC}, 0),
    ("new workspace with members only, with src",
     {"x/Cargo.toml": '[workspace]\nmembers = ["crates/*"]\n', **SRC}, 0),
    ("crate gains an empty [workspace], with src", {"crates/core/Cargo.toml": CRATE_CARGO + "\n[workspace]\n", **SRC}, 0),
    ("new package with [workspace.lints], with src",
     {"x/Cargo.toml": PACKAGE_WS + '[workspace.lints.rust]\nunsafe_code = "forbid"\n', **SRC}, 1),
    ("new package with an empty [workspace.lints], with src",
     {"x/Cargo.toml": PACKAGE_WS + "[workspace.lints]\n", **SRC}, 1),
    ("new package with [workspace] and [lints], with src",
     {"x/Cargo.toml": PACKAGE_WS + '[lints.rust]\nunsafe_code = "forbid"\n', **SRC}, 1),
    ("new package with [workspace] and [profile.*], with src",
     {"x/Cargo.toml": PACKAGE_WS + "[profile.release]\ndebug = true\n", **SRC}, 1),
    ("[workspace] deleted with its lints, with src",
     {"Cargo.toml": "[profile.release]\noverflow-checks = true\n", **SRC}, 1),
    ("[profile.*] change and src", {"Cargo.toml": WS_PROFILE, **SRC}, 1),
    ("[profile.*] removed, with src",
     {"Cargo.toml": ROOT_CARGO.replace("\n[profile.release]\noverflow-checks = true\n", ""), **SRC}, 1),
    ("profile set by a dotted key, with src", {"Cargo.toml": DOTTED_PROFILE, **SRC}, 1),
    ("Cargo.toml inside .github with src", {".github/fixture/Cargo.toml": CRATE_CARGO, **SRC}, 1),
    ("Cargo.toml inside scripts alone", {"scripts/tool/Cargo.toml": CRATE_CARGO}, 0),
    ("Cargo.toml dependency change with .github", {"crates/core/Cargo.toml": CRATE_DEP, **GH}, 1),
    ("rename within .github", {".github/workflows/harness.yml": ("rename", ".github/workflows/ci.yml")}, 0),
    ("rename from src into .github", {"crates/core/src/lib.rs": ("rename", ".github/lib.rs")}, 1),
    ("deleted harness file only", {"clippy.toml": None}, 0),
    ("deleted harness file and src", {"clippy.toml": None, **SRC}, 1),
    ("symlink only", {"docs/link.md": ("symlink", "../README.md")}, 0),
    ("symlink and src", {"docs/link.md": ("symlink", "../README.md"), **SRC}, 1),
    ("src file replaced by a symlink, with another src file",
     {"crates/core/src/lib.rs": ("symlink", "other.rs"), "crates/core/src/other.rs": "//! Other.\n"}, 1),
    ("symlink .cargo into src, with src", {".cargo": ("symlink", "crates/cfg"), **SRC}, 1),
    # Allowed co-travel (i): an ADR pull request with its dependents.
    ("ADR with AGENTS.md", {"docs/adr/0050-courier.md": "# Changed\n", "AGENTS.md": "# Changed\n"}, 0),
    ("ADR with AGENTS.md and every dependent", {
        "docs/adr/0054-new.md": "# ADR 0054\n", "docs/adr/README.md": "# Changed\n", "AGENTS.md": "# Changed\n",
        "docs/product/PRD.md": "# Changed\n", "docs/architecture/SYSTEM_ARCHITECTURE.md": "# Changed\n",
        "docs/security/SECURITY_ARCHITECTURE.md": "# Changed\n", "docs/security/THREAT_MODEL.md": "# Changed\n",
        "docs/architecture/RISK_REGISTER.md": "# Changed\n",
        "docs/architecture/IMPLEMENTATION_PLAN.md": "# Changed\n"}, 0),
    ("ADR 0047 amendment with the PRD", {ADR_0047: "# Changed\n", "docs/product/PRD.md": "# Changed\n"}, 0),
    ("AGENTS.md and the PRD without an ADR", {"AGENTS.md": "# Changed\n", "docs/product/PRD.md": "# Changed\n"}, 1),
    ("ADR and AGENTS.md with a non-dependent document",
     {"docs/adr/0050-courier.md": "# Changed\n", "AGENTS.md": "# Changed\n",
      "docs/architecture/TESTING_STRATEGY.md": "# Changed\n"}, 1),
    ("ADR and AGENTS.md with README.md", {"docs/adr/0050-courier.md": "# Changed\n", "AGENTS.md": "# Changed\n",
                                          "README.md": "# Changed\n"}, 1),
    ("ADR with .github", {"docs/adr/0050-courier.md": "# Changed\n", **GH}, 1),
    ("ADR in a case-variant directory with AGENTS.md", {"docs/ADR/0050-courier.md": "# Changed\n",
                                                        "AGENTS.md": "# Changed\n"}, 1),
    # Allowed co-travel (ii): a dependency admission.
    ("deny.toml with Cargo.toml and Cargo.lock",
     {"deny.toml": "[bans]\nx = 1\n", "crates/core/Cargo.toml": CRATE_DEP, "Cargo.lock": "version = 4\n# x\n"}, 0),
    ("supply-chain with a crate Cargo.toml", {"supply-chain/audits.toml": "[audits]\n",
                                              "crates/core/Cargo.toml": CRATE_DEP}, 0),
    ("ALLOWLIST.md with Cargo.lock", {"third_party/ALLOWLIST.md": "# Changed\n", "Cargo.lock": "# x\n"}, 0),
    ("allowlist with a Cargo.toml [lints] change",
     {"deny.toml": "[bans]\nx = 1\n", "crates/core/Cargo.toml": CRATE_LINT_AND_DEP}, 1),
    ("symlink under supply-chain with Cargo.lock",
     {"supply-chain/link.toml": ("symlink", "../deny.toml"), "Cargo.lock": "# x\n"}, 1),
    ("ADR with a symlinked AGENTS.md", {"docs/adr/0050-courier.md": "# Changed\n", "AGENTS.md": ("symlink", "README.md")}, 1),
    ("allowlist with src",{"deny.toml": "[bans]\nx = 1\n", **SRC}, 1),
    ("allowlist and Cargo.lock with .github", {"deny.toml": "[bans]\nx = 1\n", "Cargo.lock": "# x\n", **GH}, 1),
    ("allowlist with an ADR", {"deny.toml": "[bans]\nx = 1\n", "docs/adr/0054-new.md": "# ADR 0054\n"}, 1),
    ("Cargo.lock and src without harness", {"Cargo.lock": "# x\n", **SRC}, 0),
    # Hostile names.
    ("harness name with a space, with src", {".github/a b.yml": "x\n", **SRC}, 1),
    ("harness name with a newline, with src", {".github/a\nb.yml": "x\n", **SRC}, 1),
    ("leading-dash name with .github", {"-rf": "x\n", **GH}, 1),
    ("leading-dash name alone", {"-rf": "x\n", "--help": "x\n"}, 0),
    ("look-alike .github with the real one", {LOOK_ALIKE: "x\n", **GH}, 1),
    ("look-alike .github alone", {LOOK_ALIKE: "x\n"}, 0),
    ("zero-width AGENTS.md with .github", {"AGENTS.md​": "x\n", **GH}, 1),
    ("glob characters in a harness name, with src", {".github/*": "x\n", **SRC}, 1),
]

CASE_VARIANTS = [
    "agents.md",
    ".GitHub/workflows/x.yml",
    ".Claude/settings.json",
    "Scripts/x.sh",
    "SUPPLY-CHAIN/x.toml",
    "DENY.toml",
    "Third_Party/allowlist.md",
    "crates/core/cargo.toml",
    "CARGO.TOML",
    "docs/ADR/0047-engineering-process-and-harness.md",
]


# A new crate takes on the lint levels of the workspace only in this one form (ADR 0047, amendment of 2026-12-30).
NOT_ONLY_THE_WORKSPACE_LINTS = {
    "no lint line but levels": CRATE_CARGO,
    "a level beside the line": NEW_CRATE + 'rust.unsafe_code = "allow"\n',
    "a second lint table": NEW_CRATE + "[lints.clippy]\nunwrap_used = \"allow\"\n",
    "false": NEW_CRATE.replace("true", "false"),
    "a number": NEW_CRATE.replace("true", "1"),
    "a string": NEW_CRATE.replace("true", '"true"'),
    "a dotted key": NEW_CRATE.replace("[lints]\nworkspace = true\n", "").replace(
        "[package]", "lints.workspace = true\n[package]"),
    "an inline table": NEW_CRATE.replace("[lints]\nworkspace = true\n", "").replace(
        "[package]", "lints = { workspace = true }\n[package]"),
    "an indented header": NEW_CRATE.replace("[lints]", " [lints]"),
    "spaces in the header": NEW_CRATE.replace("[lints]", "[ lints ]"),
    "a quoted header": NEW_CRATE.replace("[lints]", '["lints"]'),
    "an indented line": NEW_CRATE.replace("workspace = true", " workspace = true"),
    "no spaces in the line": NEW_CRATE.replace("workspace = true", "workspace=true"),
    "a space after the line": NEW_CRATE.replace("workspace = true", "workspace = true "),
    "an empty line between the two": NEW_CRATE.replace("[lints]\n", "[lints]\n\n"),
    "Windows line ends": NEW_CRATE.replace("\n", "\r\n"),
    "a quoted key": NEW_CRATE.replace("workspace = true", '"workspace" = true'),
    "a comment on the line": NEW_CRATE.replace("true", "true # levels"),
    "the line only in a text": NEW_CRATE.replace("[lints]\nworkspace = true\n", "").replace(
        "[package]", "lints.workspace = true\n[package]\ndescription = \"\"\"\n[lints]\nworkspace = true\n\"\"\""),
    "a profile": NEW_CRATE + "[profile.release]\noverflow-checks = false\n",
    "an empty profile": NEW_CRATE + "[profile]\n",
    "a workspace of its own": NEW_CRATE + "[workspace]\n",
    "a workspace with levels": NEW_CRATE + '[workspace.lints.rust]\nunsafe_code = "allow"\n',
    "no package": "\n[lints]\nworkspace = true\n",
}


class HarnessPathsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))
        cls.base = cls.repo.build(None, BASE_FILES, "base")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def check(self, changes, base=None):
        head = self.repo.build(self.base, changes)
        return run_check(self.repo.root, base or self.base, head)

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
                code, output = self.check(changes)
                self.assertEqual(code, expected, output)

    def test_new_crate_with_the_workspace_lints_passes(self):
        members = ROOT_CARGO.replace('["crates/core"]', '["crates/core", "crates/x"]')
        crate = {"crates/x/Cargo.toml": NEW_CRATE, "crates/x/src/lib.rs": "//! X.\n"}
        code, output = self.check({"Cargo.toml": members, "Cargo.lock": "version = 4\n# x\n", **crate})
        self.assertEqual(code, 0, output)
        self.assertIn('other:   "crates/x/Cargo.toml" (new package that takes on the workspace lints)', output)
        self.assertNotIn("harness: ", output)

    def test_new_crate_with_any_other_setting_is_harness(self):
        for name, manifest in NOT_ONLY_THE_WORKSPACE_LINTS.items():
            with self.subTest(name):
                code, output = self.check({"crates/x/Cargo.toml": manifest, **SRC})
                self.assertEqual(code, 1, output)
                self.assertIn('harness: "crates/x/Cargo.toml"', output)

    def test_new_crate_with_the_lint_lines_in_any_place_passes(self):
        table = "[lints]\nworkspace = true\n"
        for name, manifest in {
            "no line end after the last line": NEW_CRATE.rstrip("\n"),
            "at the start": table + NEW_CRATE.replace(table, ""),
            "after the same lines in a text": NEW_CRATE.replace(
                "[dependencies]", 'description = """\n' + table + '"""\n[dependencies]'),
            "before the same lines in a text": NEW_CRATE + '[package.metadata]\nx = """\n' + table + '"""\n',
        }.items():
            with self.subTest(name):
                code, output = self.check({"crates/x/Cargo.toml": manifest, **SRC})
                self.assertEqual(code, 0, output)

    def test_new_crate_beside_a_deleted_manifest_is_harness(self):
        """Git records no rename, so a manifest that goes away can be the old name of the new one."""
        plain = NEW_CRATE.replace("[lints]\nworkspace = true\n", "")
        base = self.repo.build(self.base, {"crates/x/Cargo.toml": plain})
        head = self.repo.build(base, {"crates/x/Cargo.toml": None, "crates/y/Cargo.toml": NEW_CRATE, **SRC})
        code, output = run_check(self.repo.root, base, head)
        self.assertEqual(code, 1, output)

    def test_new_manifest_that_is_a_symbolic_link_is_harness(self):
        for target in ("../core/Cargo.toml", NEW_CRATE):
            with self.subTest(target):
                code, output = self.check({"crates/x/Cargo.toml": ("symlink", target), **SRC})
                self.assertEqual(code, 1, output)

    def test_new_crate_inside_a_harness_directory_is_harness(self):
        code, output = self.check({".github/x/Cargo.toml": NEW_CRATE, **SRC})
        self.assertEqual(code, 1, output)

    def test_new_crate_does_not_travel_with_another_harness_path(self):
        for path in ("clippy.toml", "deny.toml", ".github/workflows/harness.yml"):
            with self.subTest(path):
                code, output = self.check({"crates/x/Cargo.toml": NEW_CRATE, path: "x = 1\n"})
                self.assertEqual(code, 1, output)

    def test_workspace_lints_in_a_manifest_that_is_not_new_are_harness(self):
        """A rename also deletes the old manifest, and with it a lint table."""
        base = self.repo.build(self.base, {"crates/x/Cargo.toml": NEW_CRATE})
        without = NEW_CRATE.replace("[lints]\nworkspace = true\n", "")
        cases = {
            "added to a crate": (self.base, {"crates/core/Cargo.toml": NEW_CRATE}),
            "taken out": (base, {"crates/x/Cargo.toml": without}),
            "renamed": (base, {"crates/x/Cargo.toml": ("rename", "crates/y/Cargo.toml")}),
            "deleted": (base, {"crates/x/Cargo.toml": None}),
        }
        for name, (parent, changes) in cases.items():
            with self.subTest(name):
                code, output = run_check(self.repo.root, parent, self.repo.build(parent, {**changes, **SRC}))
                self.assertEqual(code, 1, output)

    def test_new_root_manifest_with_the_workspace_lints_is_harness(self):
        base = self.repo.build(self.base, {"Cargo.toml": None})
        code, output = run_check(self.repo.root, base, self.repo.build(base, {"Cargo.toml": NEW_CRATE, **SRC}))
        self.assertEqual(code, 1, output)

    def test_case_variants_are_harness(self):
        for path in CASE_VARIANTS:
            with self.subTest(path):
                code, output = self.check({path: "x = 1\n", **SRC})
                self.assertEqual(code, 1, output)
                self.assertIn("harness: " + json.dumps(path), output)

    def test_look_alike_is_listed_as_other(self):
        code, output = self.check({LOOK_ALIKE: "x\n", **GH})
        self.assertEqual(code, 1, output)
        self.assertIn("other:   " + json.dumps(LOOK_ALIKE), output)

    def test_newline_name_cannot_forge_a_log_line(self):
        code, output = self.check({".github/a\n::notice::forged": "x\n", **SRC})
        self.assertEqual(code, 1, output)
        self.assertNotIn("\n::notice::forged", output)

    def test_path_is_not_printed_as_a_runner_command(self):
        name = "##[add-mask]x\n::add-mask::x"
        code, output = self.check({".github/" + name: "x\n", "src/" + name: "x\n"})
        self.assertEqual(code, 1, output)
        self.assertIn('harness: ".github/##\\u005badd-mask]x\\n::add-mask::x"', output)
        self.assertIn('other:   "src/##\\u005badd-mask]x\\n::add-mask::x"', output)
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

    def test_harness_only_after_base_moved_on(self):
        moved = self.repo.build(self.base, SRC, "main moves on")
        head = self.repo.build(self.base, GH)
        code, output = run_check(self.repo.root, moved, head)
        self.assertEqual(code, 0, output)

    def test_gitmodules_cannot_hide_a_gitlink(self):
        for name, old, new in self.gitlink_cases():
            with self.subTest(name):
                head = self.repo.build(new, SRC)
                code, output = run_check(self.repo.root, old, head)
                self.assertEqual(code, 1, output)
                self.assertIn("harness: " + json.dumps(GITLINK_PATH), output)

    def test_unknown_base_exits_2(self):
        head = self.repo.build(self.base, GH)
        code, output = run_check(self.repo.root, "0" * 40, head)
        self.assertEqual(code, 2, output)

    def test_leading_dash_argument_exits_2(self):
        head = self.repo.build(self.base, GH)
        code, output = run_check(self.repo.root, "--output=x", head)
        self.assertEqual(code, 2, output)

    def test_wrong_argument_count_exits_2(self):
        code, output = run_check(self.repo.root, self.base)
        self.assertEqual(code, 2, output)

    def test_invalid_toml_exits_2(self):
        code, output = self.check({"crates/core/Cargo.toml": "[[[\n", **SRC})
        self.assertEqual(code, 2, output)

    def test_workspace_that_is_not_a_table_exits_2(self):
        lints = '{rust = {unsafe_code = "allow"}}'
        for value in (f'[[], [], [], "2", {{}}, {{}}, {{}}, {lints}]', f"[{{lints = {lints}}}]", "1"):
            with self.subTest(value):
                manifest = f"workspace = {value}\n" + CRATE_CARGO
                code, output = self.check({"crates/core/Cargo.toml": manifest, **SRC})
                self.assertEqual(code, 2, output)

    def test_values_of_different_types_differ(self):
        base = self.repo.build(self.base, {"x/Cargo.toml": PROFILE_ONE})
        for name, manifest in (
            ("profile value, with an added [workspace]", PROFILE_TRUE + "\n[workspace]\n"),
            ("package value, with an added lint", PROFILE_ONE.replace("flag = 1", "flag = true") + "\n[lints.rust]\n"),
        ):
            with self.subTest(name):
                head = self.repo.build(base, {"x/Cargo.toml": manifest})
                code, output = run_check(self.repo.root, base, head)
                self.assertEqual(code, 1, output)

    def test_date_and_look_alike_string_differ(self):
        for table in ("profile.dev", "lints.rust"):
            for date, text in (
                ("1979-05-27", "datetime.date(1979, 5, 27)"),
                ("07:32:00", "datetime.time(7, 32)"),
                ("1979-05-27T07:32:00", "datetime.datetime(1979, 5, 27, 7, 32)"),
            ):
                with self.subTest(table=table, date=date):
                    manifest = f"[{table}]\nk = %s\n"
                    base = self.repo.build(self.base, {"x/Cargo.toml": manifest % date})
                    changed = manifest % json.dumps(text) + "\n[dependencies]\n"
                    head = self.repo.build(base, {"x/Cargo.toml": changed})
                    code, output = run_check(self.repo.root, base, head)
                    self.assertEqual(code, 1, output)

    def test_values_too_large_to_compare_exit_2(self):
        nested = "1"
        for _ in range(120):
            nested = "{" + ".".join(["a"] * 990) + "=" + nested + "}"
        for name, value in (
            ("deep nesting", nested),
            ("long hexadecimal number", "0x" + "f" * 5000),
            ("long decimal number", "9" * 5000),
        ):
            with self.subTest(name):
                manifest = CRATE_CARGO + f"\n[package.metadata]\nv = {value}\n"
                code, output = self.check({"crates/core/Cargo.toml": manifest, **SRC})
                self.assertEqual(code, 2, output)

    def test_non_utf8_manifest_exits_2(self):
        code, output = self.check({"crates/core/Cargo.toml": b"name = \"\xff\"\n", **SRC})
        self.assertEqual(code, 2, output)

    def test_oversized_manifest_exits_2(self):
        big = CRATE_CARGO + "# " + "x" * (1 << 20) + "\n"
        code, output = self.check({"crates/core/Cargo.toml": big, **SRC})
        self.assertEqual(code, 2, output)

    def test_unrelated_history_exits_2(self):
        orphan = self.repo.build(None, {"README.md": "# Other\n"})
        code, output = run_check(self.repo.root, self.base, orphan)
        self.assertEqual(code, 2, output)


if __name__ == "__main__":
    unittest.main()
