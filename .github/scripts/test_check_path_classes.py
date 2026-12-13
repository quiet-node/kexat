"""Tests for check_path_classes.py.

Run from the repository root: python3 -m unittest discover -s .github/scripts
"""

import io
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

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
    ("crates/kexat-wire/fixtures/test.entitlements", 3, M),
    ("app/Kexat.xcodeproj/project.pbxproj", 3, M),  # code-signing settings
    ("extension/manifest.json", 3, M),  # extension manifest
    ("Vectors/statement/format1.json", 3, M),
    (".github/workflows/ci.yml", 3, M),
    # Docs.
    ("docs/research/TECHNICAL_RESEARCH.md", 0, N),
    ("docs/adr/0001-example.md", 0, M),
    ("docs/product/PRD.md", 0, M),
    ("docs/architecture/SYSTEM_ARCHITECTURE.md", 0, M),
    ("docs/security/SECURITY_ARCHITECTURE.md", 0, M),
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
    ("crates/kexat-wire/Cargo.toml", 2, M),  # [lints] and [profile.*] tables
    ("crates/kexat-crypto/Cargo.toml", 3, M),
    ("docs/adr/0047-engineering-process-and-harness.md", 2, M),
    # Pure-logic crates and other code.
    ("crates/kexat-wire/src/reader.rs", 2, N),
    ("crates/kexat-parsers/src/restore.rs", 3, M),  # backup and recovery parsers
    ("crates/kexat-mcp/src/server.rs", 2, N),
    ("crates/kexat-ipc/src/frames.rs", 2, N),
    ("crates/kexat-types/src/limits.rs", 3, M),
    ("crates/kexat-store/src/schema.rs", 2, N),
    ("crates/kexat-log/src/chain.rs", 2, N),
    ("extension/content/fill.js", 2, N),
    ("fuzz/corpus/helper_frame/0001", 2, N),
    ("fuzz/fuzz_targets/helper_frame.rs", 2, N),
    ("tests/t2/install.rs", 2, N),
    ("Fixtures/compat/v1/vault.db", 2, N),
    ("spikes/f1-sp-1/main.swift", 2, N),
    ("vendor/zeroize/src/lib.rs", 2, M),
    ("third_party/age/cmd/age/age.go", 2, M),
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

    def test_allowlist_is_empty(self):
        text = cpc.read_capped(REPO / cpc.ALLOWLIST_PATH)
        self.assertEqual(cpc.parse_allowlist(text), [])

    def test_cli_exit_zero_and_derived_class(self):
        out = io.StringIO()
        with redirect_stdout(out):
            code = cpc.main(["--root", str(REPO), "docs/research/x.md", "crates/kexat-wire/src/a.rs"])
        self.assertEqual(code, 0)
        self.assertIn("derived S2", out.getvalue())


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
            ("S2 - /crates/kexat-wire/", "S2 - /crates/kexat-wire/\nS1 - /crates/"),
            ("S0 maintainer /docs/adr/", "S0 - /docs/adr/"),
            ("S3 maintainer *.entitlements", "S2 maintainer *.entitlements"),
            ("S3 maintainer /extension/manifest.json", "S2 maintainer /extension/manifest.json"),
        ):
            with self.subTest(old=old):
                self.assertIn(old, text)
                errors = cpc.check_floor(cpc.parse_table(text.replace(old, new)))
                self.assertTrue(errors)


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
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(cpc.main(["--root", str(root)]), 1)

    def test_cli_rejects_invalid_path_argument(self):
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(cpc.main(["--root", str(REPO), "../etc/passwd"]), 1)


if __name__ == "__main__":
    unittest.main()
