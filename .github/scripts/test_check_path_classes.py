"""Tests for check_path_classes.py.

Run from the repository root:

    python3 -m unittest discover -s .github/scripts -p 'test_*.py'
"""

import io
import os
import sys
import tempfile
import tomllib
import unittest
import subprocess
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_path_classes as cpc  # noqa: E402

REPO = Path(__file__).resolve().parents[2]

M = True  # maintainer approval required
N = False  # no maintainer approval

# Fixed examples from the plan layout (IMPLEMENTATION_PLAN section 3), ADR 0047
# item 2 and AGENTS.md sections 8 and 12. Each row: path, class, approval.
EXPECTED = [
    # Derived S3 items (AGENTS.md section 8, ADR 0047 item 2).
    ("crates/kexat-crypto/src/hkdf.rs", 3, M),  # key hierarchy, wraps
    ("crates/kexat-statement/src/encode.rs", 3, M),  # approval statement
    ("app/DeviceKeysSecureEnclave/SecureEnclaveKeys.swift", 3, M),  # Touch ID binding
    ("crates/kexat-backup/src/manifest.rs", 3, M),  # backup and recovery
    ("crates/kexat-egress/src/inject.rs", 3, M),  # egress and header injection
    ("crates/kexat-courier/src/main.rs", 3, M),  # egress
    ("crates/kexat-policy/src/cutoff.rs", 3, M),  # cut-off counter, write limits
    ("Packaging/scripts/postinstall", 3, M),  # update and install path
    ("Packaging/plists/kexatd.plist", 3, M),
    ("scripts/sign", 3, M),  # signing
    ("scripts/sign-manifest", 3, M),
    ("crates/kexat-ipc-server/src/admission.rs", 3, M),  # peer admission
    ("crates/kexat-sys/src/audit_token.rs", 3, M),
    ("app/Kexat/Kexat.entitlements", 3, M),  # entitlements
    ("Packaging/entitlements/kexatd.entitlements", 3, M),
    ("spikes/f1-sp-16/peer.entitlements", 3, M),  # entitlements anywhere
    ("experiments/F1-SP-16/peer.entitlements", 3, M),
    ("crates/kexat-wire/fixtures/test.entitlements", 3, M),
    ("crates/kexat-log/fixtures/test.entitlements", 3, M),  # raised inside an S2 crate
    ("app/Kexat.xcodeproj/project.pbxproj", 3, M),  # code-signing settings
    ("experiments/F1-SP-16/Peer.xcodeproj/project.pbxproj", 3, M),  # code-signing settings anywhere
    ("experiments/F1-SP-16/Signing.xcconfig", 3, M),  # code-signing settings anywhere
    ("extension/manifest.json", 3, M),  # extension manifest
    ("Vectors/statement/format1.json", 3, M),
    (".github/workflows/ci.yml", 3, M),
    # Docs.
    ("docs/research/TECHNICAL_RESEARCH.md", 0, N),
    ("docs/adr/0001-example.md", 3, M),
    ("docs/product/PRD.md", 0, M),
    ("docs/architecture/SYSTEM_ARCHITECTURE.md", 3, M),  # key hierarchy, backup format, audit log chain
    ("docs/architecture/IMPLEMENTATION_PLAN.md", 0, M),
    ("docs/security/SECURITY_ARCHITECTURE.md", 3, M),  # cryptographic design
    ("docs/security/THREAT_MODEL.md", 0, M),
    ("docs/spikes/f1-sp-1.md", 0, M),
    ("docs/format/labels.md", 3, M),
    ("docs/runbooks/release.md", 3, M),
    ("docs/new-area/x.md", 3, M),  # unlisted docs directory fails closed
    ("README.md", 0, N),
    ("LICENSE", 0, N),
    # Harness paths (AGENTS.md section 12).
    ("AGENTS.md", 2, M),
    (".github/CODEOWNERS", 2, M),
    (".github/path-classes.txt", 2, M),
    (".github/review-allowlist.txt", 2, M),
    (".github/scripts/check_path_classes.py", 2, M),
    (".claude/settings.json", 2, M),
    (".cargo/config.toml", 2, M),
    ("deny.toml", 2, M),
    ("supply-chain/audits.toml", 2, M),
    ("third_party/ALLOWLIST.md", 2, M),
    ("rust-toolchain.toml", 2, M),
    ("clippy.toml", 2, M),
    ("Cargo.toml", 2, M),
    ("crates/kexat-wire/Cargo.toml", 3, M),  # [lints] and [profile.*] tables
    ("crates/kexat-log/Cargo.toml", 2, M),  # the same tables in an S2 crate
    ("crates/kexat-crypto/Cargo.toml", 3, M),
    ("docs/adr/0047-engineering-process-and-harness.md", 3, M),
    # Pure-logic crates and other code.
    ("crates/kexat-wire/src/reader.rs", 3, M),
    ("crates/kexat-log/src/reader.rs", 2, N),
    ("crates/kexat-parsers/src/restore.rs", 3, M),  # backup and recovery parsers
    ("crates/kexat-mcp/src/server.rs", 2, N),
    ("crates/kexat-ipc/src/frames.rs", 2, N),
    ("crates/kexat-types/src/limits.rs", 3, M),
    ("crates/kexat-store/src/schema.rs", 3, M),  # keys SQLCipher, holds the slot D wrap
    ("crates/kexat-log/src/chain.rs", 2, N),
    ("extension/content/fill.js", 2, N),
    ("fuzz/corpus/helper_frame/0001", 2, N),
    ("fuzz/fuzz_targets/helper_frame.rs", 2, N),
    ("tests/t2/install.rs", 2, N),
    ("Fixtures/compat/v1/vault.db", 2, N),
    ("spikes/f1-sp-1/main.swift", 2, N),
    # Spike code and reports (ADR 0047, amendment of 2026-12-14).
    ("experiments/F1-SP-14/README.md", 2, M),
    ("experiments/F1-SP-14/main.swift", 2, M),
    ("experiments/CLEANUP.md", 2, M),
    ("experiments/verify-clean.sh", 2, M),
    ("experiments/TEMPLATE.md", 2, M),
    # Spike folders raised to S3 (ADR 0047, AGENTS.md section 8).
    ("experiments/F2-S-5/README.md", 3, M),
    ("experiments/F5-SP-6/README.md", 3, M),
    ("experiments/F5-SP-1/README.md", 3, M),
    ("experiments/QA-S-1/README.md", 3, M),
    ("experiments/SA-S-12/bins/courier/src/main.rs", 3, M),
    ("experiments/F2-S-6/crates/exchange/src/lib.rs", 3, M),
    ("vendor/zeroize/src/lib.rs", 2, M),
    ("third_party/age/cmd/age/age.go", 2, M),
    # Reading records that may touch cryptography (ADR 0047).
    ("third_party/build-helpers/cc-1.15.0.md", 3, M),
    ("third_party/crypto-crates/AUDIT.md", 3, M),
    ("third_party/sqlcipher/AUDIT.md", 3, M),
    ("Cargo.lock", 2, N),
    (".gitignore", 1, N),
    # Unmatched paths fail closed to S3 with maintainer approval.
    ("newdir/file.txt", 3, M),
    ("crates/kexat-new/src/lib.rs", 3, M),
    ("crates/kexat-new/Cargo.toml", 3, M),
    ("packaging/scripts/postinstall", 3, M),  # paths are case sensitive
    ("Fixtures/other/x", 3, M),
    (".gitattributes", 3, M),
]


