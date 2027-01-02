"""Tests of the comparison of the item check (ADR 0045, amendment of 2026-12-27, item 3). What the reader finds in real code is the matter of the test programs under .github/item-check/proof/."""

import contextlib
import io
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

FOLDER = Path(__file__).resolve().parents[1] / "item-check"
sys.path.append(str(FOLDER))
import check_items  # noqa: E402
import check_proof  # noqa: E402
import targets  # noqa: E402

LIST = """
[[use]]
name = "one"
crate = "kexat_a.lib"
functions = ["kexat_a::f"]
items = ["call p::g", "call <p::T<#5> as p::Trait<u8>>::method::<&[u8]>", "type p::T<#5>"]

[[use]]
name = "two"
crate = "kexat_a.lib"
functions = ["kexat_a::h"]
items = ["call p::other"]

[[open]]
package = "q"
crates = ["kexat_b.lib"]
refused = ['\\bbad\\b']
hands_out = ["r::Code"]
"""
FIVE = "typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UTerm, typenum::bit::B1>, typenum::bit::B0>, typenum::bit::B1>"


class CheckItemsTest(unittest.TestCase):
    def run_check(self, records, text=LIST, targets=("kexat_a.lib",)):
        """Runs the check on one set of records for each target and returns its exit code and output."""
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "list.toml").write_text(text, encoding="utf-8")
            for target, lines in records.items():
                (root / f"{target}.txt").write_text(lines, encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()) as output, contextlib.redirect_stderr(io.StringIO()):
                code = check_items.main([str(root / "list.toml"), folder, *targets])
        return code, output.getvalue()

    def one(self, record, target="kexat_a.lib"):
        return self.run_check({target: record + "\nend\n"}, targets=(target,))[0]

    def test_a_listed_use_passes_in_its_function_alone(self):
        cases = {
            "kexat_a::f\tcall\tp::g\tp": 0,
            "kexat_a::h\tcall\tp::g\tp": 1,
            "kexat_a::f2\tcall\tp::g\tp": 1,
            "kexat_a::f::inner\tcall\tp::g\tp": 1,
            "kexat_a::f\tcall\tp::g2\tp": 1,
            "kexat_a::f\tcall\tp::other\tp": 1,
            "kexat_a::f\tname\tp::g\tp": 0,
            "kexat_a::f\tname\tp::T\tp": 0,
            "kexat_a::f\tname\tp::Trait::method\tp": 0,
            "kexat_a::f\tname\tp::Trait::another\tp": 1,
            "kexat_a::f\tname\tp::other\tp": 1,
            "kexat_a::h\tname\tp::g\tp": 1,
            "kexat_a::f\tthrough\tp::g\tp": 1,
            f"kexat_a::f\ttype\tp::T<{FIVE}>\tp typenum": 0,
            f"kexat_a::f\ttype\tp::T<{FIVE.replace('B0', 'B1')}>\tp typenum": 1,
        }
        for record, code in cases.items():
            with self.subTest(record):
                self.assertEqual(self.one(record), code)
        self.assertEqual(self.one("kexat_a::f\tcall\tp::g\tp", "kexat_c.lib"), 1)

    def test_a_linker_name_is_compared_as_it_is(self):
        signature = 'unsafe extern "C" fn(*const i8) -> i32'
        text = LIST.replace("call p::other", f"extern c_name: {signature}").replace('"extern', "'extern").replace('i32"]', "i32']")
        self.assertIn(f"['extern c_name: {signature}']", text)
        for name, code in {"c_name": 0, "c_name'other": 1, "for<'x> c_name": 1, "'c c_name": 1, "{closure@a}c_name": 1}.items():
            with self.subTest(name):
                self.assertEqual(self.run_check({"kexat_a.lib": f"kexat_a::h\textern\t{name}: {signature}\t\nend\n"}, text)[0], code)
        with_lifetime = signature.replace("(", "(&'a ")
        self.assertEqual(self.run_check({"kexat_a.lib": f"kexat_a::h\textern\tc_name: {with_lifetime}\t\nend\n"}, text.replace("fn(", "fn(&"))[0], 0)
        self.assertEqual(check_items.name_apart("link", "c_name'other"), "c_name'other")

    def test_a_text_in_the_place_of_a_list_stops_the_check(self):
        good = "kexat_a::h\tcall\tp::other\tp\nend\n"
        self.assertEqual(self.run_check({"kexat_a.lib": good})[0], 0)
        for old, new in {
            'functions = ["kexat_a::h"]': 'functions = "kexat_a::h"',
            'items = ["call p::other"]': 'items = "call p::other"',
            'name = "two"': 'name = ["two"]',
            'crate = "kexat_a.lib"\nfunctions = ["kexat_a::h"]': 'crate = ["kexat_a.lib"]\nfunctions = ["kexat_a::h"]',
            'package = "q"': 'package = ["q"]',
            'crates = ["kexat_b.lib"]': 'crates = "kexat_b.lib"',
            "refused = ['\\bbad\\b']": "refused = '\\bbad\\b'",
            'hands_out = ["r::Code"]': 'hands_out = "r::Code"',
        }.items():
            with self.subTest(new):
                self.assertEqual(LIST.count(old), 1)
                self.assertEqual(self.run_check({"kexat_a.lib": good}, LIST.replace(old, new))[0], 2)
        self.assertEqual(self.run_check({"kexat_a.lib": good}, LIST.replace('functions = ["kexat_a::h"]', 'functions = ["kexat_a::h", 1]'))[0], 2)

    def test_a_row_for_a_library_is_none_for_a_program_of_the_same_name(self):
        for record in ("kexat_a::f\tcall\tp::g\tp", "kexat_a::{use#0}\tname\tp::g\tp"):
            with self.subTest(record):
                self.assertEqual((self.one(record), self.one(record, "kexat_a.bin")), (0, 1))
        self.assertEqual(self.one("kexat_b::f\tcall\tq::good\tq", "kexat_b.bin"), 1)

    def test_an_import_passes_when_a_row_of_the_crate_names_it(self):
        self.assertEqual(self.one("kexat_a::{use#0}\tname\tp::g\tp"), 0)
        self.assertEqual(self.one("kexat_a::{use#0}\tname\tp::third\tp"), 1)
        self.assertEqual(self.one("kexat_c::{use#0}\tname\tp::g\tp", "kexat_c.lib"), 1)

    def test_some_kinds_have_no_row(self):
        for kind in sorted(check_items.NEVER):
            with self.subTest(kind):
                self.assertEqual(self.one(f"kexat_a::f\t{kind}\tp::g\tp"), 1)
                self.assertEqual(self.run_check({}, LIST.replace("call p::g", f"{kind} p::g"))[0], 2)

    def test_a_function_of_c_needs_a_row_with_its_signature(self):
        declared = 'extern acl_free: unsafe extern "C" fn(*mut core::ffi::c_void) -> i32'
        text = LIST.replace('"call p::other"', f"'{declared}'")
        use = declared.replace("extern ", "extern\t", 1) + "\t"
        cases = {"kexat_a::h\t" + use: 0, "kexat_a::f\t" + use: 1, "kexat_a::h\t" + use.replace("-> i32", "-> u32"): 1,
                 "kexat_a::h\t" + use.replace("acl_free", "acl_get_entry"): 1}
        for record, code in cases.items():
            with self.subTest(record):
                self.assertEqual(self.run_check({"kexat_a.lib": record + "\nend\n"}, text)[0], code)
        self.assertEqual(self.run_check({"kexat_b.lib": f"kexat_a::h\t{use}\nend\n"}, text, ("kexat_b.lib",))[0], 1)

    def test_an_open_package_passes_apart_from_its_refused_calls(self):
        cases = {"call\tq::good\tq": 0, "call\tq::bad\tq": 1, "call\tq::good\tq p": 1, "unreadable\tq::good\tq": 1, "extern\tq\t": 1,
                 "variant\tr::Code::Busy\tr": 0, "call\tq::good::<r::Code>\tq r": 0, "call\tr::good\tr": 1, "call\tr::good::<r::Code>\tq r": 1, "type\tr::Coded\tr": 1}
        for record, code in cases.items():
            with self.subTest(record):
                self.assertEqual(self.one("kexat_b::f\t" + record, "kexat_b.lib"), code)
        self.assertEqual(self.one("kexat_a::f\tcall\tq::good\tq"), 1)

    def test_dropping_a_listed_value_alone_needs_no_row(self):
        """ADR 0045 (amendment of 2026-12-27, item 2) always allows it. The handling of a result has a row like any other use."""
        failed, tag, other = "kexat_a::Failed", "p::T<#5>", "p::Error"
        residual = "core::ops::try_trait::FromResidual<core::result::Result<!, {}>>>::from_residual"
        cases = {
            "through\tcore::mem::drop": 0,
            "through\tcore::mem::forget": 1,
            "through\tcore::result::Result::<T, E>::map_err": 1,
            f"call\t<core::result::Result<{tag}, {failed}> as {residual.format(other)}": 1,
            f"call\t<core::result::Result<{tag}, x::Two<u8, {failed}>> as {residual.format(failed)}": 1,
        }
        for record, code in cases.items():
            with self.subTest(record):
                self.assertEqual(self.one(f"kexat_a::f\t{record}\tp"), code)

    def test_records_that_are_missing_or_not_complete_stop_the_check(self):
        for records in ({}, {"kexat_a.lib": ""}, {"kexat_a.lib": "kexat_a::f\tcall\tp::g\tp\n"}, {"kexat_a.lib": "end\nend\n"}, {"kexat_a.lib": "kexat_a::f\tnew kind\tp::g\tp\nend\n"}):
            with self.subTest(records):
                self.assertEqual(self.run_check(records)[0], 2)
        self.assertEqual(self.run_check({"kexat_a.lib": "end\n"})[0], 0)

    def test_every_build_of_a_target_is_compared(self):
        good, bad = "kexat_a::f\tcall\tp::g\tp\nend\n", "kexat_a::h\tcall\tp::g\tp\nend\n"
        self.assertEqual(self.run_check({"kexat_a.lib-0a1b": good, "kexat_a.lib-2c": good})[0], 0)
        self.assertEqual(self.run_check({"kexat_a.lib-0a1b": good, "kexat_a.lib-2c": bad})[0], 1)
        self.assertEqual(self.run_check({"kexat_a.lib-0a1b": bad, "kexat_a.lib-2c": bad})[1].count("call p::g"), 1)
        self.assertEqual(self.run_check({"kexat_a.lib-0a1b": good, "kexat_a.lib-2c": good.replace("end", "")})[0], 2)
        # Records of a target that nobody expects.
        self.assertEqual(self.run_check({"kexat_a.lib-0a1b": good, "kexat_b.lib-2c": good})[0], 2)
        self.assertEqual(self.run_check({"kexat_a.lib-0a1b": good, "kexat_a.library": good})[0], 2)

    def test_a_list_in_another_form_stops_the_check(self):
        for text in ("", LIST + "\n[more]\n", LIST.replace("crate =", "crates =", 1), LIST.replace('"kexat_a.lib"', '"kexat_a"', 1), LIST.replace('"kexat_b.lib"', '"kexat_b"'), LIST.replace("refused = ['", "refused = ['("), LIST.replace("call p::g", "p::g")):
            with self.subTest(text[-40:]):
                self.assertEqual(self.run_check({"kexat_b.lib": "kexat_b::f\tcall\tq::good\tq\nend\n"}, text, ("kexat_b.lib",))[0], 2)

    def test_the_output_names_each_refused_use(self):
        code, output = self.run_check({"kexat_a.lib": "kexat_a::h\tcall\tp::g\tp\nend\n"})
        self.assertEqual((code, output), (1, "kexat_a.lib\tkexat_a::h\tcall p::g\nItem check: 1 refused in 1 crates.\n"))


