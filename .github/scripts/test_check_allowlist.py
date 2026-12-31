"""Tests of check_allowlist.py. Each case changes one thing in a repository that passes."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_allowlist as ca  # noqa: E402

SUM = "a" * 64
CRATES = "registry+https://github.com/rust-lang/crates.io-index"
WAIT = '[registry]\nglobal-min-publish-age = "21 days"\n'
VENDOR = '[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "vendor"\n'
OWN = '[[package]]\nname = "kexat-types"\nversion = "0.1.0"\n'


def package(name, version, source=CRATES, checksum=SUM):
    return f'[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "{source}"\nchecksum = "{checksum}"\n'


def table(heading, *rows):
    return f"## {heading}\n\n| Package | Version | SHA-256 | Key or secret | Reason | Declared licence |\n|---|---|---|---|---|---|\n" + "".join(f"| `{n}` | {v} | `{s}` | no | x | MIT |\n" for n, v, s in rows) + "\n"


GOOD = {
    "Cargo.toml": '[workspace]\nmembers = ["crates/kexat-types"]\nexclude = ["fuzz"]\n',
    "Cargo.lock": "version = 4\n" + OWN + package("zeroize", "1.8.1") + package("wasm-x", "0.1.0"),
    "crates/kexat-types/Cargo.toml": '[package]\nname = "kexat-types"\n[dependencies]\nzeroize = "=1.8.1"\n',
    "fuzz/Cargo.toml": '[workspace]\n[package]\nname = "kexat-fuzz"\n[dependencies]\nkexat-types = { path = "../crates/kexat-types" }\n',
    "fuzz/Cargo.lock": "version = 4\n" + OWN + '[[package]]\nname = "kexat-fuzz"\nversion = "0.0.0"\n' + package("libfuzzer-sys", "0.4.10") + package("zeroize", "1.8.1"),
    "rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\ncomponents = ["clippy"]\n',
    ".cargo/config.toml": WAIT + VENDOR,
    "third_party/ALLOWLIST.md": table("Product", ("zeroize", "1.8.1", SUM)) + table("Never built", ("wasm-x", "0.1.0", SUM)) + table("Test only (fuzz)", ("libfuzzer-sys", "0.4.10", SUM)),
    "experiments/x/Cargo.toml": "[workspace]\n[patch.crates-io]\n",
    "experiments/x/.cargo/config.toml": "[net]\n",
    "vendor/y/rust-toolchain": "nightly",
    **{f"vendor/{name}/Cargo.toml": f'[package]\nname = "{name}"\nversion = "{version}"\nlicense = "MIT"\n' for name, version in (("wasm-x", "0.1.0"), ("zeroize", "1.8.1"), ("libfuzzer-sys", "0.4.10"))},
}


class Allowlist(unittest.TestCase):
    def problems(self, changes):
        with tempfile.TemporaryDirectory() as folder:
            files = {name: text for name, text in (GOOD | changes).items() if text is not None}
            for name, text in files.items():
                path = Path(folder, name)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text)
            return ca.check(Path(folder), sorted(files))

    def red(self, part, changes):
        found = self.problems(changes)
        self.assertTrue(any(part in line for line in found), (part, found))

    def test_green(self):
        self.assertEqual(self.problems({}), [])
        self.assertEqual(self.problems({".cargo/config.toml": WAIT}), [])

    def test_green_before_the_first_package(self):
        gone = dict.fromkeys(("fuzz/Cargo.toml", "fuzz/Cargo.lock", ".cargo/config.toml"))
        self.assertEqual(self.problems(gone | {"Cargo.lock": "version = 4\n" + OWN, "third_party/ALLOWLIST.md": ""}), [])

    def test_a_new_package_of_kexat_needs_only_its_member_line(self):
        """A package in crates/ is Kexat's own once the root manifest names it, and not before."""
        new = {"crates/kexat-new/Cargo.toml": '[package]\nname = "kexat-new"\n', "Cargo.lock": GOOD["Cargo.lock"] + '[[package]]\nname = "kexat-new"\nversion = "0.1.0"\n'}
        self.red("crates/kexat-new/Cargo.toml: no such file", new)
        self.assertEqual(self.problems(new | {"Cargo.toml": GOOD["Cargo.toml"].replace('types"]', 'types", "crates/kexat-new"]')}), [])

    def test_a_copied_package_is_not_one_of_kexat(self):
        """A member counts as Kexat's own only with a name of Kexat, in the folder of that name, and when no outside package has the name."""
        cases = {
            "a copied zeroize": ("crates/zeroize", "zeroize"),
            "a copied zeroize in a folder of Kexat": ("crates/kexat-wipe", "zeroize"),
            "a name of Kexat in another folder": ("crates/wipe", "kexat-wipe"),
            "another folder of Kexat": ("crates/kexat-wipe", "kexat-other"),
            "a name that only begins like Kexat": ("crates/kexatwipe", "kexatwipe"),
            "outside crates/": ("tools/kexat-wipe", "kexat-wipe"),
            "deeper in crates/": ("crates/a/kexat-wipe", "kexat-wipe"),
            "the name of another member": ("crates/kexat-fuzz", "kexat-fuzz"),
        }
        for case, (folder, name) in cases.items():
            with self.subTest(case), self.assertRaises(ca.CheckError):
                self.problems({"Cargo.toml": GOOD["Cargo.toml"].replace('types"]', f'types", "{folder}"]'), f"{folder}/Cargo.toml": f'[package]\nname = "{name}"\n'})
        for name in ("kexat", "kexatd"):
            self.assertEqual(self.problems({"Cargo.toml": GOOD["Cargo.toml"].replace('types"]', f'types", "crates/{name}"]'), f"crates/{name}/Cargo.toml": f'[package]\nname = "{name}"\n'}), [])

    def test_a_package_of_kexat_shares_no_name_with_one_from_outside(self):
        taken = "kexat-types: a package of Kexat has the name"
        self.red(taken, {"third_party/ALLOWLIST.md": GOOD["third_party/ALLOWLIST.md"].replace("| `zeroize` |", f"| `kexat-types` | 9.9.9 | `{SUM}` | no | x | MIT |\n| `zeroize` |", 1)})
        for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
            self.red(taken, {lock: GOOD[lock] + package("kexat-types", "9.9.9")})

    def test_settings_and_toolchain_files(self):
        for name in ("fuzz/.cargo/config.toml", "fuzz/.CARGO/config.toml", ".cargo/config", ".Cargo/Config.toml", "crates/.cargo/CONFIG", "fuzz/rust-toolchain.toml", "rust-toolchain", "crates/Rust-Toolchain"):
            self.red(name, {name: ""})
        for more in ('[build]\nrustc-wrapper = "x"\n', '[env]\nA = "1"\n', "include = 'x.toml'\n" + WAIT, '[source.other]\ndirectory = "x"\n', '[registry]\nglobal-min-publish-age = "0 days"\n'):
            self.red(".cargo/config.toml", {".cargo/config.toml": more if "registry" in more else WAIT + more})
        self.red(".cargo/config.toml", {".cargo/config.toml": WAIT + VENDOR.replace('"vendor"', '"other"')})
        for text in ('[toolchain]\npath = "x"\n', '[toolchain]\nchannel = "stable"\n', '[toolchain]\nchannel = "1.100.1"\npath = "x"\n', '[toolchain]\nchannel = "1.100.1"\n[other]\n'):
            self.red("rust-toolchain.toml", {"rust-toolchain.toml": text})

    def test_manifests(self):
        for key in ("patch.crates-io", "replace"):
            self.red("Cargo.toml", {"Cargo.toml": GOOD["Cargo.toml"] + f"[{key}]\n"})
            self.red("fuzz/Cargo.toml", {"fuzz/Cargo.toml": GOOD["fuzz/Cargo.toml"] + f"[{key}]\n"})
        self.red("third_party/a/Cargo.toml", {"third_party/a/Cargo.toml": "[workspace]\n"})
        self.red("crates/z/Cargo.lock", {"crates/z/Cargo.lock": ""})
        self.red("tools/cargo.toml", {"tools/cargo.toml": ""})

    def test_code_from_other_folders(self):
        """Code of a folder that is no package of Kexat is refused, however a manifest names it."""
        own, name = "crates/kexat-types/Cargo.toml", "Cargo.toml"
        for kind in ("dependencies.a", "dev-dependencies.a", "build-dependencies.a", "build_dependencies.a", "target.'cfg(unix)'.dependencies.a", "target.x86_64-apple-darwin.dev-dependencies.a"):
            for folder in ("../../experiments/x", "../../vendor/y", "../kexat-types/../other", "/tmp/x"):
                with self.subTest(kind=kind, folder=folder):
                    self.red(f"{own}: it takes code from {folder}", {own: GOOD[own] + f'[{kind}]\npath = "{folder}"\n'})
        self.red(f"{name}: it takes code from experiments/x", {name: GOOD[name] + '[workspace.dependencies]\na = { path = "experiments/x" }\n'})
        for members in ('["crates/kexat-types", "experiments/x"]', '["crates/*"]', '["crates/../vendor/y"]', '["crates/none"]', '["crates/kexat-types", "crates/kexat-types"]'):
            with self.subTest(members=members), self.assertRaises(ca.CheckError):
                self.problems({name: GOOD[name].replace('["crates/kexat-types"]', members)})
        self.red(f"{name}: it takes code from experiments/x", {name: GOOD[name] + 'default-members = ["experiments/x"]\n'})
        for path in ("../../experiments/x/a.rs", "src/../../a.rs", "/tmp/a.rs"):
            for text in (f"[lib]\npath = '{path}'\n", *(f"[[{kind}]]\nname = 'a'\npath = '{path}'\n" for kind in ("bin", "test", "bench", "example")), f"[project]\nbuild = '{path}'\n"):
                with self.subTest(text=text):
                    self.red(f"{own}: it takes code from {path}", {own: GOOD[own] + text})
            for build in (f"'{path}'", f"['build.rs', '{path}']"):
                self.red(f"{own}: it takes code from {path}", {own: GOOD[own].replace("[package]\n", f"[package]\nbuild = {build}\n")})
        inside = "[lib]\npath = 'src/a.rs'\n[[bin]]\nname = 'b'\n"
        for build in ("'src/build.rs'", "false", "['a.rs']"):
            self.assertEqual(self.problems({own: GOOD[own].replace("[package]\n", f"[package]\nbuild = {build}\n") + inside}), [])
        self.red(f"{own}: it is the manifest of another workspace", {own: GOOD[own] + "[workspace]\n"})

    def test_lockfiles(self):
        lock = GOOD["Cargo.lock"]
        self.red("syn 2.0.1", {"Cargo.lock": lock + package("syn", "2.0.1")})
        self.red("zeroize 1.8.1", {"Cargo.lock": lock.replace(SUM, "b" * 64, 1)})
        self.red("zeroize 1.8.2", {"Cargo.lock": lock.replace("1.8.1", "1.8.2")})
        self.red("libfuzzer-sys 0.4.10", {"Cargo.lock": lock + package("libfuzzer-sys", "0.4.10")})
        self.red("copied 1.0.0", {"Cargo.lock": lock + '[[package]]\nname = "copied"\nversion = "1.0.0"\n'})
        for source in ("git+https://example.org/x#1", "registry+https://example.org/index"):
            self.red("zeroize 1.8.1", {"Cargo.lock": lock.replace(CRATES, source, 1)})

    def test_licences(self):
        self.red("zeroize 1.8.1", {"vendor/zeroize/Cargo.toml": GOOD["vendor/zeroize/Cargo.toml"].replace("MIT", "GPL-3.0-only")})
        name = "vendor/wasm-x/Cargo.toml"
        self.red("wasm-x 0.1.0", {name: GOOD[name].replace("MIT", "GPL-3.0-only")})
        self.red("wasm-x 0.1.0", {name: GOOD[name].replace('license = "MIT"\n', "")})
        self.red("wasm-x 0.1.0", {name: GOOD[name].replace("0.1.0", "0.2.0")})
        self.red("wasm-x 0.1.0", {name: None})
        self.assertEqual(self.problems({name: None, "vendor/wasm-x-0.1.0/Cargo.toml": GOOD[name]}), [])

    def test_the_lists_come_before_the_lockfile(self):
        without = GOOD["Cargo.lock"].replace(package("wasm-x", "0.1.0"), "")
        self.assertEqual(self.problems({"Cargo.lock": without, "vendor/wasm-x/Cargo.toml": None}), [])
        self.red("wasm-x 0.1.0", {"Cargo.lock": without, "fuzz/Cargo.lock": GOOD["fuzz/Cargo.lock"] + package("wasm-x", "0.1.0"), "vendor/wasm-x/Cargo.toml": None})

    def test_a_file_that_cannot_be_read_stops_the_check(self):
        for name in ("Cargo.lock", "third_party/ALLOWLIST.md"):
            for text in (None, "x" * (ca.CAP_BYTES + 1)):
                with self.assertRaises(ca.CheckError):
                    self.problems({name: text})
        hidden = GOOD["Cargo.lock"] + package("sqlcipher-src", "9.9.9").replace("[[package]]", "[root]")
        for text in ("[[package]", "a = " + "[" * 100000, hidden):
            with self.assertRaises(ca.CheckError):
                self.problems({"Cargo.lock": text})
        with self.assertRaises(ca.CheckError):
            self.build("a v1.0.0\n", {"Cargo.lock": hidden})

    def test_licences_of_packages_that_few_builds_bring_in(self):
        base = GOOD["crates/kexat-types/Cargo.toml"]
        for section in ("dev-dependencies", "target.'cfg(fuzzing)'.dependencies"):
            files = {
                "crates/kexat-types/Cargo.toml": base + f'[{section}]\nrare = "=0.2.0"\n',
                "Cargo.lock": GOOD["Cargo.lock"] + package("rare", "0.2.0"),
                "vendor/rare/Cargo.toml": '[package]\nname = "rare"\nversion = "0.2.0"\nlicense = "MIT"\n',
            }
            files["third_party/ALLOWLIST.md"] = GOOD["third_party/ALLOWLIST.md"].replace("| `zeroize` | 1.8.1 |", f"| `rare` | 0.2.0 | `{SUM}` | no | x | MIT |\n| `zeroize` | 1.8.1 |")
            with self.subTest(section):
                self.assertEqual(self.problems(files), [])
                self.red("rare 0.2.0: its copy in vendor/", files | {"vendor/rare/Cargo.toml": files["vendor/rare/Cargo.toml"].replace("MIT", "GPL-3.0-only")})
                self.red("rare 0.2.0: its copy in vendor/", files | {"vendor/rare/Cargo.toml": None})

    def build(self, tree, changes=None):
        with tempfile.TemporaryDirectory() as folder:
            files = {name: GOOD[name] for name in ("Cargo.lock", "fuzz/Cargo.lock", "third_party/ALLOWLIST.md")} | (changes or {})
            for name, text in files.items():
                path = Path(folder, name)
                path.parent.mkdir(exist_ok=True)
                path.write_text(text)
            return ca.check_build(Path(folder), tree)

    def test_packages_in_a_build(self):
        self.assertEqual(self.build("kexat-types v0.1.0 (/x/crates/kexat-types)\nzeroize v1.8.1\nwasm-x v0.2.0\n\n"), [])
        self.assertEqual(self.build("zeroize v1.8.1\nwasm-x v0.1.0 (proc-macro)\n"), ["wasm-x 0.1.0: it is never to be built, and this build needs it"])
        for text in ("", "error: no such target\n"):
            with self.assertRaises(ca.CheckError):
                self.build(text)

    def test_the_packages_that_build_sqlcipher(self):
        record = next(Path(__file__).resolve().parents[2].glob("docs/adr/0013-*.md")).read_text(encoding="utf-8")
        self.assertEqual(set(ca.SQLCIPHER), {"rusqlite", "libsqlite3-sys", "sqlcipher-src"})
        for name, (version, checksum) in ca.SQLCIPHER.items():
            self.assertRegex(record, rf"(?m)^\| `{name}`[^|]* \| `={version}` \| `{checksum}` \|$")
            for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
                with self.subTest(name=name, lock=lock):
                    self.assertEqual(self.build("a v1.0.0\n", {lock: GOOD[lock] + package(name, version, checksum=checksum)}), [])
                    for other in (package(name, version), package(name, "9.9.9", checksum=checksum), package(name, "9.9.9")):
                        found = self.build("a v1.0.0\n", {lock: GOOD[lock] + other})
                        self.assertEqual(len(found), 1)
                        self.assertIn(f"{lock}: {name} ", found[0])
        never = {"third_party/ALLOWLIST.md": GOOD["third_party/ALLOWLIST.md"].replace("| `wasm-x` | 0.1.0 |", f"| `sqlcipher-src` | 422.0.0 | `{SUM}` | no | x | MIT |\n| `wasm-x` | 0.1.0 |")}
        self.assertEqual(self.build("a v1.0.0\n", never | {"Cargo.lock": GOOD["Cargo.lock"] + package("sqlcipher-src", "422.0.0")}), [])
        self.assertEqual(len(self.build("a v1.0.0\n", never | {"Cargo.lock": GOOD["Cargo.lock"] + package("sqlcipher-src", "422.0.0", checksum="b" * 64)})), 1)

    def test_lists(self):
        self.red("zeroize 1.8.1: it is in the tables Product and Never built, or", {"third_party/ALLOWLIST.md": GOOD["third_party/ALLOWLIST.md"].replace("wasm-x` | 0.1.0", "zeroize` | 1.8.1")})
        with self.assertRaises(ca.CheckError):
            self.problems({"third_party/ALLOWLIST.md": GOOD["third_party/ALLOWLIST.md"].replace("| 1.8.1 |", "| ^1.8 |")})


if __name__ == "__main__":
    unittest.main()