def table(*lines):
    return cpc.parse_table("\n".join(lines) + "\n")


def codeowners(*lines):
    return cpc.parse_codeowners("\n".join(lines) + "\n")


class RepositoryFiles(unittest.TestCase):
    """The committed table, CODEOWNERS and allowlist."""

    @classmethod
    def setUpClass(cls):
        cls.rules = cpc.parse_table(cpc.read_capped(REPO / cpc.TABLE_PATH))
        cls.owners = cpc.parse_codeowners(cpc.read_capped(REPO / cpc.CODEOWNERS_PATH))

    def test_validate_is_clean(self):
        self.assertEqual(cpc.validate(REPO), [])

    def test_expected_classes(self):
        self.assertGreaterEqual(len(EXPECTED), 25)
        for path, cls, approval in EXPECTED:
            with self.subTest(path=path):
                self.assertEqual(cpc.classify(self.rules, path), (cls, approval))

    def test_codeowners_matches_expected_approval(self):
        for path, _, approval in EXPECTED:
            with self.subTest(path=path):
                self.assertEqual(cpc.owned(self.owners, cpc.split_path(path)), approval)

    def test_floor_holds(self):
        self.assertEqual(cpc.check_floor(self.rules), [])

    def test_every_listed_reviewer_is_a_keel_owner(self):
        """Keel runs rounds only for its owners, so another login on the list could never post one that counts."""
        reviewers = cpc.parse_allowlist(cpc.read_capped(REPO / cpc.ALLOWLIST_PATH))
        owners = tomllib.loads((REPO / ".claude/keel.toml").read_text(encoding="utf-8"))["project"]["owners"]
        self.assertTrue(reviewers)
        self.assertLessEqual(set(reviewers), set(owners))

    def test_cli_validate_exits_zero(self):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            self.assertEqual(cpc.main(["--root", str(REPO)]), 0)
        self.assertEqual(err.getvalue(), "")


