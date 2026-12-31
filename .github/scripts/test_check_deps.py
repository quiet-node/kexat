"""Tests of check_deps.py. Each case is a small workspace that Cargo reads; none is compiled."""

import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_deps  # noqa: E402

SCRIPT = Path(check_deps.__file__)
PLAN = SCRIPT.parents[2] / "docs/architecture/IMPLEMENTATION_PLAN.md"


class Programs(unittest.TestCase):
    def result(self, crates, outside=()):
        """Run the script on a workspace: {crate: lines of its manifest}. A name that ends in `!` is a program. The packages in `outside` are no members."""
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder, "kexat")
            for crate, lines in crates.items():
                name = crate.rstrip("!")
                self.write(root / "crates" / name, name, "main.rs" if crate.endswith("!") else "lib.rs", lines)
            for name, lines in dict(outside).items():
                self.write(Path(folder, name), name, "lib.rs", lines)
            (root / "Cargo.toml").write_text('[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n')
            subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True, capture_output=True, timeout=60)
            done = subprocess.run([sys.executable, "-I", SCRIPT, "cargo"], cwd=root, capture_output=True, text=True, timeout=60)
            return done.returncode, [line.removeprefix("::error::").strip('"') for line in done.stdout.splitlines()]

    @staticmethod
    def write(folder, name, source, lines):
        (folder / "src").mkdir(parents=True)
        (folder / "src" / source).write_text("fn main() {}\n" if source == "main.rs" else "")
        (folder / "Cargo.toml").write_text(f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n{lines}')

    @staticmethod
    def needs(*names, table="dependencies", folder=".."):
        return f"[{table}]\n" + "".join(f'{name} = {{ path = "{folder}/{name}" }}\n' for name in names)

    def red(self, line, crates, outside=()):
        self.assertEqual(self.result(crates, outside), (1, [line]))

    def green(self, crates, outside=()):
        self.assertEqual(self.result(crates, outside), (0, ["Every program links what its row names."]))

    def test_a_workspace_without_a_program_passes(self):
        self.green({"kexat-types": "", "kexat-store": self.needs("kexat-types")})

    def test_a_program_that_grows_into_its_row_passes(self):
        self.green({"kexat-types": "", "kexat-sys": self.needs("libc", folder="../../.."), "kexatd!": self.needs("kexat-types", "kexat-sys")}, {"libc": ""})

    def test_a_crate_of_kexat_outside_the_row_is_refused(self):
        """Also when another crate brings it in, a build script needs it, or only one platform does."""
        line = "kexat-courier: it links kexat-store, which its row does not name"
        direct, build = self.needs("kexat-types", "kexat-store"), self.needs("kexat-types") + self.needs("kexat-store", table="build-dependencies")
        platform = self.needs("kexat-types") + self.needs("kexat-store", table="target.'cfg(windows)'.dependencies")
        for lines in (direct, build, platform):
            with self.subTest(lines=lines):
                self.red(line, {"kexat-types": "", "kexat-store": "", "kexat-courier!": lines})
        self.red(line, {"kexat-types": "", "kexat-store": "", "kexat-ipc": self.needs("kexat-store"), "kexat-courier!": self.needs("kexat-types", "kexat-ipc")})

    def test_a_package_from_outside_that_a_row_does_not_name_is_refused(self):
        """Only the first package from outside counts: what it needs itself is a matter of the package check."""
        types = {"kexat-types": self.needs("tls", folder="../../.."), "kexat!": self.needs("kexat-types")}
        self.red("kexat: kexat-types brings in tls, which its row does not name", types, {"tls": self.needs("ring"), "ring": ""})
        own = {"kexat-types": "", "kexat-uninstall!": self.needs("kexat-types") + 'libc = { path = "../../../libc" }\n'}
        self.red("kexat-uninstall: kexat-uninstall brings in libc, which its row does not name", own, {"libc": ""})

    def test_a_program_without_the_required_crate_is_refused(self):
        """A development dependency does not count."""
        self.red("kexatd: it does not link kexat-types", {"kexat-types": "", "kexatd!": self.needs("kexat-types", table="dev-dependencies")})

    def test_a_program_without_a_row_is_refused(self):
        self.red("kexat-new, a program of the package kexat-new: section 3.6 has no row for it", {"kexat-types": "", "kexat-new!": self.needs("kexat-types")})
        second = self.needs("kexat-types") + '[[bin]]\nname = "kexat"\npath = "src/main.rs"\n'
        self.red("kexat, a program of the package kexat-uninstall: section 3.6 has no row for it", {"kexat-types": "", "kexat-uninstall!": second})

    def test_another_member_does_not_change_the_graph_of_a_program(self):
        """The store switches on a feature of kexat-sys that brings a package in. The courier does not link the store, so its graph stays without it."""
        system = self.needs("kexat-types") + 'rusqlite = { path = "../../../rusqlite", optional = true }\n[features]\nsqlite = ["dep:rusqlite"]\n'
        store = '[dependencies]\nkexat-sys = { path = "../kexat-sys", features = ["sqlite"] }\n'
        self.green({"kexat-types": "", "kexat-sys": system, "kexat-store": store, "kexat-courier!": self.needs("kexat-sys")}, {"rusqlite": ""})

    def test_a_check_that_cannot_decide_exits_2(self):
        with tempfile.TemporaryDirectory() as folder:
            for words in ([], ["cargo"], ["no-such-program"], ["true"]):
                with self.subTest(words=words):
                    self.assertEqual(subprocess.run([sys.executable, "-I", SCRIPT, *words], cwd=folder, capture_output=True, timeout=60).returncode, 2)
        for tree in ("0 kexat v0.1.0\n2 kexat-types v0.1.0\n", "kexat v0.1.0\n"):
            self.assertRaises(check_deps.CheckError, list, check_deps.check_program("kexat", tree, {"kexat", "kexat-types"}))

    def test_the_rows_are_those_of_the_plan(self):
        section = PLAN.read_text(encoding="utf-8").split("**What each program links.**")[1].split("\n\n")[1]
        rows = [[cell.strip() for cell in line.strip("|").split("|")] for line in section.splitlines()[2:]]
        self.assertEqual([row[0].strip("`") for row in rows], list(check_deps.ROWS))
        for program, crates, outside, _ in rows:
            row = check_deps.ROWS[program.strip("`")]
            with self.subTest(program=program):
                self.assertEqual(set(re.findall(r"`([^`]+)`", crates)), row[0])
                if program == "`kexatd`":
                    self.assertTrue(outside.startswith("The ADR 0045 set, each package only once its group is admitted"))
                    self.assertLessEqual({"libc", "zeroize"}, row[1])
                else:
                    self.assertEqual(set(re.findall(r"`([^`]+)`", outside)), row[1])


if __name__ == "__main__":
    unittest.main()
