"""Tests of check_allowlist.py. Each case changes one thing in a repository that passes."""

import itertools
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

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
    more = {"Never built": {"Other licences in its files": "x", "Brought in by": "x"}, "Product": {"Features": "alloc, x-y"}}.get(heading, {})
    head = ("Package", "Version", "SHA-256", "Key or secret", "Reason", "Declared licence", *more)
    lines = [head, ["---"] * len(head), *((f"`{n}`", v, f"`{s}`", "no", "x", "MIT", *more.values()) for n, v, s in rows)]
    head, line, *listed = (f"| {' | '.join(cells)} |\n" for cells in lines)
    return f"\n## {heading}\n\n" + "".join((head, line.replace(" ", ""), *listed))


def lists(rows):
    """The file of the lists with these rows: {heading: (name, version, checksum) of each}."""
    return "# Packages from outside\n\nWords, with `code`.\n" + "".join(table(heading, *rows.get(heading, ())) for heading in ca.LISTED)


GOOD = {
    "Cargo.toml": '[workspace]\nmembers = ["crates/kexat-types"]\nexclude = ["fuzz"]\n',
    "Cargo.lock": "version = 4\n" + OWN + package("zeroize", "1.8.1") + package("wasm-x", "0.1.0"),
    "crates/kexat-types/Cargo.toml": '[package]\nname = "kexat-types"\n[dependencies]\n',
    "fuzz/Cargo.toml": '[workspace]\n[package]\nname = "kexat-fuzz"\n[dependencies]\nkexat-types = { path = "../crates/kexat-types" }\n',
    "fuzz/Cargo.lock": "version = 4\n" + OWN + '[[package]]\nname = "kexat-fuzz"\nversion = "0.0.0"\n' + package("libfuzzer-sys", "0.4.10") + package("zeroize", "1.8.1"),
    "rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\ncomponents = ["clippy"]\n',
    ".cargo/config.toml": WAIT + VENDOR,
    "third_party/ALLOWLIST.md": lists({"Product": [("zeroize", "1.8.1", SUM)], "Never built": [("wasm-x", "0.1.0", SUM)], "Test only (fuzz)": [("libfuzzer-sys", "0.4.10", SUM)]}),
    "experiments/x/Cargo.toml": "[workspace]\n[patch.crates-io]\n",
    "experiments/x/.cargo/config.toml": "[net]\n",
    "vendor/y/rust-toolchain": "nightly",
    **{f"vendor/{name}/Cargo.toml": f'[package]\nname = "{name}"\nversion = "{version}"\nlicense = "MIT"\n' for name, version in (("wasm-x", "0.1.0"), ("zeroize", "1.8.1"), ("libfuzzer-sys", "0.4.10"))},
}