class TableGrammar(unittest.TestCase):
    MALFORMED = [
        "S0 /docs/",  # missing field
        "S0 - /docs/ extra",  # extra field
        "S4 - /docs/",
        "s0 - /docs/",
        "S0 yes /docs/",
        "S3 - /Packaging/",  # S3 always needs maintainer approval
        "S0 - *",
        "S0 - **",
        "S0 - /docs/**",
        "S0 - **/docs",
        "S0 - !/docs/",
        "S0 - /doc[sx]/",
        "S0 - \\#docs",
        "S0 - /",
        "S0 - //",
        "S0 - docs/x",  # unanchored names hold no slash
        "S0 - docs/",
        "S0 - /a//b",
        "S0 - /a/../b",
        "S0 - /./a",
        "S0 - /a/b?",
        "S0 - *.",
        "S0 - *foo",
        "S0 - foo*",
        "S0 - *.a*b",
        "S0 - /docs/ # trailing comment",
        "S0\t-\t/docs/",
        " S0 - /docs/",
        "S0 - /docs/ ",
        "S0  - /docs/",
        "$(touch pwned) - /docs/",
    ]

    def test_malformed_lines_fail(self):
        for line in self.MALFORMED:
            with self.subTest(line=line):
                with self.assertRaises(cpc.CheckError):
                    cpc.parse_table(line + "\n")

    def test_error_names_line_number(self):
        with self.assertRaisesRegex(cpc.CheckError, "line 3"):
            cpc.parse_table("# c\n\nS9 - /x/\n")

    def test_duplicate_and_overlapping_patterns_fail(self):
        for lines in (("S0 - /a/", "S1 - /a/"), ("S0 - /a/b", "S0 - /a/b/"), ("S2 - *.x", "S3 maintainer *.x")):
            with self.subTest(lines=lines):
                with self.assertRaises(cpc.CheckError):
                    table(*lines)

    def test_comments_and_blank_lines(self):
        rules = table("# header", "", "S1 - /a/", "#", "S2 maintainer Cargo.toml")
        self.assertEqual([r.pattern.text for r in rules], ["/a/", "Cargo.toml"])

    def test_empty_table_is_rejected(self):
        with self.assertRaises(cpc.CheckError):
            cpc.parse_table("# nothing\n")


class Classification(unittest.TestCase):
    def test_unmatched_path_is_s3_with_approval(self):
        rules = table("S0 - /docs/")
        self.assertEqual(cpc.classify(rules, "src/main.rs"), (3, True))
        self.assertEqual(cpc.classify(rules, "docs"), (3, True))  # a file, not the directory

    def test_highest_class_wins_regardless_of_order(self):
        for lines in (("S3 maintainer /a/", "S0 - /a/b/"), ("S0 - /a/b/", "S3 maintainer /a/")):
            with self.subTest(lines=lines):
                self.assertEqual(cpc.classify(table(*lines), "a/b/c"), (3, True))

    def test_approval_is_union(self):
        rules = table("S2 - /a/", "S0 maintainer /a/b/")
        self.assertEqual(cpc.classify(rules, "a/b/c"), (2, True))
        self.assertEqual(cpc.classify(rules, "a/c"), (2, False))

    def test_unanchored_pattern_only_raises(self):
        rules = table("S0 - /a/", "S1 - Cargo.toml", "S3 maintainer *.entitlements")
        self.assertEqual(cpc.classify(rules, "a/Cargo.toml"), (1, False))
        self.assertEqual(cpc.classify(rules, "b/Cargo.toml"), (3, True))
        self.assertEqual(cpc.classify(rules, "a/x/y.entitlements"), (3, True))
        self.assertEqual(cpc.classify(rules, "a/.entitlements"), (3, True))
        self.assertEqual(cpc.classify(rules, "a/Cargo.toml/z"), (1, False))  # gitignore: a name also matches a directory

    def test_anchored_file_pattern_also_matches_directory(self):
        rules = table("S0 - /docs/", "S3 maintainer /docs/x")
        self.assertEqual(cpc.classify(rules, "docs/x"), (3, True))
        self.assertEqual(cpc.classify(rules, "docs/x/y"), (3, True))
        self.assertEqual(cpc.classify(rules, "docs/xy"), (0, False))

    def test_case_sensitive(self):
        rules = table("S0 - /Vectors/")
        self.assertEqual(cpc.classify(rules, "vectors/a"), (3, True))

    def test_invalid_paths_fail(self):
        rules = table("S0 - /docs/")
        for path in ("", "/docs/a", "docs/a/", "docs//a", "docs/../x", "./docs/a", "docs/\0"):
            with self.subTest(path=path):
                with self.assertRaises(cpc.CheckError):
                    cpc.classify(rules, path)


