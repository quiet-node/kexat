#!/usr/bin/env python3
"""Checks analyse.py on a small made-up dependency graph over the empty crates of this folder, as an ordinary user, in a temporary folder.

It runs no Cargo command and needs no guest, no root and no network: python3 -I -B test_analyse.py
"""

import contextlib
import importlib.util
import io
import json
import re
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("analyse", HERE / "analyse.py")
analyse = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(analyse)

LOCAL = (
    "kexatd kexat kexat-parse kexat-uninstall kexat-backup kexat-bridge kexat-core kexat-courier kexat-crypto "
    "kexat-egress kexat-import kexat-ipc kexat-ipc-client kexat-ipc-server kexat-log kexat-mcp kexat-parsers "
    "kexat-policy kexat-ssh-rules kexat-statement kexat-store kexat-sys kexat-types kexat-wire"
).split()
BUILD_CODE = {"libsqlite3-sys": "custom-build", "i18n-embed-fl": "proc-macro"}
EMPTY_CONFIG = '# comment\n\n[cargo-vet]\nversion = "0.10"\n'
EMPTY_LIB = "//! Empty on purpose: F2/S-5 measures the dependency tree only.\n#![forbid(unsafe_code)]\n"
AUDITS = '# comment\n\n[[audits.age]]\nwho = "nobody"\ncriteria = "safe-to-deploy"\nversion = "0.13.0"\n'

# The crates of the column "Must never link" of plan 3.3, without the client crates. kexat-uninstall may link kexat-types only.
BANNED = {
    "kexatd": "argon2 kexat-bridge kexat-courier kexat-import kexat-mcp kexat-parsers",
    "kexat-courier": "kexat-backup kexat-bridge kexat-core kexat-crypto kexat-import kexat-ipc-server kexat-log kexat-parsers "
    "kexat-policy kexat-store libsqlite3-sys",
    "kexat-bridge": "kexat-backup kexat-core kexat-courier kexat-crypto kexat-import kexat-ipc-server kexat-log kexat-parsers "
    "kexat-policy kexat-store libsqlite3-sys",
    "kexat-parse": "kexat-core kexat-crypto kexat-ipc-server kexat-policy kexat-store libsqlite3-sys",
    "kexat": "kexat-backup kexat-crypto kexat-log kexat-parsers kexat-policy kexat-store libsqlite3-sys",
}