class Allowlist(unittest.TestCase):
    def write(self, folder, changes):
        """Write the files into the folder and return their names."""
        files = {name: text for name, text in (GOOD | changes).items() if text is not None}
        for name, text in files.items():
            path = Path(folder, name)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        return sorted(files)

    def problems(self, changes, links=()):
        with tempfile.TemporaryDirectory() as folder:
            names = self.write(folder, changes)
            for name, target in links:
                Path(folder, name).symlink_to(target) if target else Path(folder, name).mkdir()
            return ca.check(Path(folder), sorted([*names, *(name for name, _ in links)]))

    def red(self, part, changes, links=()):
        found = self.problems(changes, links)
        self.assertTrue(any(part in line for line in found), (part, found))

    def test_green(self):
        self.assertEqual(self.problems({}), [])
        self.assertEqual(self.problems({".cargo/config.toml": WAIT}), [])

    def test_green_before_the_first_package(self):
        gone = dict.fromkeys(("fuzz/Cargo.toml", "fuzz/Cargo.lock"))
        self.assertEqual(self.problems(gone | {"Cargo.lock": "version = 4\n" + OWN, "third_party/ALLOWLIST.md": lists({})}), [])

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
            "a folder of the root": ("kexat-wipe", "kexat-wipe"),
            "a character that no package of Kexat has": ("crates/kexat-wipe_x", "kexat-wipe_x"),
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
        for heading in ca.LISTED:
            self.red(taken, {"third_party/ALLOWLIST.md": lists({heading: [("kexat-types", "9.9.9", SUM)]})})
        for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
            self.red(taken, {lock: GOOD[lock] + package("kexat-types", "9.9.9")})

    def test_the_root_manifest_may_hold_profiles(self):
        self.assertEqual(self.problems({"Cargo.toml": GOOD["Cargo.toml"] + "[profile.release]\noverflow-checks = true\n"}), [])

    def test_settings_and_toolchain_files(self):
        self.assertRaises(ca.CheckError, self.problems, {".cargo/config.toml": None})
        for text in ("", VENDOR):
            self.red(".cargo/config.toml", {".cargo/config.toml": text})
        for name in ("target/debug/a", "Target/a", "target/release/deps/liba.rlib", "fuzz/target/a", "fuzz/Target/debug/a", "target"):
            self.red(f"{name}: no such file is allowed here", {name: ""})
        self.assertEqual(self.problems({"crates/kexat-types/src/target/a.rs": "", "targets.md": ""}), [])
        for name in ("crates/vendor/.cargo/config.toml", "crates/experiments/rust-toolchain", "fuzz/vendor/Cargo.toml", "crates/Cargo.lock", "fuzz/.CARGO/config.toml", ".cargo/config", ".Cargo/Config.toml", "crates/.cargo/CONFIG", "fuzz/rust-toolchain.toml", "rust-toolchain", "crates/Rust-Toolchain"):
            self.red(name, {name: ""})
        for more in ('[build]\nrustc-wrapper = "x"\n', '[env]\nA = "1"\n', "include = 'x.toml'\n" + WAIT, "paths = ['x']\n" + WAIT, '[source.other]\ndirectory = "x"\n', '[registry]\nglobal-min-publish-age = "0 days"\n'):
            self.red(".cargo/config.toml", {".cargo/config.toml": more if "registry" in more else WAIT + more})
        self.red(".cargo/config.toml", {".cargo/config.toml": WAIT + VENDOR.replace('"vendor"', '"other"')})
        for text in ('[toolchain]\nchannel = "1.100"\n', '[toolchain]\nchannel = "1.100.1-x"\n', '[toolchain]\nchannel = "x1.100.1"\n', '[toolchain]\nchannel = "1.100.1"\nother = "x"\n', '[toolchain]\npath = "x"\n', '[toolchain]\nchannel = "stable"\n', '[toolchain]\nchannel = "1.100.1"\npath = "x"\n', '[toolchain]\nchannel = "1.100.1"\n[other]\n'):
            self.red("rust-toolchain.toml", {"rust-toolchain.toml": text})
        start = '[toolchain]\nchannel = "1.100.1"\n'
        for key in ("components", "targets"):
            for value in ('"clippy"', "true", "{}", "[1]", '["a", ["b"]]', '["../x"]', '["a b"]', '[""]', '["a\\n"]'):
                with self.subTest(key=key, value=value):
                    self.red("rust-toolchain.toml", {"rust-toolchain.toml": f"{start}{key} = {value}\n"})
        for value in ('"other"', '"/tmp/x"', "[]", "1", '["minimal"]'):
            self.red("rust-toolchain.toml", {"rust-toolchain.toml": f"{start}profile = {value}\n"})
        for profile in ("minimal", "default", "complete"):
            self.assertEqual(self.problems({"rust-toolchain.toml": f'{start}profile = "{profile}"\ncomponents = ["rust-src"]\ntargets = ["x86_64-apple-darwin", "wasm32-wasip1"]\n'}), [])

    def test_a_link_or_a_submodule_is_no_file(self):
        """A link brings in names that git does not list, here the settings file of an experiment. So does a submodule, which is one name to git and a folder on the disk."""
        self.red("a.toml: it is no regular file", {}, [("a.toml", "Cargo.toml")])
        self.red("crates/other: it is no regular file", {}, [("crates/other", None)])
        self.red(".cargo: it is no regular file", {".cargo/config.toml": None}, [(".cargo", "experiments/x/.cargo")])
        self.red("docs: it is no regular file", {}, [("docs", "third_party")])
        self.red("vendor: it is no regular file", {name: None for name in GOOD if name.startswith("vendor/")}, [("vendor", "experiments")])
        self.assertEqual(self.problems({}, [("experiments/link", "x")]), [])

    def test_manifests(self):
        for name in ("Cargo.toml", "fuzz/Cargo.toml", "crates/kexat-types/Cargo.toml"):
            for key in ("patch", "replace", "project", "cargo-features", "dev_dependencies", "badges"):
                self.red(f"{name}: the key {key} is not one", {name: f"{key} = {{}}\n{GOOD[name]}"})
        for name in ("fuzz/Cargo.toml", "crates/kexat-types/Cargo.toml"):
            for key in ("workspace = '../experiments/x'", "links = 'x'", "metabuild = ['x']", "include = ['x']", "forced-target = 'x'", "im-a-teapot = true"):
                self.red(f"{name}: the key {key.split()[0]} is not one", {name: GOOD[name].replace("[package]\n", f"[package]\n{key}\n")})
        for key in ("package", "features", "lints", "dependencies", "dev-dependencies", "build-dependencies", "target", "lib", "bin", "test", "bench", "example"):
            self.red(f"Cargo.toml: the key {key} is not one", {"Cargo.toml": f"{key} = {'[]' if key in ('bin', 'test', 'bench', 'example') else '{}'}\n{GOOD['Cargo.toml']}"})
        for name in ("Cargo.toml", "fuzz/Cargo.toml"):
            for key in ("dev-dependencies", "build_dependencies", "target.x.dependencies", "metadata.vet", "members-x"):
                with self.subTest(name=name, key=key):
                    self.red(f"{name}: the key workspace.{key.split('.')[0]} is not one", {name: f"{GOOD[name]}[workspace.{key}]\n"})
            self.assertEqual(self.problems({name: GOOD[name] + "[workspace.package]\nedition = '2024'\n[workspace.lints.rust]\n[workspace.dependencies]\n"}), [])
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
        for key in ("members", "default-members"):
            self.red("fuzz/Cargo.toml: it takes code from ../experiments/x", {"fuzz/Cargo.toml": GOOD["fuzz/Cargo.toml"].replace("[workspace]\n", f'[workspace]\n{key} = ["../experiments/x"]\n')})
        for path in ("../../experiments/x/a.rs", "src/../../a.rs", "/tmp/a.rs"):
            for text in (f"[lib]\npath = '{path}'\n", *(f"[[{kind}]]\nname = 'a'\npath = '{path}'\n" for kind in ("bin", "test", "bench", "example"))):
                with self.subTest(text=text):
                    self.red(f"{own}: it takes code from {path}", {own: GOOD[own] + text})
            for build in (f"'{path}'", f"['build.rs', '{path}']"):
                self.red(f"{own}: it takes code from {path}", {own: GOOD[own].replace("[package]\n", f"[package]\nbuild = {build}\n")})
        inside = "[lib]\npath = 'src/a.rs'\n[[bin]]\nname = 'b'\n"
        for build in ("'src/build.rs'", "false", "['a.rs']"):
            self.assertEqual(self.problems({own: GOOD[own].replace("[package]\n", f"[package]\nbuild = {build}\n") + inside}), [])
        self.red(f"{own}: it is the manifest of another workspace", {own: GOOD[own] + "[workspace]\n"})

    def test_the_packages_that_a_crate_may_name(self):
        """A crate names a package from outside only where the table lets it, however the manifest writes the name."""
        crate, top = "crates/kexat-sys/Cargo.toml", "Cargo.toml"
        lock = GOOD["Cargo.lock"] + '[[package]]\nname = "kexat-sys"\nversion = "0.1.0"\n'
        members = {top: GOOD[top].replace("]\nexclude", ', "crates/kexat-sys"]\nexclude'), "Cargo.lock": lock}

        def manifest(text, shared=""):
            return members | {top: members[top] + shared, crate: '[package]\nname = "kexat-sys"\n' + text}

        described = '[workspace.dependencies]\nzeroize = "=1.8.1"\nz = { package = "hmac", version = "=0.13.0" }\n'
        for text in (
            '[dependencies]\nzeroize = "=1.8.1"\n',
            '[dependencies]\nz = { package = "zeroize", version = "=1.8.1" }\n',
            "[target.'cfg(unix)'.dependencies]\nzeroize = '=1.8.1'\n",
            "[dependencies]\nzeroize.workspace = true\n",
            '[dependencies]\nlibc = "=0.2.191"\n',
            '[dependencies]\nkexat-types = { path = "../kexat-types" }\n',
        ):
            with self.subTest(text=text):
                self.assertEqual(self.problems(manifest(text, described)), [])
        for text, named, kind in (
            ('[dependencies]\nhmac = "=0.13.0"\n', "hmac", "dependencies"),
            ('[dev-dependencies]\nzeroize = "=1.8.1"\n', "zeroize", "dev-dependencies"),
            ('[build-dependencies]\nzeroize = "=1.8.1"\n', "zeroize", "build-dependencies"),
            ('[build_dependencies]\nzeroize = "=1.8.1"\n', "zeroize", "build-dependencies"),
            ("[target.'cfg(unix)'.dependencies]\nhmac = '=0.13.0'\n", "hmac", "dependencies"),
            ("[target.x.dev-dependencies]\nzeroize = '=1.8.1'\n", "zeroize", "dev-dependencies"),
            ('[dependencies]\nzeroize = { package = "hmac", version = "=0.13.0" }\n', "hmac", "dependencies"),
            ("[dependencies]\nz.workspace = true\n", "hmac", "dependencies"),
            ("[dev-dependencies]\nzeroize.workspace = true\n", "zeroize", "dev-dependencies"),
            ("[dependencies]\nnone.workspace = true\n", "none", "dependencies"),
        ):
            with self.subTest(text=text):
                self.red(f"{crate}: it may not name {named} under {kind}", manifest(text, described))
        # Cargo takes the entry of the workspace for `true` only. It refuses `false`, and for a value that is no boolean it builds the package that the manifest itself names.
        for value in ('"true"', '""', "1", "0", "1.0", "false", "[true]", "{}"):
            for table, kind in (("dependencies", "dependencies"), ("target.x.build_dependencies", "build-dependencies")):
                with self.subTest(value=value, table=table):
                    text = f'[{table}]\nzeroize = {{ workspace = {value}, package = "hmac", version = "=0.13.0" }}\n'
                    self.red(f"{crate}: the key workspace of zeroize under {kind} may only be true", manifest(text, described))
        for more in ("dev-dependencies", "build_dependencies", "target.x.dependencies"):
            with self.subTest(more=more):
                shared = f'[workspace.dependencies]\nzeroize = {{ package = "hmac", version = "=0.13.0" }}\n[workspace.{more}]\nzeroize = "=1.8.1"\n'
                self.red(f"{crate}: it may not name hmac under dependencies", manifest("[dependencies]\nzeroize.workspace = true\n", shared))
        tests, name = "crates/kexat-known-answers", "crates/kexat-types/Cargo.toml"
        with_tests = {top: GOOD[top].replace("]\nexclude", f', "{tests}"]\nexclude'), f"{tests}/Cargo.toml": '[package]\nname = "kexat-known-answers"\n'}
        self.assertEqual(self.problems(with_tests), [])
        parts = {f"{tests}/{file}": "" for file in ("src/lib.rs", "tests/known_answers/main.rs", "tests/known_answers/a/b.rs", "tests/known_answers/a.txt")}
        self.assertEqual(self.problems(with_tests | parts), [])
        for file in ("examples/seal.rs", "benches/seal.rs", "src/main.rs", "src/bin/seal.rs", "src/seal.rs", "build.rs", "tests/seal.rs", "tests/known_answers.rs"):
            with self.subTest(file=file):
                self.red(f"{tests}/{file}: kexat-known-answers has only", with_tests | {f"{tests}/{file}": ""})
        for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
            text = GOOD[name].replace("[dependencies]\n", f'[{kind}]\nk = {{ package = "kexat-known-answers", path = "../kexat-known-answers" }}\n')
            self.red(f"{name}: it may not name kexat-known-answers under {kind}", with_tests | {name: text})
        for name in ("crates/kexat-types/Cargo.toml", "fuzz/Cargo.toml"):
            self.red(f"{name}: it may not name zeroize under dependencies", {name: GOOD[name] + 'zeroize = "=1.8.1"\n'})
        self.red("fuzz/Cargo.toml: it may not name hmac under dependencies", {"fuzz/Cargo.toml": GOOD["fuzz/Cargo.toml"].replace("[workspace]\n", "[workspace.dependencies]\nz = { package = 'hmac' }\n") + "z.workspace = true\n"})

    def test_the_crate_for_tests_names_its_packages_for_its_test_only(self):
        manifest, lock = "crates/kexat-known-answers/Cargo.toml", GOOD["Cargo.lock"] + '[[package]]\nname = "kexat-known-answers"\nversion = "0.1.0"\n'
        packages = ("chacha20poly1305", "cipher", "hkdf", "hmac", "poly1305", "sha2", "zeroize")

        def files(text):
            return {"Cargo.toml": GOOD["Cargo.toml"].replace("]\nexclude", ', "crates/kexat-known-answers"]\nexclude'), "Cargo.lock": lock, manifest: '[package]\nname = "kexat-known-answers"\n' + text}

        self.assertEqual(self.problems(files("[dev-dependencies]\n" + "".join(f'{name} = "=1.0.0"\n' for name in packages))), [])
        for kind, name in (*(("dependencies", name) for name in packages), *(("build-dependencies", name) for name in packages), *(("dev-dependencies", name) for name in ("getrandom", "libc", "subtle"))):
            with self.subTest(kind=kind, name=name):
                self.red(f"{manifest}: it may not name {name} under {kind}", files(f'[{kind}]\n{name} = "=1.0.0"\n'))
        for kind in ("dependencies", "dev-dependencies"):
            self.red(f"{manifest}: it may not name kexat-types under {kind}", files(f'[{kind}]\nkexat-types = {{ path = "../kexat-types" }}\n'))

    def test_the_packages_that_a_workspace_may_describe(self):
        """The root manifest and that of the fuzz package describe only what a manifest of their own workspace may name."""
        tests = "crates/kexat-known-answers"
        members = {"Cargo.toml": GOOD["Cargo.toml"].replace("]\nexclude", f', "{tests}"]\nexclude'), f"{tests}/Cargo.toml": '[package]\nname = "kexat-known-answers"\n'}
        members["Cargo.lock"] = GOOD["Cargo.lock"] + '[[package]]\nname = "kexat-known-answers"\nversion = "0.1.0"\n'
        for top, up, fine, wrong in (("Cargo.toml", "", ("libc", "hmac"), ("libfuzzer-sys", "p256")), ("fuzz/Cargo.toml", "../", ("libfuzzer-sys",), ("libc", "hmac", "p256"))):
            def described(entry, top=top):
                return members | {top: (GOOD | members)[top] + f"[workspace.dependencies]\n{entry}\n"}

            for entry in (*(f'{name} = "=1.0.0"' for name in fine), f'a = {{ package = "{fine[0]}", version = "=1.0.0" }}', f'kexat-types = {{ path = "{up}crates/kexat-types" }}'):
                with self.subTest(top=top, entry=entry):
                    self.assertEqual(self.problems(described(entry)), [])
            for entry, name in (
                *((f'{name} = "=1.0.0"', name) for name in wrong),
                *((f'{fine[0]} = {{ package = "{name}", version = "=1.0.0" }}', name) for name in wrong),
                (f'kexat-known-answers = {{ path = "{up}{tests}" }}', "kexat-known-answers"),
                (f'a = {{ package = "kexat-known-answers", path = "{up}{tests}" }}', "kexat-known-answers"),
            ):
                with self.subTest(top=top, entry=entry):
                    self.red(f"{top}: it may not name {name} under workspace.dependencies", described(entry))
        self.red("Cargo.toml: it may not name zeroize under dependencies", {"Cargo.toml": GOOD["Cargo.toml"] + '[dependencies]\nzeroize = "=1.8.1"\n'})

    def test_the_fuzz_package_names_only_the_crate_that_its_targets_call(self):
        """It gets no other row by taking the name of a crate."""
        name = "fuzz/Cargo.toml"
        self.assertEqual(self.problems({name: GOOD[name] + 'libfuzzer-sys = "=0.4.10"\n'}), [])
        for text, kind in (("[dev-dependencies]\n", "dev-dependencies"), ("[build-dependencies]\n", "build-dependencies")):
            self.red(f"{name}: it may not name libfuzzer-sys under {kind}", {name: GOOD[name] + text + 'libfuzzer-sys = "=0.4.10"\n'})
        for name, allowed in (("kexat-crypto", ca.MAY_NAME["crates/kexat-crypto"]), ("kexat-sys", ca.MAY_NAME["crates/kexat-sys"])):
            for package_name in sorted(allowed["dependencies"]):
                with self.subTest(name=name, package_name=package_name):
                    files = {file: GOOD[file].replace("kexat-fuzz", name) for file in ("fuzz/Cargo.toml", "fuzz/Cargo.lock")}
                    files["fuzz/Cargo.toml"] += f'{package_name} = "=1.0.0"\n'
                    self.red(f"fuzz/Cargo.toml: it may not name {package_name} under dependencies", files)

    def test_the_rows_are_those_of_the_records(self):
        """The rows of ADR 0045 that are accepted: the amendment on admission in groups, items 5 and 8, for `libc` the amendment on the calls of the secret buffer, and for the crate for tests only its own amendment. The fuzz package has its row from ADR 0054."""
        packages = {"chacha20poly1305", "cipher", "getrandom", "hkdf", "hmac", "poly1305", "sha2", "subtle", "zeroize"}
        self.assertEqual(ca.MAY_NAME, {
            "crates/kexat-crypto": {"dependencies": packages},
            "crates/kexat-known-answers": {"dev-dependencies": packages - {"getrandom", "subtle"}},
            "crates/kexat-sys": {"dependencies": {"libc", "zeroize"}},
            "fuzz": {"dependencies": {"libfuzzer-sys"}},
        })

    def test_lockfiles(self):
        lock = GOOD["Cargo.lock"]
        self.red("syn 2.0.1", {"Cargo.lock": lock + package("syn", "2.0.1")})
        self.red("zeroize 1.8.1", {"Cargo.lock": lock.replace(SUM, "b" * 64, 1)})
        self.red("zeroize 1.8.2", {"Cargo.lock": lock.replace("1.8.1", "1.8.2")})
        self.red("libfuzzer-sys 0.4.10", {"Cargo.lock": lock + package("libfuzzer-sys", "0.4.10")})
        self.red("copied 1.0.0", {"Cargo.lock": lock + '[[package]]\nname = "copied"\nversion = "1.0.0"\n'})
        self.red("fuzz/Cargo.lock: syn 2.0.1", {"fuzz/Cargo.toml": None, "fuzz/Cargo.lock": GOOD["fuzz/Cargo.lock"] + package("syn", "2.0.1")})
        self.assertRaises(ca.CheckError, self.problems, {"fuzz/Cargo.lock": None})
        for more in ("[metadata]\n", "[patch]\n", "[[patch.unused]]\nname = 'a'\n"):
            self.assertRaises(ca.CheckError, self.problems, {"Cargo.lock": lock + more})
        self.red("Cargo.lock: kexat-fuzz 0.0.0", {"Cargo.lock": lock + '[[package]]\nname = "kexat-fuzz"\nversion = "0.0.0"\n'})
        for source in ("git+https://example.org/x#1", "registry+https://example.org/index", CRATES + "/", "sparse+https://index.crates.io/"):
            self.red("zeroize 1.8.1", {"Cargo.lock": lock.replace(CRATES, source, 1)})

    def test_licences(self):
        self.red("zeroize 1.8.1", {"vendor/zeroize/Cargo.toml": GOOD["vendor/zeroize/Cargo.toml"].replace("MIT", "GPL-3.0-only")})
        only_test = "vendor/libfuzzer-sys/Cargo.toml"
        self.red("libfuzzer-sys 0.4.10: its copy", {only_test: GOOD[only_test].replace("MIT", "GPL-3.0-only")})
        self.red("libfuzzer-sys 0.4.10: its copy", {only_test: None})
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
            self.build("kexat-types v0.1.0 []\n", {"Cargo.lock": hidden})
        with self.assertRaises(ca.CheckError):
            self.build("kexat-types v0.1.0 []\n", {"Cargo.lock": None})

    def test_a_value_of_the_wrong_kind_stops_the_check(self):
        """The error names the file."""
        member = "crates/kexat-types/Cargo.toml"
        cases = {
            "Cargo.toml": ("workspace = 1", "[workspace]\nmembers = 'x'", "[workspace]\nmembers = [1]", GOOD["Cargo.toml"] + "default-members = [1]", GOOD["Cargo.toml"] + "dependencies = 1"),
            member: ("package = 1", "[package]\nname = 1", *(GOOD[member] + text for text in ("[target]\nx = 1", "[target.x]\ndependencies = 1", "[dependencies.a]\npath = 1", "[lib]\npath = 1", "[[lib]]", "[bin]", "[[bin]]\npath = 1"))),
            "Cargo.lock": ("package = 1", "package = [1]", *(f"[[package]]\n{key} = []" for key in ("name", "version", "source", "checksum"))),
            "rust-toolchain.toml": ("toolchain = 1",),
            "vendor/zeroize/Cargo.toml": ("package = 1",),
        }
        for name, texts in cases.items():
            for text in texts:
                with self.subTest(name=name, text=text), self.assertRaisesRegex(ca.CheckError, f"^{name}: "):
                    self.problems({name: text})

    def run_script(self, folder, *arguments, tree=""):
        result = subprocess.run([sys.executable, "-I", ca.__file__, *arguments], cwd=folder, input=tree, capture_output=True, text=True, timeout=60)
        return result.returncode, result.stdout

    def test_the_exit_code(self):
        """The script runs as in CI: on what git tracks, and with the output of `cargo tree` on standard input."""
        with tempfile.TemporaryDirectory() as folder:
            self.write(folder, {})
            for command in (("init", "-q"), ("add", "-A")):
                subprocess.run(["git", *command], cwd=folder, check=True, timeout=60)
            passed = (0, "Allowlist check passed.\n")
            self.assertEqual(self.run_script(folder), passed)
            self.assertEqual(self.run_script(folder, "build", tree="zeroize v1.8.1 [alloc,x-y]\n"), passed)
            self.assertEqual(self.run_script(folder, "build", tree="wasm-x v0.1.0 []\n"), (1, '::error::"wasm-x 0.1.0: it is never to be built, and this build needs it"\n'))
            for arguments, tree, error in ((["build"], "", "cargo tree printed nothing"), (["build"], "kexat-types v0.1.0 []\n" * (ca.CAP_BYTES // 22 + 1), "the output of cargo tree is larger than"), (["other"], "", "usage: ")):
                code, output = self.run_script(folder, *arguments, tree=tree)
                self.assertEqual((code, output[:len(error) + 10]), (2, f'::error::"{error}'))
            Path(folder, "Cargo.lock").write_text(GOOD["Cargo.lock"] + package("syn", "2.0.1"))
            self.assertEqual(self.run_script(folder), (1, '::error::"Cargo.lock: syn 2.0.1 is on no list with this source and checksum"\n'))
            Path(folder, "Cargo.toml").write_text("workspace = 1")
            self.assertEqual(self.run_script(folder), (2, '::error::"Cargo.toml: workspace holds a value of the wrong kind"\n'))

    def test_licences_of_packages_that_few_builds_bring_in(self):
        base = GOOD["crates/kexat-types/Cargo.toml"]
        for section in ("dev-dependencies", "target.'cfg(fuzzing)'.dependencies"):
            files = {
                "crates/kexat-types/Cargo.toml": base + f'[{section}]\nrare = "=0.2.0"\n',
                "Cargo.lock": GOOD["Cargo.lock"] + package("rare", "0.2.0"),
                "vendor/rare/Cargo.toml": '[package]\nname = "rare"\nversion = "0.2.0"\nlicense = "MIT"\n',
            }
            files["third_party/ALLOWLIST.md"] = GOOD["third_party/ALLOWLIST.md"].replace("| `zeroize` | 1.8.1 |", f"| `rare` | 0.2.0 | `{SUM}` | no | x | MIT | none |\n| `zeroize` | 1.8.1 |")
            allowed = {"crates/kexat-types": {"dependencies": {"rare"}, "dev-dependencies": {"rare"}}}
            with self.subTest(section), mock.patch.dict(ca.MAY_NAME, allowed):
                self.assertEqual(self.problems(files), [])
                self.red("rare 0.2.0: its copy in vendor/", files | {"vendor/rare/Cargo.toml": files["vendor/rare/Cargo.toml"].replace("MIT", "GPL-3.0-only")})
                self.red("rare 0.2.0: its copy in vendor/", files | {"vendor/rare/Cargo.toml": None})

    def build(self, tree, changes=None):
        with tempfile.TemporaryDirectory() as folder:
            files = {name: GOOD[name] for name in ("Cargo.lock", "fuzz/Cargo.lock", "third_party/ALLOWLIST.md")} | (changes or {})
            for name, text in files.items():
                if text is None:
                    continue
                path = Path(folder, name)
                path.parent.mkdir(exist_ok=True)
                path.write_text(text)
            return ca.check_build(Path(folder), tree)

    def test_packages_in_a_build(self):
        self.assertEqual(self.build("kexat-types v0.1.0 (/x/crates/kexat-types) [std]\nzeroize v1.8.1 [x-y,alloc]\n\nzeroize v1.8.1 [alloc,x-y] (*)\n"), [])
        self.assertEqual(self.build("zeroize v1.8.1 [alloc,x-y]\nwasm-x v0.1.0 (proc-macro) []\n"), ["wasm-x 0.1.0: it is never to be built, and this build needs it"])
        for text in ("", "error: no such target\n", "zeroize v1.8.1\n", "zeroize v1.8.1 feature [alloc,x-y]\n", "zeroize v1.8.1 (proc-macro) x []\n", "zeroize v1.8.1 [alloc,x-y] and more\n"):
            with self.assertRaises(ca.CheckError):
                self.build(text)

    def test_the_features_of_a_build(self):
        """A package passes with exactly the features of its row. The same package can stand in the output twice, with other features for a build script."""
        for features in ("alloc", "alloc,x-y,z", ""):
            with self.subTest(features=features):
                self.assertEqual(self.build(f"zeroize v1.8.1 [alloc,x-y]\nzeroize v1.8.1 [{features}]\n"), [f"zeroize 1.8.1: this build gives it the features {features or 'none'}, and its row under Product names others"])
        none = {"third_party/ALLOWLIST.md": GOOD["third_party/ALLOWLIST.md"].replace("alloc, x-y", "none")}
        self.assertEqual(self.build("zeroize v1.8.1 []\n", none), [])
        self.assertEqual(len(self.build("zeroize v1.8.1 [alloc]\n", none)), 1)

    def test_a_package_without_a_row_in_a_build(self):
        """Neither another version nor a package that only the fuzz package may use has a row under Product."""
        for name, version in (("zeroize", "1.8.2"), ("libfuzzer-sys", "0.4.10"), ("other", "1.0.0")):
            with self.subTest(name=name):
                self.assertEqual(self.build(f"{name} v{version} []\n"), [f"{name} {version}: this build needs it, and it has no row under Product"])

    def test_the_packages_that_build_sqlcipher(self):
        record = next(Path(__file__).resolve().parents[2].glob("docs/adr/0013-*.md")).read_text(encoding="utf-8")
        self.assertEqual(set(ca.SQLCIPHER), {"rusqlite", "libsqlite3-sys", "sqlcipher-src"})
        for name, (version, checksum) in ca.SQLCIPHER.items():
            self.assertRegex(record, rf"(?m)^\| `{name}`[^|]* \| `={version}` \| `{checksum}` \|$")
            for lock in ("Cargo.lock", "fuzz/Cargo.lock"):
                with self.subTest(name=name, lock=lock):
                    self.assertEqual(self.build("kexat-types v0.1.0 []\n", {lock: GOOD[lock] + package(name, version, checksum=checksum)}), [])
                    for other in (package(name, version), package(name, "9.9.9", checksum=checksum), package(name, "9.9.9"), f'[[package]]\nname = "{name}"\nversion = "9.9.9"\n'):
                        found = self.build("kexat-types v0.1.0 []\n", {lock: GOOD[lock] + other})
                        self.assertEqual(len(found), 1)
                        self.assertIn(f"{lock}: {name} ", found[0])
        never = {"third_party/ALLOWLIST.md": GOOD["third_party/ALLOWLIST.md"].replace("| `wasm-x` | 0.1.0 |", f"| `sqlcipher-src` | 422.0.0 | `{SUM}` | no | x | MIT | x | x |\n| `wasm-x` | 0.1.0 |")}
        self.assertEqual(self.build("kexat-types v0.1.0 []\n", never | {"Cargo.lock": GOOD["Cargo.lock"] + package("sqlcipher-src", "422.0.0")}), [])
        self.assertEqual(len(self.build("kexat-types v0.1.0 []\n", never | {"Cargo.lock": GOOD["Cargo.lock"] + package("sqlcipher-src", "422.0.0", checksum="b" * 64)})), 1)

    def test_the_file_of_the_lists_has_one_exact_form(self):
        """Any other form is the one fault that both uses of the lists report, so no row of such a file counts."""
        name, text = "third_party/ALLOWLIST.md", GOOD["third_party/ALLOWLIST.md"]
        row = f"| `syn` | 2.0.1 | `{SUM}` | no | x | MIT | none |\n"
        first = text.index("| `zeroize`")
        head, line = text[:first].split("\n\n")[-1].splitlines()
        cases = {
            "a comment before the row": text[:first] + f"<!--\n{row}-->\n" + text[first:],
            "a comment after the table": text.replace("\n\n## Never", f"\n\n<!--\n{row}-->\n\n## Never"),
            "a comment around every list": f"<!--\n{text}-->\n",
            "a comment around every list, open": f"<!--\n{text}",
            "a tag": text.replace("| no | x |", "| no | <details> |", 1),
            "a code fence": text.replace("\n\n## Never", f"\n\n```\n{row}```\n\n## Never"),
            "a code fence before the lists": text.replace("Words", "```\nWords"),
            "another code fence": text.replace("Words", "~~~\nWords"),
            "no title": text.partition("\n\n")[2],
            "another title": text.replace("# Packages from outside", "# Never built"),
            "no paragraph": text.replace("Words, with `code`.\n\n", ""),
            "a second paragraph": text.replace("Words", "Words.\n\nWords"),
            "a paragraph of two lines": text.replace("Words", "Words\nWords"),
            "a line under the paragraph": text.replace("`code`.\n", "`code`.\n---\n"),
            "a paragraph that is a row": text.replace("Words, with `code`.", row.strip()),
            "a list missing": text.replace(table("Never built", ("wasm-x", "0.1.0", SUM)), ""),
            "an empty line at the end": text + "\n",
            "no end of the last line": text[:-1],
            "an indented row": text[:first] + "    " + row + text[first:],
            "a row without its bars": text[:first] + row.strip("| \n") + "\n" + text[first:],
            "a row after an empty line": text.replace("\n\n## Never", f"\n\n{row}\n## Never"),
            "words after the table": text.replace("\n\n## Never", "\n\nWords.\n\n## Never"),
            "words before the table": text.replace(head, f"Words.\n\n{head}", 1),
            "no line under the names": text.replace(f"{head}\n{line}\n", f"{head}\n", 1),
            "names in another order": text.replace("| Package | Version |", "| Version | Package |", 1),
            "a list of another name": text + table("Others", ("syn", "2.0.1", SUM)),
            "a list of another name with an empty table": text + "\n## Others\n|  |\n|\n| `syn` | 2.0.1 |\n",
            "the lists in another order": text.replace("## Never built", "## N").replace("## Test only (fuzz)", "## Never built").replace("## N\n", "## Test only (fuzz)\n"),
            "a list twice": text + table("Product", ("syn", "2.0.1", SUM)),
            "a list twice, once with a blank": text + table("Product", ("syn", "2.0.1", SUM)).replace("Product", "Product "),
            "a heading below": text.replace("\n\n## Never", "\n\n### More\n\n## Never"),
            "a character that does not print": text.replace("| no | x |", "| no | x\u200b |", 1),
            "another tag": text.replace("| no | x |", "| no | <p hidden> |", 1),
            "a control character": text.replace("| no | x |", "| no | x\x07 |", 1),
            "a row without its last bar": text[:first] + row.rstrip("| \n") + "\n" + text[first:],
            "a bar that is no border": text.replace("| no | x | MIT | x | x |", "| no | x \\| GPL-3.0-only | MIT | x |"),
            "a file with nothing in it": "",
            "a file with only the title": "# Packages from outside",
            "a paragraph with a link": text.replace("Words", "Words [x](y)"),
            "a return": text.replace("| no | x |", "| no | x\r |", 1),
        }
        for case, changed in cases.items():
            with self.subTest(case):
                self.assertNotEqual(changed, text)
                for found in (self.problems({name: changed}), self.build("syn v2.0.1 []\n", {name: changed})):
                    self.assertEqual(len(found), 1, found)
                    self.assertTrue(found[0].startswith(name), found)

    def test_a_ban_that_only_a_reader_sees_is_no_list(self):
        name, text = "third_party/ALLOWLIST.md", GOOD["third_party/ALLOWLIST.md"]
        for heading in ("## Never built", "# Never built", " ## Never built", "Never built\n---", "**Never built**"):
            ban = table("Never built", ("zeroize", "1.8.1", SUM)).replace("## Never built", heading)
            for changed in (text.replace("\n\nWords", f"\n{ban}\nWords"), text.replace("`code`.\n", f"`code`.\n{ban}"), text + ban):
                with self.subTest(changed):
                    self.red(name, {name: changed})
                    self.assertTrue(self.build("zeroize v1.8.1 [alloc,x-y]\n", {name: changed}))

    def test_a_fault_in_the_lists_is_named_with_its_line(self):
        name, text = "third_party/ALLOWLIST.md", GOOD["third_party/ALLOWLIST.md"]
        for changed, line in (
            (text.replace("# Packages", "# Package"), 1),
            (text.replace("Words", "Words \u00e9"), 3),
            (text.replace("| no | x |", "| no | x\u200b |", 1), 9),
            (text + "\n", text.count("\n") + 1),
        ):
            with self.subTest(line):
                self.assertEqual(self.problems({name: changed}), [f"{name}: from line {line} on it does not have the form that check_allowlist.py sets"])
        row = text.splitlines()[8]
        self.assertEqual(self.problems({name: text.replace(row, f"{row}\n{row}")}), [f"{name}, line 10: zeroize 1.8.1 stands there twice"])

    def test_a_version_has_one_row(self):
        """A second row could hide the licence or the checksum of the first, or a ban. Another spelling of its name, in capital letters or with `_` for `-`, hides nothing."""
        name = "third_party/ALLOWLIST.md"
        rows = {"Product": ("zero-ize", "1.8.1"), "Never built": ("wasm-x", "0.1.0"), "Test only (fuzz)": ("libfuzzer-sys", "0.4.10")}
        for one, two in itertools.product(rows, repeat=2):
            for again in (rows[one][0], rows[one][0].replace("-", "_"), rows[one][0].upper()):
                changed = {name: lists({heading: [(*row, SUM), *([(again, rows[one][1], "b" * 64)] if heading == two else [])] for heading, row in rows.items()})}
                for found in (self.problems(changed), self.build("zero-ize v1.8.1 [alloc,x-y]\n", changed)):
                    with self.subTest(one=one, two=two, again=again):
                        self.assertEqual(len(found), 1, found)
                        self.assertRegex(found[0], rf"(?i)^{name}, line [0-9]+: {rows[one][0].replace('-', '[-_]')} {rows[one][1]} stands there twice$")

    def test_lists(self):
        name, row = "third_party/ALLOWLIST.md", f"| `zeroize` | 1.8.1 | `{SUM}` | no | x | MIT | alloc, x-y |\n"
        spoiled = {
            "Package": ("", "zeroize", "` zeroize`", "`zeroize `", "**zeroize**", "__zeroize__", "_zeroize_", "`zeroize` 1", "`zero.ize`", "`-zeroize`", "`_`", "``"),
            "Version": ("", "^1.8", "^1.8.1", ".8.1", "1.8.1 or 2", "`1.8.1`", "_1.8.1_"),
            "SHA-256": ("", SUM, f"`{SUM}a`", f"`{SUM[1:]}`", f"`{SUM[1:]}A`"),
            "Key or secret": ("", "maybe", "no "),
            "Features": ("", "alloc,x-y", "alloc, ", "alloc | x-y"),
        }
        for character in map(chr, range(128)):
            with self.subTest(character):
                changed = {name: GOOD[name].replace("| no | x |", f"| no | x{character}x |", 1)}
                self.assertEqual(not self.problems(changed), character.isalnum() or character in " .,:;()/\"'`+_-")
        nothing_to_see = ("", " ", "&nbsp;", "&#8203;", "[](x)", "![](x)", "[x]: y", "_", "``", "` `", ".", "-", "x | x", "x\\", "x &amp; x", "x [y](z)", "x <b>")
        for heading, columns in ca.LISTED.items():
            before, _, after = GOOD[name].partition(f"## {heading}\n")
            for place, column in enumerate(columns):
                for cell in spoiled.get(column, nothing_to_see):
                    lines = after.split("\n")
                    cells = lines[3].split(" | ")
                    cells[place] = "| " * (place == 0) + cell + " |" * (place == len(columns) - 1)
                    lines[3] = " | ".join(cells)
                    changed = {name: before + f"## {heading}\n" + "\n".join(lines)}
                    with self.subTest(heading, column=column, cell=cell):
                        for found in (self.problems(changed), self.build("zeroize v1.8.1 [alloc,x-y]\n", changed)):
                            self.assertEqual(len(found), 1, found)
                            self.assertIn("does not have the form", found[0])


if __name__ == "__main__":
    unittest.main()