class Unreachable(unittest.TestCase):
    def test_nested_pattern_that_never_decides_fails(self):
        for lines in (
            ("S2 - /a/", "S2 - /a/b/"),
            ("S2 maintainer /a/", "S1 - /a/b/"),
            ("S3 maintainer /a/", "S0 - /a/b/"),
            ("S3 maintainer /a/", "S3 maintainer *.x"),
            ("S2 maintainer /a/", "S2 maintainer /a/b"),
        ):
            with self.subTest(lines=lines):
                errors = cpc.check_table(table(*lines))
                self.assertEqual(len(errors), 1)
                self.assertIn("line 2", errors[0])

    def test_patterns_that_decide_pass(self):
        rules = table("S2 - /a/", "S3 maintainer /a/b/", "S2 maintainer /a/c", "S3 maintainer *.x", "S0 - /d/")
        self.assertEqual(cpc.check_table(rules), [])

    def test_unanchored_pattern_reachable_through_raise(self):
        self.assertEqual(cpc.check_table(table("S0 - /a/", "S2 maintainer Cargo.toml")), [])

    def test_anchored_rule_that_lifts_the_default_is_reachable(self):
        # Without /Cargo.toml the root manifest has no anchored match and falls to S3.
        rules = table("S0 - /a/", "S2 maintainer /Cargo.toml", "S2 maintainer Cargo.toml")
        self.assertEqual(cpc.check_table(rules), [])
        self.assertEqual(cpc.classify(rules, "Cargo.toml"), (2, True))

    def test_explicit_s3_line_is_reachable(self):
        self.assertEqual(cpc.check_table(table("S0 - /a/", "S3 maintainer /b/")), [])