class ProofTest(unittest.TestCase):
    def test_the_test_programs_use_the_admitted_packages_alone(self):
        """The manifest and the lock file of the test programs do not carry the names that Cargo looks for, because no package stands outside the workspace. So this test reads them."""
        table = (FOLDER.parents[1] / "third_party/ALLOWLIST.md").read_text(encoding="utf-8")
        admitted = set(re.findall(r"^\| `([^`]+)` \| ([0-9][^ |]*) \| `([0-9a-f]{64})` \|", table, re.MULTILINE))
        lock = tomllib.loads((FOLDER / "proof/lock.toml").read_text(encoding="utf-8"))
        found = {(package["name"], package["version"], package["checksum"]) for package in lock["package"] if "source" in package}
        self.assertEqual({package["name"] for package in lock["package"] if "source" not in package}, {"item-check-proof", "stand-in-argon2", "stand-in-getrandom", "stand-in-libsqlite3-sys", "stand-in-rusqlite", "stand-in-zeroize-derive"})
        self.assertEqual({package["source"] for package in lock["package"] if "source" in package}, {"registry+https://github.com/rust-lang/crates.io-index"})
        self.assertTrue(found)
        self.assertLessEqual(found, admitted)

    def test_the_script_runs_with_the_bash_of_macos(self):
        script = FOLDER / "run.sh"
        self.assertNotRegex(script.read_text(encoding="utf-8"), r"\bmapfile\b|\breadarray\b|declare -A|\$\{\w+,,\}|\$\{\w+\^\^\}")
        subprocess.run(["bash", "-n", str(script)], check=True)