class Graph(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.out = Path(folder.name)
        self.packages = {}
        self.edges = []  # user, used crate, kind, where: "mac" or "other"
        self.outside = {"outside"}  # local packages that are not members of the workspace
        for name in LOCAL:
            self.add(name, "0.0.0", source=None)
        for name, (version, features) in analyse.ALLOWED.items():
            self.add(name, version)
            self.use("kexat-crypto", name)
            self.declare("kexat-crypto", name, version, features)
        for user, used, kind in (("rusqlite", "libsqlite3-sys", None), ("libsqlite3-sys", "cc", "build"), ("age", "i18n-embed-fl", None)):
            self.add(used, "1.0.0", BUILD_CODE.get(used, "lib"))
            self.use(user, used, kind)
        self.use_local("kexatd", "kexat-crypto")
        self.store = {"config.toml": EMPTY_CONFIG, "audits.toml": AUDITS, "imports.lock": "# comment\n"}
        self.vet = None
        self.lock_edit = lambda text: text
        self.trees = {}  # saved files that differ from the graph

    def add(self, name, version, kind="lib", source=analyse.CRATES_IO):
        # A planned crate is judged on its real folder.
        folder = next(HERE.glob(f"[bc]*/{name}"), Path("/src", name)) if source is None else Path("/src", name)
        sources = list(folder.glob("src/*.rs")) or [folder / "build.rs"]
        self.packages[name] = dict(
            id=name, name=name, version=version, source=source, license="MIT", links=None, features={},
            manifest_path=str(folder / "Cargo.toml"), dependencies=[],
            targets=[{"kind": [k], "src_path": str(path)} for path in sources for k in ("lib", kind)],
        )

    def change(self, name, file):
        """Move a planned crate to a copy of its folder, and return the path of a file in the copy."""
        folder = self.out / name
        shutil.copytree(Path(self.packages[name]["manifest_path"]).parent, folder)
        self.packages[name]["manifest_path"] = str(folder / "Cargo.toml")
        self.packages[name]["targets"] = [{"kind": ["lib"], "src_path": str(folder / "src/lib.rs")}]
        path = folder / file
        path.parent.mkdir(exist_ok=True)
        return path

    def use(self, user, used, kind=None, where="mac"):
        self.edges.append((user, used, kind, where))

    def use_local(self, user, used):
        self.use(user, used)
        self.packages[user]["dependencies"].append(dict(name=used, path=f"/src/{used}", source=None, kind=None, target=None))

    def declare(self, user, name, version, features=(), kind=None):
        self.packages[user]["dependencies"].append(
            dict(name=name, req=f"={version}", features=sorted(features), uses_default_features=False,
                 source=analyse.CRATES_IO, kind=kind, target=None)
        )

    def metadata(self, where):
        nodes = {name: {} for name in self.packages}
        for user, used, kind, place in self.edges:
            if place in where:
                nodes[user].setdefault(used, []).append({"kind": kind})
        return {
            "packages": list(self.packages.values()),
            "workspace_members": [n for n, p in self.packages.items() if p["source"] is None and n not in self.outside],
            "resolve": {"nodes": [
                {"id": name, "deps": [{"pkg": used, "dep_kinds": kinds} for used, kinds in deps.items()]}
                for name, deps in nodes.items()
            ]},
        }

    def tree(self, *roots):
        """The text of `cargo tree` for macOS from these packages."""
        found, queue = [], list(roots)
        while queue:
            name = queue.pop()
            if name not in found:
                found.append(name)
                queue += [used for user, used, _, where in self.edges if user == name and where == "mac"]
        return "".join(f"{name} v{self.packages[name]['version']}\n" for name in found)

    def judge(self):
        """Write the files that run.sh would save, run the script, and return its lines by check."""
        third = [p for p in self.packages.values() if p["source"]]
        vetted = [{"name": p["name"], "version": p["version"]} for p in third]
        report = dict(conclusion="success", vetted_fully=vetted, vetted_partially=[], vetted_with_exemptions=[])
        lock = "version = 4\n"
        for p in self.packages.values():
            lock += f'\n[[package]]\nname = "{p["name"]}"\nversion = "{p["version"]}"\n'
            if p["source"]:
                lock += f'source = "{p["source"]}"\nchecksum = "{"0" * 64}"\n'
        files = {
            "metadata.json": json.dumps(self.metadata(("mac", "other"))),
            "metadata-macos.json": json.dumps(self.metadata(("mac",))),
            "Cargo.lock": self.lock_edit(lock),
            "vet.json": json.dumps(report) if self.vet is None else self.vet,
            "tree-workspace.txt": self.tree(*(n for n, p in self.packages.items() if p["source"] is None)),
            "tree-kexat-crypto-linux.txt": self.tree("kexat-crypto"),
        }
        files.update({f"tree-{exe}.txt": self.tree(exe) for exe in analyse.EXECUTABLES})
        files.update(self.trees)
        files.update({f"supply-chain/{name}": text for name, text in self.store.items()})
        (self.out / "supply-chain").mkdir()
        for name, text in files.items():
            (self.out / name).write_text(text, encoding="utf-8")
        printed = io.StringIO()
        self.stopped = False
        with contextlib.redirect_stdout(printed), mock.patch("sys.argv", ["analyse.py", str(self.out)]):
            try:
                analyse.main()
            except SystemExit:
                self.stopped = True
        self.lines = printed.getvalue().splitlines()
        return {line[13:17].strip(): line for line in self.lines if not line.startswith("NOTE ")}

    def note(self, words):
        return [line for line in self.lines if line.startswith("NOTE ") and words in line]

    def assertStatus(self, line, status, words=""):
        self.assertEqual(line.split()[0], status, line)
        self.assertIn(words, line)


class Checks(Graph):
    def test_a_clean_graph(self):
        found = {check: line.split()[0] for check, line in self.judge().items()}
        self.assertEqual(found, {
            "a1": "PASS", "a2": "PASS", "a3": "INCONCLUSIVE", "b1": "INCONCLUSIVE", "b2": "PASS", "c1": "PASS",
            "c2": "INCONCLUSIVE", "d6": "PASS", "e1": "INCONCLUSIVE", "g1": "PASS",
        })

    def test_build_time_code_of_another_platform_is_not_counted_for_macos(self):
        # The macOS tree holds bitflags as an ordinary crate, and only another platform uses it at build time.
        self.add("bitflags", "2.0.0")
        self.use("rusqlite", "bitflags")
        self.use("cc", "bitflags", None, "other")
        self.add("windows-sys", "1.0.0", "custom-build")
        self.use("getrandom", "windows-sys", None, "other")
        self.judge()
        self.assertEqual(len(self.note("bitflags 2.0.0 (other platforms only)")), 1)
        self.assertEqual(len(self.note("used at build time: cc 1.0.0 (macOS arm64)")), 1)
        self.assertEqual(len(self.note("all platforms: 18; build scripts 2, proc macros 1, used at build time 2")), 1)
        self.assertEqual(len(self.note("macOS arm64: 17; build scripts 1, proc macros 1, used at build time 1")), 1)
        self.assertEqual([len(self.note(words)) for words in ("arm64, kexatd: 17", "arm64, kexat-courier: 0")], [1, 1])

    def test_a_copied_crate_in_the_workspace(self):
        self.add("vendored", "1.0.0", "custom-build", source=None)
        self.use_local("kexat-store", "vendored")
        self.assertStatus(self.judge()["a1"], "FAIL", "vendored")
        self.assertEqual(len(self.note("build script: vendored 1.0.0")), 1)

    def test_a_copied_crate_outside_the_workspace(self):
        self.add("outside", "1.0.0", source=None)
        self.use_local("kexat-store", "outside")
        found = self.judge()
        self.assertStatus(found["a1"], "FAIL", "outside")
        self.assertStatus(found["c1"], "FAIL", "outside")

    def test_a_planned_crate_outside_the_workspace_is_held_to_the_list(self):
        cases = (
            (("bitflags", "2.0.0"), "declares bitflags, which is not on the list"),
            (("cc", "1.0.0", (), "build"), "uses cc only for build"),
            (("rusqlite", "0.44.0", ("bundled-sqlcipher", "load_extension", "serialize")), "declares rusqlite as"),
        )
        for dependency, words in cases:
            with self.subTest(words=words):
                self.setUp()
                self.outside = {"kexat-wire"}
                self.declare("kexat-wire", *dependency)
                self.assertStatus(self.judge()["a1"], "FAIL", f"kexat-wire {words}")

    def test_an_empty_planned_crate_outside_the_workspace_is_not_third_party(self):
        clean = self.judge()
        self.setUp()
        self.outside = {"kexat-wire"}
        self.assertEqual(self.judge(), clean)
        self.assertEqual(len(self.note("all platforms: 16; ")), 1)

    def test_a_path_dependency_on_a_local_package_that_is_not_planned(self):
        self.add("extra", "0.0.0", source=None)
        self.use_local("kexat-wire", "extra")
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-wire uses the local package extra, which is not planned")

    def test_a_planned_crate_is_missing(self):
        del self.packages["kexat-wire"]
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-wire")

    def test_a_direct_crate_that_differs_from_the_list(self):
        for field, value in (("req", "^0.13.0"), ("uses_default_features", True), ("features", ["extra"]), ("source", "git+https://example.invalid/age")):
            with self.subTest(field=field):
                self.setUp()
                next(d for d in self.packages["kexat-crypto"]["dependencies"] if d["name"] == "age")[field] = value
                self.assertStatus(self.judge()["a1"], "FAIL", "declares age as")

    def test_the_direct_crates_and_the_local_packages_equal_the_list(self):
        def unlisted():
            self.add("bitflags", "2.0.0")
            self.use("kexat-crypto", "bitflags")
            self.declare("kexat-crypto", "bitflags", "2.0.0")

        def undeclared():
            crate = self.packages["kexat-crypto"]
            crate["dependencies"] = [d for d in crate["dependencies"] if d["name"] != "age"]

        cases = (
            (unlisted, "declares bitflags, which is not on the list"),
            (undeclared, "age is on the list and not declared"),
            (lambda: self.add("kexat-more", "0.0.0", source=None), "local package kexat-more: 1 found, 0 planned"),
            (lambda: self.packages.update(twice={**self.packages["kexat-wire"], "id": "twice"}), "local package kexat-wire: 2 found, 1 planned"),
        )
        for change, words in cases:
            with self.subTest(words=words):
                self.setUp()
                change()
                self.assertStatus(self.judge()["a1"], "FAIL", words)

    def test_a_listed_pin_that_does_not_resolve(self):
        self.packages["age"]["version"] = "0.12.0"
        self.assertStatus(self.judge()["a2"], "FAIL", "age 0.13.0")

    def test_a_features_table_of_a_planned_crate(self):
        self.packages["kexat-store"]["features"] = {"default": ["rusqlite/load_extension"]}
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-store has a features table")

    def test_a_listed_crate_that_is_not_an_ordinary_dependency(self):
        for field, value in (("kind", "dev"), ("kind", "build"), ("target", "cfg(windows)")):
            with self.subTest(value=value):
                self.setUp()
                next(d for d in self.packages["kexat-crypto"]["dependencies"] if d["name"] == "age")[field] = value
                self.assertStatus(self.judge()["a1"], "FAIL", f"kexat-crypto uses age only for {value}")

    def test_a_planned_crate_that_holds_more_than_its_empty_files(self):
        for name, text in (("src/lib.rs", "pub fn copied() {}\n"), ("src/lib.rs", EMPTY_LIB + "mod copied;\n"), ("src/main.rs", EMPTY_LIB),
                           ("build.rs", "fn main() {}\n"), ("src/bin/more.rs", "fn main() {}\n"), (".hidden", "")):
            with self.subTest(name=name, text=text):
                self.setUp()
                self.change("kexat-wire", name).write_text(text, encoding="utf-8")
                self.assertStatus(self.judge()["a1"], "FAIL", f"kexat-wire/{name} is not")

    def test_only_kexat_sys_may_leave_out_the_unsafe_code_ban(self):
        bare = EMPTY_LIB.replace("#![forbid(unsafe_code)]\n", "")
        self.change("kexat-wire", "src/lib.rs").write_text(bare, encoding="utf-8")
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-wire/src/lib.rs is not")
        self.setUp()
        self.change("kexat-sys", "src/lib.rs").write_text(EMPTY_LIB, encoding="utf-8")
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-sys/src/lib.rs is not")

    def test_a_planned_crate_that_takes_its_code_from_elsewhere(self):
        self.packages["kexat-wire"]["targets"][0]["src_path"] = "/elsewhere/lib.rs"
        self.assertStatus(self.judge()["a1"], "FAIL", "/elsewhere/lib.rs is not")
        self.setUp()
        self.change("kexat-wire", "linked").symlink_to("/")
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-wire/linked is not")
        self.setUp()
        path = self.change("kexat-wire", "src/lib.rs")
        path.unlink()
        path.symlink_to(HERE / "crates/kexat-wire/src/lib.rs")
        self.assertStatus(self.judge()["a1"], "FAIL", "kexat-wire/src/lib.rs is not")

    def test_a_client_crate_outside_the_courier(self):
        self.add("ureq", "3.0.0")
        self.use("kexat-courier", "ureq")
        self.assertStatus(self.judge()["b1"], "PASS")
        for exe in ("kexatd", "kexat-bridge", "kexat-parse", "kexat", "kexat-uninstall"):
            with self.subTest(exe=exe):
                self.setUp()
                self.add("ureq", "3.0.0")
                self.use("kexat-courier", "ureq")
                self.use(exe, "ureq")
                self.assertStatus(self.judge()["b1"], "FAIL", f"outside the courier: {exe}")

    def test_a_client_crate_that_no_executable_resolves(self):
        for name in ("ureq", "ring"):
            self.add(name, "3.0.0")
        self.use("kexat-courier", "ureq")
        self.assertStatus(self.judge()["b1"], "INCONCLUSIVE", "not all of them in the courier")

    def test_a_failed_control_of_the_client_check(self):
        for names in ("ureq", analyse.CLIENT.pattern + "|bitflags"):
            with self.subTest(names=names), mock.patch.object(analyse, "CLIENT", re.compile(names)):
                self.setUp()
                self.add("ureq", "3.0.0")
                self.use("kexat-courier", "ureq")
                self.assertStatus(self.judge()["b1"], "INCONCLUSIVE", "positive control")
        self.setUp()
        self.add("ureq", "3.0.0")
        self.use("kexat-courier", "ureq")
        self.trees = {"tree-kexatd.txt": "kexatd v0.0.0\nkexat-crypto v0.0.0\n"}
        found = self.judge()
        self.assertStatus(found["b1"], "INCONCLUSIVE", "positive control")
        self.assertStatus(found["b2"], "INCONCLUSIVE", "libsqlite3-sys")

    def test_an_executable_that_resolves_banned_crates(self):
        for exe, banned in (*BANNED.items(), ("kexat-uninstall", "subtle")):
            with self.subTest(exe=exe):
                self.setUp()
                self.add("argon2", "0.5.3")
                for name in banned.split():
                    self.use(exe, name)
                line = self.judge()["b2"]
                self.assertStatus(line, "FAIL")
                self.assertEqual(line[17:], "; ".join(f"{exe} resolves {name}" for name in banned.split()))

    def test_the_list_is_the_list_of_the_workspace(self):
        lines = (HERE / "Cargo.toml").read_text(encoding="utf-8").split("[workspace.dependencies]\n")[1].splitlines()
        listed = {}
        for line in lines:
            name, version, features = re.fullmatch(r'(\S+) = \{ version = "=(\S+)", default-features = false(?:, features = \[(.+)\])? \}', line).groups()
            listed[name] = (version, set(re.findall('"([^"]+)"', features or "")))
        self.assertEqual(analyse.ALLOWED, listed)

    def test_an_empty_graph_is_never_a_pass(self):
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            analyse.check_direct([], [])
            analyse.check_pins([], "")
        self.assertNotRegex(printed.getvalue(), "(?m)^PASS")
        report = dict(conclusion="success", vetted_fully=[], vetted_partially=[], vetted_with_exemptions=[])
        self.assertEqual(analyse.judge_vet(report, [], [])[0], "INCONCLUSIVE")

    def test_source_and_checksum_are_compared_whole(self):
        edits = (
            (analyse.CRATES_IO, analyse.CRATES_IO + ".evil"),
            (analyse.CRATES_IO, "git+https://example.invalid/age"),
            ('checksum = "', 'checksum = "x'),
            ("checksum", "other"),
        )
        for old, new in edits:
            with self.subTest(new=new):
                self.setUp()
                self.lock_edit = lambda text: text.replace(old, new, 1)
                self.assertStatus(self.judge()["c1"], "FAIL", "age")

    def test_the_lock_file_must_hold_the_graph(self):
        for edit in (lambda text: "", lambda text: text.replace('"0.13.0"', '"0.12.0"')):
            with self.subTest():
                self.setUp()
                self.lock_edit = edit
                self.assertStatus(self.judge()["c1"], "INCONCLUSIVE")

    def test_a_tree_that_is_empty_short_or_malformed_stops_the_script(self):
        for text in ("", "kexatd v0.0.0\n", "kexatd v0.0.0\nkexat-crypto v0.0.0\nerror: something\n"):
            with self.subTest(text=text):
                self.setUp()
                self.trees = {"tree-kexatd.txt": text}
                self.judge()
                self.assertTrue(self.stopped)
                self.assertEqual(self.lines, [])

    def test_counts_that_do_not_fit_together(self):
        def mac(packages):
            return {"metadata-macos.json": json.dumps({**self.metadata(("mac",)), "packages": packages})}

        cases = {
            "a listed crate in no executable": lambda: {"tree-kexatd.txt": self.tree("kexatd").replace("age v0.13.0\n", "")},
            "a crate of an executable not in the workspace": lambda: {"tree-workspace.txt": self.tree(*LOCAL).replace("cc v1.0.0\n", "")},
            "a crate of the workspace not in the graph": lambda: {"tree-workspace.txt": self.tree(*LOCAL) + "stranger v1.0.0\n"},
            "no build-time code": lambda: {"metadata-macos.json": '{"packages": [], "resolve": {"nodes": []}}'},
            "build-time code of macOS only": lambda: mac(
                [{**p, "targets": [{"kind": ["custom-build"]}]} if p["name"] == "age" else p for p in self.packages.values()]),
        }
        for what, files in cases.items():
            with self.subTest(what=what):
                self.setUp()
                self.trees = files()
                self.assertStatus(self.judge()["g1"], "INCONCLUSIVE")

    def test_every_crate_that_runs_at_build_time_is_listed(self):
        for name in ("derive", "quote", "ident"):
            self.add(name, "1.0.0", "proc-macro" if name == "derive" else "lib")
        for user, used in (("zeroize", "derive"), ("derive", "quote"), ("quote", "ident")):
            self.use(user, used)
        # A crate that build-time code reaches only as a dev dependency does not run at build time.
        self.add("tested", "1.0.0")
        self.use("quote", "tested", "dev")
        self.assertStatus(self.judge()["e1"], "INCONCLUSIVE", "listed above")
        listed = sorted(line[17:].split(" (")[0] for line in self.lines if line.startswith("NOTE         e1"))
        self.assertEqual(listed, [
            "build script: libsqlite3-sys 1.0.0", "proc macro: derive 1.0.0", "proc macro: i18n-embed-fl 1.0.0",
            "used at build time: cc 1.0.0", "used at build time: ident 1.0.0", "used at build time: quote 1.0.0",
        ])

    def test_a_failed_control_of_the_build_time_list(self):
        cc = ("libsqlite3-sys", "cc", "build", "mac")
        changes = (
            lambda: self.packages["libsqlite3-sys"].update(targets=[]),
            lambda: self.packages["i18n-embed-fl"].update(targets=[]),
            lambda: self.edges.remove(cc),
            lambda: self.edges.__setitem__(self.edges.index(cc), (*cc[:3], "other")),
        )
        for number, change in enumerate(changes):
            with self.subTest(number=number):
                self.setUp()
                change()
                self.assertStatus(self.judge()["e1"], "INCONCLUSIVE", "a positive control was not found")

    def test_text_of_a_crate_cannot_add_a_result_line(self):
        self.packages["age"]["license"] = "MIT\nPASS         z9  forged"
        self.judge()
        self.assertFalse([line for line in self.lines if re.match("PASS +z9", line)])


class Vet(Graph):
    def test_a_violation_names_the_crate_and_no_count(self):
        self.vet = json.dumps({"conclusion": "fail (violation)", "violations": {"age:0.13.0": []}})
        line = self.judge()["d6"]
        self.assertStatus(line, "FAIL", "age:0.13.0")
        self.assertNotIn("unaudited", line)

    def test_unaudited_crates_are_counted_and_named(self):
        self.vet = json.dumps({"conclusion": "fail (vetting)", "failures": [{"name": "age", "version": "0.13.0"}]})
        self.assertStatus(self.judge()["d6"], "FAIL", "1 of 16 crates unaudited")
        self.assertEqual(len(self.note("unaudited: age 0.13.0")), 1)

    def test_a_store_line_that_weakens_the_check(self):
        cases = (
            ("config.toml", "[policy.kexatd]", "\ncriteria = []\n"),
            ("config.toml", 'default-criteria = "safe-to-run"', "\n"),
            ("config.toml", "[[exemptions.age]]", '\nversion = "0.13.0"\n'),
            ("config.toml", "[imports.other] # a comment", '\nurl = "https://example.invalid"\n'),
            ("audits.toml", "[[trusted.age]]", "\nuser-id = 1\n"),
            ("audits.toml", "[[wildcard-audits.age]]", "\nuser-id = 1\n"),
            ("audits.toml", "[criteria.easy]", '\nimplies = "safe-to-deploy"\n'),
            ("imports.lock", "publisher.age = []", "\n"),
            ("imports.lock", "[[publisher.age]]", '\nversion = "0.13.0"\n'),
        )
        for name, line, rest in cases:
            with self.subTest(line=line):
                self.setUp()
                self.store[name] += line + rest
                self.assertStatus(self.judge()["d6"], "INCONCLUSIVE")
                self.assertEqual(len(self.note(line)), 1)

    def test_a_store_line_before_the_first_audit(self):
        self.store["audits.toml"] = 'criteria = "safe-to-run"\n' + AUDITS
        self.assertStatus(self.judge()["d6"], "INCONCLUSIVE")
        self.assertEqual(len(self.note("audits.toml line 1: criteria")), 1)

    def test_a_missing_store_file(self):
        del self.store["config.toml"]
        self.assertStatus(self.judge()["d6"], "INCONCLUSIVE")

    def test_a_crate_that_rests_on_an_exemption(self):
        for key in ("vetted_partially", "vetted_with_exemptions"):
            with self.subTest(key=key):
                self.setUp()
                report = dict(conclusion="success", vetted_fully=[], vetted_partially=[], vetted_with_exemptions=[])
                report[key] = [{"name": p["name"], "version": p["version"]} for p in self.packages.values() if p["source"]]
                self.vet = json.dumps(report)
                self.assertStatus(self.judge()["d6"], "INCONCLUSIVE", "exemptions")

    def test_a_report_that_shows_no_audit_is_not_a_pass(self):
        nothing = dict(conclusion="success", vetted_fully=[], vetted_partially=[], vetted_with_exemptions=[])
        unknown = dict(nothing, conclusion="successful", vetted_fully=[
            {"name": p["name"], "version": p["version"]} for p in self.packages.values() if p["source"]])
        for report in ("", "[]", "{}", '{"conclusion": "success"}', json.dumps(unknown), json.dumps(nothing)):
            with self.subTest(report=report):
                self.setUp()
                self.vet = report
                self.assertStatus(self.judge()["d6"], "INCONCLUSIVE")


if __name__ == "__main__":
    unittest.main()