class Floor(unittest.TestCase):
    def test_lowering_a_floor_path_fails(self):
        text = cpc.read_capped(REPO / cpc.TABLE_PATH)
        for old, new in (
            ("S3 maintainer /Packaging/", "S2 maintainer /Packaging/"),
            ("S3 maintainer /crates/kexat-wire/", "S3 maintainer /crates/kexat-wire/\nS1 - /crates/"),
            ("S3 maintainer /crates/kexat-wire/", "S2 - /crates/kexat-wire/"),
            ("S3 maintainer /docs/adr/", "S2 maintainer /docs/adr/"),
            ("S3 maintainer /docs/adr/", "S0 maintainer /docs/adr/"),
            ("S3 maintainer *.entitlements", "S2 maintainer *.entitlements"),
            ("S3 maintainer /extension/manifest.json", "S2 maintainer /extension/manifest.json"),
            ("S3 maintainer /crates/kexat-store/", "S2 - /crates/kexat-store/"),
            ("S3 maintainer /crates/kexat-types/", "S2 - /crates/kexat-types/"),
            ("S3 maintainer /crates/kexat-parsers/", "S2 - /crates/kexat-parsers/"),
            ("S3 maintainer /crates/kexat-ssh-rules/", "S2 - /crates/kexat-ssh-rules/"),
            ("S3 maintainer /crates/kexat-import/", "S2 - /crates/kexat-import/"),
            ("S3 maintainer /crates/kexat-bridge/", "S2 - /crates/kexat-bridge/"),
            ("S3 maintainer /crates/kexat-ipc-client/", "S2 - /crates/kexat-ipc-client/"),
            ("S3 maintainer /docs/architecture/SYSTEM_ARCHITECTURE.md", "S2 maintainer /docs/architecture/SYSTEM_ARCHITECTURE.md"),
            ("S3 maintainer /docs/security/SECURITY_ARCHITECTURE.md", "S2 maintainer /docs/security/SECURITY_ARCHITECTURE.md"),
            ("S0 maintainer /docs/architecture/", "S0 - /docs/architecture/"),
            ("S0 maintainer /docs/security/", "S0 - /docs/security/"),
            ("S3 maintainer /docs/format/", "S0 maintainer /docs/format/"),
            ("S3 maintainer /docs/runbooks/", "S0 maintainer /docs/runbooks/"),
        ):
            with self.subTest(old=old):
                self.assertIn(old, text)
                errors = cpc.check_floor(cpc.parse_table(text.replace(old, new)))
                self.assertTrue(errors)

    def test_the_floor_and_the_table_state_the_same(self):
        # Folder floors, name floors and single-file rules are matched both ways:
        # a lowered floor, a lowered rule and a rule or entry without its
        # counterpart fail here. The other FLOOR rows are sample paths, held to
        # the class the table gives them.
        rules = cpc.parse_table(cpc.read_capped(REPO / cpc.TABLE_PATH))
        classed = {"folder": {}, "name": {}, "file": {}}
        paths = {path: (cls, approval) for path, cls, approval in cpc.FLOOR}
        for rule in rules:
            pattern = rule.pattern
            kind = "name" if pattern.kind != "anchored" else "folder" if pattern.is_dir else "file"
            key = pattern.text if kind == "name" else "/".join(pattern.segments)
            if rule.cls or rule.approval:
                classed[kind][key] = (rule.cls, rule.approval)
        self.assertEqual({k: (cls, approval) for k, cls, approval in cpc.FOLDER_FLOOR}, classed["folder"])
        self.assertEqual({k: (cls, approval) for k, cls, approval in cpc.NAME_FLOOR}, classed["name"])
        self.assertEqual({path: paths.get(path) for path in classed["file"]}, classed["file"])
        self.assertEqual({path: cpc.classify(rules, path) for path in paths}, paths)
        # A rule that is S0 with no approval has no floor, and it lowers a path
        # that is S3 by default, so only these may exist.
        unheld = {"/LICENSE", "/README.md", "/SECURITY.md", "/CONTRIBUTING.md", "/docs/research/"}
        self.assertEqual({r.pattern.text for r in rules if not r.cls and not r.approval} - unheld, set())

    def test_a_weaker_class_or_approval_is_reported(self):
        # Two entries or more in every list, so a loop that skips one is seen.
        # Each key is the entry that the rule of its value holds.
        held = {
            "c": "S3 maintainer /c/",
            "a": "S2 maintainer /a/s/",
            "z": "S3 maintainer *.z",
            "x": "S2 maintainer *.x",
            "n": "S2 maintainer Z.toml",
            "d": "S1 - /d",
            "w": "S2 - /w/",
            "p": "S0 maintainer /p/",
        }
        # Stronger rules elsewhere, which must not stand in for the held ones.
        others = ["S3 maintainer /b/", "S3 maintainer /a/t/", "S3 maintainer *.y"]
        floors = {
            "FLOOR": (("c/f.z", 3, True), ("a/s/f.x", 2, True), ("d", 1, False)),
            "FOLDER_FLOOR": (("c", 3, True), ("a/s", 2, True), ("w", 2, False), ("p", 0, True)),
            "NAME_FLOOR": (("*.z", 3, True), ("*.x", 2, True), ("Z.toml", 2, True)),
        }
        low = ["a/s/f.x", "folder a/s/", "name *.x", "name Z.toml"]
        with mock.patch.multiple(cpc, **floors):
            self.assertEqual(cpc.check_floor(table(*held.values(), *others)), [])
            for changed, broken in (
                ({"c": "S2 maintainer /c/", "z": "S2 maintainer *.z"}, ["c/f.z", "folder c/", "name *.z"]),
                ({"a": "S1 maintainer /a/s/", "x": "S1 maintainer *.x", "n": "S1 maintainer Z.toml"}, low),
                ({"a": "S2 - /a/s/", "x": "S2 - *.x", "n": "S2 - Z.toml"}, low),
                # A rule narrowed to less than its folder, suffix or name.
                ({"a": "S2 maintainer /a/s/f.x\nS2 maintainer /a/s/sub/"}, ["folder a/s/"]),
                ({"x": "S2 maintainer /a/s/f.x"}, ["name *.x"]),
                ({"n": "S2 maintainer /a/s/Z.toml"}, ["name Z.toml"]),
                ({"n": "S2 maintainer /Z.toml"}, ["name Z.toml"]),
                # A single path with a low class and no approval.
                ({"d": "S0 - /d"}, ["d"]),
                # A folder that holds a class only, and one that holds approval only.
                ({"w": "S1 - /w/"}, ["folder w/"]),
                ({"p": "S0 - /p/"}, ["folder p/"]),
                # A name that only looks like the held one.
                ({"n": "S2 maintainer toml"}, ["name Z.toml"]),
                ({"n": "S2 maintainer Z.toml.bak"}, ["name Z.toml"]),
                ({"n": "S2 maintainer z.toml"}, ["name Z.toml"]),
            ):
                with self.subTest(changed=changed):
                    lines = "\n".join({**held, **changed}.values()).split("\n")
                    errors = cpc.check_floor(table(*lines, *others))
                    found = [e.split("floor broken for ")[1].split(":")[0] for e in errors]
                    self.assertEqual(sorted(found), sorted(broken))