class AllowedProgramsTest(unittest.TestCase):
    """Runs the comparison for the test programs on made-up records: two rows that share a type."""

    def run_proof(self, *uses):
        """Judge a program for the row `one` that holds `uses`, beside correct ones, and return the exit code and the output."""
        rows = (("one", ["type p::T", "call p::a"]), ("two", ["type p::T", "call p::b"]), ("three", ["type p::T", "call p::b", "call p::c"]))
        lines = [("allowed::one", use) for use in uses] + [("allowed::two", "call\tp::b"), ("allowed::three", "call\tp::c"), ("refused::bad", "call\tp::d")]
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "list.toml").write_text("".join(f'[[use]]\nname = "{name}"\ncrate = "kexat_a.lib"\nfunctions = ["kexat_a::{name}"]\nitems = {items}\n' for name, items in rows) + LIST[LIST.index("[[open]]"):])
            lines += [("allowed::open_q", "call\tq::x")]
            (root / "item_check_proof.lib.txt").write_text("".join(f"item_check_proof::{place}\t{use}\t{use[5]}\n" for place, use in lines) + "end\n")
            (root / "refused.rs").write_text("// one | call p::d\nmod bad {\n}\n")
            with contextlib.redirect_stdout(io.StringIO()) as output:
                code = check_proof.main([str(root / "list.toml"), folder, folder])
        return code, output.getvalue()

    def test_a_program_passes_in_no_row_that_shares_only_a_part(self):
        code, output = self.run_proof("type\tp::T", "call\tp::a")
        self.assertEqual(code, 0, output)
        code, output = self.run_proof("type\tp::T")
        self.assertEqual(code, 1, output)
        self.assertIn("allowed.rs: one passes in the function of two", output)
        self.assertIn("allowed.rs: one passes in the function of three", output)
        self.assertNotIn("allowed.rs: two passes in the function of three", output)