class CodeOwners(unittest.TestCase):
    TABLE = ("S2 - /a/", "S0 maintainer /a/b/", "S3 maintainer *.x")
    GOOD = ("* @quiet-node", "/a/", "/a/b/ @quiet-node", "*.x @quiet-node")

    def check(self, owner_lines):
        return cpc.check_codeowners(table(*self.TABLE), codeowners(*owner_lines))

    def test_matching_file_passes(self):
        self.assertEqual(self.check(self.GOOD), [])

    def test_missing_catch_all_leaves_unmatched_paths_ungated(self):
        errors = self.check(self.GOOD[1:])
        self.assertTrue(any("not gated" in e for e in errors))

    def test_a_marked_package_needs_its_own_line(self):
        rules = cpc.parse_table("S3 maintainer /crates/a/\nS3 maintainer /crates/a/src/\n")
        for owners, listed in (
            ("", False),
            ("/crates/ @quiet-node\n", False),
            ("/crates/b/ @quiet-node\n", False),
            ("/crates/a/src/ @quiet-node\n", False),
            ("/crates/a/\n", False),
            ("/crates/a/ @quiet-node\n", True),
            ("/crates/a @quiet-node\n", True),
        ):
            with self.subTest(owners):
                errors = cpc.check_codeowners(rules, cpc.parse_codeowners("* @quiet-node\n" + owners))
                self.assertEqual([error for error in errors if "line of its package" in error] == [], listed, errors)
        # A row for all of crates/ is no package: the probes of the gate judge it.
        owners = cpc.parse_codeowners("* @quiet-node\n/crates/ @quiet-node\n")
        errors = cpc.check_codeowners(cpc.parse_table("S3 maintainer /crates/\n"), owners)
        self.assertEqual([error for error in errors if "line of its package" in error], [])

    def test_missing_gate_fails(self):
        errors = self.check(("* @quiet-node", "/a/", "*.x @quiet-node"))
        self.assertTrue(any(e.startswith("a/b/") and "not gated" in e for e in errors))

    def test_extra_gate_fails(self):
        errors = self.check(("* @quiet-node", "/a/b/ @quiet-node", "*.x @quiet-node"))
        self.assertTrue(any("over-gated" in e for e in errors))

    def test_order_matters_last_match_wins(self):
        errors = self.check(("* @quiet-node", "/a/b/ @quiet-node", "/a/", "*.x @quiet-node"))
        self.assertTrue(errors)

    def test_unanchored_gate_placed_too_early_fails(self):
        errors = self.check(("* @quiet-node", "*.x @quiet-node", "/a/", "/a/b/ @quiet-node"))
        self.assertTrue(errors)

    def test_shadowed_line_fails(self):
        errors = self.check(("* @quiet-node", "/a/q/", "/a/", "/a/b/ @quiet-node", "*.x @quiet-node"))
        self.assertEqual(len(errors), 1)
        self.assertIn("line 2", errors[0])
        self.assertIn("never the last match", errors[0])

    def test_malformed_lines_fail(self):
        for line in (
            "/a/ @someone",
            "/a/ @quiet-node @quiet-node",
            "/a/ @quiet-node @other",
            "/a/ owner@example.com",
            "/a/ @org/team",
            "!/a/ @quiet-node",
            "/a[b]/ @quiet-node",
            "\\#a @quiet-node",
            "**/a @quiet-node",
            "/a/** @quiet-node",
            "a/ @quiet-node",
            "/a/ @quiet-node # comment",
            "/a/  @quiet-node",
            "/a/\t@quiet-node",
            "/a/ @Quiet-node",
        ):
            with self.subTest(line=line):
                with self.assertRaises(cpc.CheckError):
                    cpc.parse_codeowners(line + "\n")

    def test_unanchored_name_below_a_subdirectory_is_probed(self):
        # Regression: gating only c/Cargo.toml leaves c/sub/Cargo.toml ungated.
        rules = table("S0 - /c/", "S2 maintainer Cargo.toml")
        errors = cpc.check_codeowners(rules, codeowners("* @quiet-node", "/c/", "/c/Cargo.toml @quiet-node"))
        self.assertTrue(any("not gated" in e and e.startswith("c/~probe/") for e in errors))
        self.assertEqual(cpc.check_codeowners(rules, codeowners("* @quiet-node", "/c/", "Cargo.toml @quiet-node")), [])

    def test_probes_reach_one_and_two_levels_below_each_base(self):
        found = set(cpc.probes([cpc.parse_pattern("/c/"), cpc.parse_pattern("Cargo.toml")]))
        for segs in (("c", "Cargo.toml"), ("c", cpc.PROBE, "Cargo.toml"), ("c", cpc.PROBE, cpc.PROBE, "Cargo.toml")):
            with self.subTest(segs=segs):
                self.assertIn(segs, found)

    def test_codeowners_duplicate_fails(self):
        with self.assertRaises(cpc.CheckError):
            codeowners("/a/ @quiet-node", "/a @quiet-node")