class TargetsTest(unittest.TestCase):
    def package(self, *targets, features=()):
        return {"name": "p", "features": dict.fromkeys(features, []), "targets": [{"name": name, "kind": kind} for name, kind in targets]}

    def test_every_library_and_program_is_read(self):
        packages = [self.package(("kexat-a", ["lib"]), ("kexat-a", ["bin"]), ("t", ["test"]), ("e", ["example"])), self.package(("b", ["lib"]))]
        self.assertEqual(targets.read(packages), ({"kexat_a", "b"}, {"kexat_a.lib", "kexat_a.bin", "b.lib"}))

    def test_a_crate_name_has_one_owner(self):
        outside = [self.package(("sha2", ["lib"]), ("tool", ["bin"])), self.package(("sha2", ["lib"])), self.package(("zeroize-derive", ["proc-macro"]))]
        targets.one_owner([self.package(("a", ["lib"]), ("a", ["bin"])), self.package(("tool", ["lib"]))], outside)
        for name, packages in {
            "sha2": [self.package(("sha2", ["bin"]))],
            "zeroize_derive": [self.package(("zeroize_derive", ["lib"]))],
            "core": [self.package(("core", ["lib"]))],
            "a_b": [self.package(("a-b", ["lib"])), self.package(("a_b", ["bin"]))],
        }.items():
            with self.subTest(name), self.assertRaises(SystemExit) as stopped:
                targets.one_owner(packages, outside)
            self.assertIn(f"a crate of the name {name},", str(stopped.exception))

    def test_an_outside_package_cannot_hide_behind_another_name(self):
        named = lambda name, *kinds: dict(self.package(*kinds), name=name)  # noqa: E731
        reader = re.search(r"^const TOOLCHAIN: .*= \[(.*)\];$", (FOLDER / "driver.rs").read_text(encoding="utf-8"), re.MULTILINE)
        passed_over = set(re.findall(r'"(\w+)"', reader[1]))
        self.assertTrue(passed_over)
        self.assertLessEqual(passed_over, targets.RUST)
        for name in sorted(targets.RUST):
            for package in ("Rust", "other"):
                with self.subTest(name, package=package), self.assertRaises(SystemExit) as stopped:
                    targets.one_owner([], [named(package, (name.replace("_", "-"), ["lib"]))])
                self.assertIn(f"a library of the name {name},", str(stopped.exception))
        with self.assertRaises(SystemExit):
            targets.one_owner([], [named("sha2", ("sha2", ["lib"])), named("other", ("sha2", ["rlib"]))])

    def test_a_library_with_features_is_read(self):
        with contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertEqual(targets.read([self.package(("a", ["lib"]), features=["x", "y"])]), ({"a"}, {"a.lib"}))
        self.assertIn("p has features: x, y.", output.getvalue())

    def test_what_would_not_be_read_stops_the_check(self):
        library = ("a", ["lib"])
        cases = {
            "features of its own": [self.package(library, ("a", ["bin"]), features=["x"])],
            "does not read": [self.package(library, ("build-script-build", ["custom-build"]))],
            "does not read: ['proc-macro']": [self.package(("a", ["proc-macro"]))],
            "does not read: ['cdylib', 'lib']": [self.package(("a", ["lib", "cdylib"]))],
            "Two targets": [self.package(("a-b", ["bin"])), self.package(("a_b", ["bin"]))],
            "nothing to read": [self.package(("t", ["test"]))],
        }
        for reason, packages in cases.items():
            with self.subTest(reason), self.assertRaises(SystemExit) as stopped:
                targets.read(packages)
            self.assertIn(reason, str(stopped.exception))


if __name__ == "__main__":
    unittest.main()