class Allowlist(unittest.TestCase):
    def test_valid_entries(self):
        text = "# header\n\nreviewer-one\nBot2\n"
        self.assertEqual(cpc.parse_allowlist(text), ["reviewer-one", "Bot2"])

    def test_invalid_entries_fail(self):
        for line in ("@reviewer", "-reviewer", "reviewer-", "re--viewer", "a" * 40, "re viewer", "re_viewer", "x # c"):
            with self.subTest(line=line):
                with self.assertRaises(cpc.CheckError):
                    cpc.parse_allowlist(line + "\n")

    def test_duplicates_fail_case_insensitively(self):
        with self.assertRaises(cpc.CheckError):
            cpc.parse_allowlist("Reviewer\nreviewer\n")


class HostileInput(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, data, name="f.txt"):
        path = self.dir / name
        path.write_bytes(data)
        return path

    def test_reads_small_ascii_file(self):
        self.assertEqual(cpc.read_capped(self.write(b"S0 - /a/\n")), "S0 - /a/\n")

    def test_rejects(self):
        cases = {
            "oversize": b"#" * 10 + (b"\n" + b"#" * 100) * (cpc.MAX_FILE_BYTES // 100),
            "long line": b"#" * (cpc.MAX_LINE_CHARS + 1) + b"\n",
            "nul": b"S0 - /a/\x00\n",
            "invalid utf-8": b"S0 - /a/\xff\n",
            "non-ascii": "S0 - /\u00e9/\n".encode(),
            "carriage return": b"S0 - /a/\r\n",
            "escape": b"S0 - /a/\x1b[2J\n",
        }
        for name, data in cases.items():
            with self.subTest(case=name):
                with self.assertRaises(cpc.CheckError):
                    cpc.read_capped(self.write(data))

    def test_rejects_symlink_directory_and_missing(self):
        target = self.write(b"S0 - /a/\n")
        link = self.dir / "link"
        os.symlink(target, link)
        for path in (link, self.dir, self.dir / "missing"):
            with self.subTest(path=path.name):
                with self.assertRaises(cpc.CheckError):
                    cpc.read_capped(path)

    def test_file_content_is_never_executed(self):
        marker = self.dir / "pwned"
        payload = f"S0 - $(touch {marker})\n__import__('os').system('touch {marker}')\n"
        with self.assertRaises(cpc.CheckError):
            cpc.parse_table(payload)
        with self.assertRaises(cpc.CheckError):
            cpc.parse_codeowners(payload)
        with self.assertRaises(cpc.CheckError):
            cpc.parse_allowlist(payload)
        self.assertFalse(marker.exists())

    def test_validate_reports_errors_and_cli_exits_non_zero(self):
        root = self.dir / "repo"
        (root / ".github").mkdir(parents=True)
        (root / ".github" / "path-classes.txt").write_bytes(b"S0 - /docs/\n")
        (root / ".github" / "CODEOWNERS").write_bytes(b"* @quiet-node\n")
        (root / ".github" / "review-allowlist.txt").write_bytes(b"\xff\n")
        errors = cpc.validate(root)
        self.assertTrue(any("review-allowlist.txt" in e for e in errors))
        self.assertTrue(any("floor" in e for e in errors))
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            self.assertEqual(cpc.main(["--root", str(root)]), 1)
        self.assertIn("error:", err.getvalue())


class ClassifyMode(unittest.TestCase):
    """check_path_classes.py classify --paths-from FILE [-z]."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def run_mode(self, data, nul=False, root=REPO):
        paths = self.dir / "paths"
        paths.write_bytes(data)
        argv = ["--root", str(root), "classify", "--paths-from", str(paths)] + (["-z"] if nul else [])
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = cpc.main(argv)
        return code, out.getvalue(), err.getvalue()

    def assert_fails_closed(self, data, nul=False, root=REPO):
        code, out, err = self.run_mode(data, nul, root)
        self.assertNotEqual(code, 0)
        self.assertEqual(out, "")
        self.assertIn("error:", err)

    def expected_output(self, rows):
        lines = [f"S{cls}\t{'maintainer' if appr else '-'}\t{path}" for path, cls, appr in rows]
        approval = "maintainer" if any(appr for _, _, appr in rows) else "-"
        lines.append(f"HIGHEST\tS{max(cls for _, cls, _ in rows)}\t{approval}")
        return "\n".join(lines) + "\n"

    def test_every_example_path_newline_separated(self):
        data = "".join(path + "\n" for path, _, _ in EXPECTED).encode()
        self.assertEqual(self.run_mode(data), (0, self.expected_output(EXPECTED), ""))

    def test_every_example_path_nul_separated(self):
        data = "".join(path + "\0" for path, _, _ in EXPECTED).encode()
        self.assertEqual(self.run_mode(data, nul=True), (0, self.expected_output(EXPECTED), ""))

    def test_highest_class(self):
        code, out, _ = self.run_mode(b"docs/research/a.md\ncrates/kexat-log/src/a.rs\n")
        self.assertEqual(code, 0)
        self.assertTrue(out.endswith("HIGHEST\tS2\t-\n"))
        code, out, _ = self.run_mode(b"docs/research/a.md\ncrates/kexat-wire/src/a.rs\n")
        self.assertEqual(code, 0)
        self.assertTrue(out.endswith("HIGHEST\tS3\tmaintainer\n"))

    def test_summary_reports_approval_for_low_class(self):
        code, out, _ = self.run_mode(b"docs/product/PRD.md\ndocs/research/a.md\n")
        self.assertEqual(code, 0)
        self.assertTrue(out.endswith("HIGHEST\tS0\tmaintainer\n"))

    def test_hostile_but_valid_names(self):
        rows = [
            ("docs/research/a b.md", 0, N),
            ("-rf", 3, M),
            ("--root", 3, M),
            ("crates/kexat-wire/src/$(touch x).rs", 3, M),
            ("crates/kexat-log/src/$(touch x).rs", 2, N),
        ]
        for nul in (False, True):
            with self.subTest(nul=nul):
                sep = "\0" if nul else "\n"
                data = "".join(path + sep for path, _, _ in rows).encode()
                self.assertEqual(self.run_mode(data, nul), (0, self.expected_output(rows), ""))

    def test_unmatched_path_is_s3_maintainer(self):
        self.assertEqual(self.run_mode(b"newdir/x\n"), (0, "S3\tmaintainer\tnewdir/x\nHIGHEST\tS3\tmaintainer\n", ""))

    def test_fails_closed(self):
        cases = {
            "empty": (b"", False),
            "empty nul": (b"", True),
            "blank line": (b"docs/research/a.md\n\n", False),
            "newline inside path with -z": (b"docs/research/a\nS0\t-\tx\0", True),
            "tab": (b"docs/research/a\tb\n", False),
            "carriage return": (b"docs/research/a.md\r\n", False),
            "escape": (b"docs/\x1b[2Jx\n", False),
            "nul without -z": (b"docs/research/a.md\0\n", False),
            "c1 control": ("docs/\u0085x\n".encode(), False),
            "line separator": ("docs/research/a\u2028S0\t-\tx\n".encode(), False),
            "paragraph separator with -z": ("docs/research/a\u2029b\0".encode(), True),
            "bidi override": ("docs/research/\u202ex.md\n".encode(), False),
            "accented letter": ("docs/research/\u00e9t\u00e9.md\n".encode(), False),
            "delete": (b"docs/research/a\x7f\n", False),
            "invalid utf-8": (b"docs/\xff\n", False),
            "parent segment": (b"../etc/passwd\n", False),
            "absolute": (b"/etc/passwd\n", False),
            "long path": (b"a/" * (cpc.MAX_LINE_CHARS // 2 + 1) + b"\n", False),
            "oversize": (b"docs/research/a.md\n" * (cpc.MAX_PATHS_BYTES // 19 + 1), False),
        }
        for name, (data, nul) in cases.items():
            with self.subTest(case=name):
                self.assert_fails_closed(data, nul)

    def test_large_path_list(self):
        rows = [(f"vendor/crate-{i:04d}/src/lib.rs", 2, M) for i in range(5000)]
        data = "".join(path + "\0" for path, _, _ in rows).encode()
        self.assertGreater(len(data), cpc.MAX_FILE_BYTES)
        self.assertEqual(self.run_mode(data, nul=True), (0, self.expected_output(rows), ""))

    def test_malformed_table_fails_closed(self):
        root = self.dir / "repo"
        (root / ".github").mkdir(parents=True)
        (root / ".github" / "path-classes.txt").write_bytes(b"S9 - /docs/\n")
        (root / ".github" / "CODEOWNERS").write_bytes(b"* @quiet-node\n")
        (root / ".github" / "review-allowlist.txt").write_bytes(b"")
        self.assert_fails_closed(b"docs/a.md\n", root=root)

    def test_missing_paths_file_fails_closed(self):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = cpc.main(["--root", str(REPO), "classify", "--paths-from", str(self.dir / "missing")])
        self.assertEqual((code, out.getvalue()), (1, ""))

    def test_command_line_end_to_end(self):
        paths = self.dir / "paths"
        paths.write_bytes(b"extension/manifest.json\0docs/research/a.md\0")
        script = Path(cpc.__file__).resolve()
        result = subprocess.run(
            [sys.executable, "-I", str(script), "classify", "--paths-from", str(paths), "-z"],
            cwd=REPO, capture_output=True, text=True, timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "S3\tmaintainer\textension/manifest.json\nS0\t-\tdocs/research/a.md\nHIGHEST\tS3\tmaintainer\n")


if __name__ == "__main__":
    unittest.main()
