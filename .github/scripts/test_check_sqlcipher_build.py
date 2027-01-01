#!/usr/bin/env python3
"""Tests of check_sqlcipher_build.py. Each case changes one thing in the output of a build that passes, or in what `nm` says about its files, and the check has to refuse it. The build that passes is made from the recorded lists of this repository."""

import contextlib
import io
import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_sqlcipher_build as cb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SDK = "26.1"
SOURCE = b"int sqlite3_open;\n"


class Build:
    """A release build that passes: its output, its files and the answers of `nm`."""

    def __init__(self, top):
        """Write the recorded lists and the source file below the folder `top`."""
        self.top = top
        self.home, self.toolchain = f"{top}/cargo-home", f"{top}/toolchain"
        lists = {name: (ROOT / cb.RECORDS / name).read_text(encoding="utf-8") for name in ("build-commands.txt", "link-command.txt", "outside-symbols.txt")}
        (top / cb.RECORDS).mkdir(parents=True)
        for name, text in lists.items():
            (top / cb.RECORDS / name).write_text(text, encoding="utf-8")
        compiled = [[self.real(word) for word in command] for command in cb.read_list(lists["build-commands.txt"])]
        [linked] = [[self.real(word) for word in command] for command in cb.read_list(lists["link-command.txt"])]
        source = Path(next(command for command in compiled if "-c" in command)[-1])
        source.parent.mkdir(parents=True)
        source.write_bytes(SOURCE)
        (top / cb.RECORDS / cb.SOURCES).write_text(f"{cb.hashlib.sha256(SOURCE).hexdigest()}  sqlcipher/sqlcipher.c\n", encoding="utf-8")
        start = linked.index("cc")
        self.log = "\n".join([
            "   Compiling libsqlite3-sys v0.41.0",
            "     Running `rustc --crate-name kexatd --print link-args`",
            *("[libsqlite3-sys 0.41.0] running: " + " ".join(f'"{word}"' for word in command) for command in compiled),
            " ".join([*linked[:start], *(f'"{word}"' for word in linked[start:])]),
            "    Finished `release` profile [optimized] target(s) in 1m 02s",
        ])
        self.symbols = dict(word.split("=") for word in cb.read_list(lists["outside-symbols.txt"])[0])
        self.defined = ["_sqlite3_open"]

    def real(self, word):
        """Return a recorded word as a build on a machine would print it."""
        word = word.replace("{target}", f"{self.top}/target").replace("{cargo-home}", self.home).replace("{toolchain}", self.toolchain).replace("{sdk-version}", SDK)
        word = word.replace("rustc{hash}/", "rustcAb12Cd/").replace("{hash}detect", "16828420370690799820detect")
        return re.sub(r"\{hash\}(?=\.rcgu\.o)", "ce8cqvcfcu6z9xvmceawbum3p", word).replace("{hash}", "0123456789abcdef")

    def nm(self, flags, file):
        """Answer as `nm` does for the files of this build."""
        if flags == "-ju":
            return list(self.symbols)
        if flags == "-jU":
            return self.defined if file.endswith(".rlib") else ["__mh_execute_header"]
        return ["0000000100000000 (__TEXT,__text) [referenced dynamically] external __mh_execute_header",
                *(f"                 (undefined) external {name} (from {library})" for name, library in self.symbols.items() if library != "-")]

    def check(self, log=None, which="/usr/bin/{}"):
        """Run the check on this build and return what it found."""
        with mock.patch.object(cb, "nm", self.nm), mock.patch.object(cb, "sdk_version", lambda: SDK), \
                mock.patch.object(cb.shutil, "which", lambda tool, path: which.format(tool)), contextlib.redirect_stdout(io.StringIO()):
            return cb.check(self.top, self.log if log is None else log, self.home, self.toolchain)


class CheckSqlcipherBuild(unittest.TestCase):
    """The build that passes, and each wrong build."""

    def setUp(self):
        """Make a build that passes, in a folder of its own."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.build = Build(Path(folder.name).resolve())

    def refused(self, old, new, expected):
        """Check that the output with `new` for `old` is refused, and that the finding names `expected`."""
        self.assertIn(old, self.build.log)
        self.assertIn(expected, "\n".join(self.build.check(self.build.log.replace(old, new, 1))))

    def test_the_recorded_build_passes(self):
        """The build as recorded has no finding."""
        self.assertEqual(self.build.check(), [])

    def test_a_wrong_compiler_command(self):
        """The command of the compiler may not gain, lose, move or change a word."""
        source = f"{self.build.home}/registry/src/index.crates.io-0123456789abcdef"
        for elsewhere in ("elsewhere", "cargo-home2"):  # The right bytes in a wrong folder.
            shutil.copytree(source, self.build.top / elsewhere)
        for old, new, expected in (
            ('"-DSQLITE_CORE"', '"-DSQLITE_CORE" "-DEXTRA=1"', "+-DEXTRA=1"),
            ('"-DSQLITE_OMIT_LOAD_EXTENSION" ', "", "--DSQLITE_OMIT_LOAD_EXTENSION"),
            ('"-USQLITE_TEMP_STORE" "-DSQLITE_TEMP_STORE=3"', '"-DSQLITE_TEMP_STORE=3" "-USQLITE_TEMP_STORE"', "+-DSQLITE_TEMP_STORE=3"),
            ('"-DSQLCIPHER_CRYPTO_CC"', '"-DSQLCIPHER_CRYPTO_OPENSSL"', "+-DSQLCIPHER_CRYPTO_OPENSSL"),
            (f'"-c" "{source}', f'"-c" "{self.build.top}/elsewhere', "/elsewhere/sqlcipher-src"),
            (f'"-c" "{source}', f'"-c" "{self.build.home}2', "/cargo-home2/sqlcipher-src"),
            (f"macosx-version-min={SDK}", "macosx-version-min=10.9", "+-mmacosx-version-min=10.9"),
            ('"-c" "', '"-include" "evil.h" "-c" "', "+evil.h"),
            ('running: "ar" "cq"', 'running: "ar" "cq" "/elsewhere/more.o"', "+/elsewhere/more.o"),
            ('running: "cc" "-O3"', 'running: VAR="1" "cc" "-O3"', "+VAR=1"),
        ):
            with self.subTest(new=new):
                self.refused(old, new, expected)

    def test_a_missing_or_second_compiler_command(self):
        """No command, and a second one for the same source, are refused."""
        lines = self.build.log.splitlines()
        compile_line = next(line for line in lines if '"-c"' in line)
        self.refused(compile_line, "", "build-commands.txt")
        self.refused(compile_line, f"{compile_line}\n{compile_line}", "build-commands.txt")
        self.assertTrue(self.build.check("\n".join(line for line in lines if "running: " not in line)))

    def test_a_wrong_link_command(self):
        """The link command may not gain or change a word, a variable or a folder of PATH."""
        for old, new, expected in (
            ('"-lSystem"', '"-lSystem" "-lcrypto"', "+-lcrypto"),
            ('"-framework" "Security" ', "", "-Security"),
            ("/libsha2-", "/libsha3-", "libsha3-{hash}.rlib"),
            ("LC_ALL=C", "LC_ALL=C SDKROOT=/elsewhere", "+SDKROOT=/elsewhere"),
            (":/usr/bin:/bin", ":/opt/homebrew/bin:/usr/bin:/bin", "/opt/homebrew/bin"),
        ):
            with self.subTest(new=new):
                self.refused(old, new, expected)

    def test_what_cannot_be_decided(self):
        """Without exactly one link command and one fresh compilation, and with a word that the list cannot hold, the check stops."""
        link = next(line for line in self.build.log.splitlines() if "-nodefaultlibs" in line)
        for old, new in (
            (link, ""),
            (link, f"{link}\n{link}"),
            ("   Compiling libsqlite3-sys", "       Fresh libsqlite3-sys"),
            ('"-DSQLITE_CORE"', '"-DSQLITE_CORE=a b"'),
            ('"-DSQLITE_CORE"', '"{target}/evil.c"'),
        ):
            with self.subTest(new=new[:60]), self.assertRaises(cb.CheckError):
                self.assertIn(old, self.build.log)
                self.build.check(self.build.log.replace(old, new, 1))

    def test_another_compiler_or_archiver(self):
        """A `cc` or `ar` in a folder of PATH before /usr/bin is refused."""
        self.assertIn("/toolchain/bin/cc", "\n".join(self.build.check(which="/toolchain/bin/{}")))

    def test_another_source(self):
        """A source file with other bytes than the recorded ones is refused."""
        next(self.build.top.glob("cargo-home/registry/src/*/*/sqlcipher/sqlcipher.c")).write_bytes(SOURCE + b"\n")
        self.assertIn("sqlcipher.c", "\n".join(self.build.check()))

    def test_wrong_outside_symbols(self):
        """A symbol more, a symbol less and a symbol from another library are refused."""
        for name, library, expected in (("_system", "libSystem", "+_system=libSystem"), ("_CCHmacInit", "libcrypto.3", "+_CCHmacInit=libcrypto.3"), ("_CCHmacInit", "-", "+_CCHmacInit=-")):
            with self.subTest(name=name, library=library), mock.patch.dict(self.build.symbols, {name: library}):
                self.assertIn(expected, "\n".join(self.build.check()))
        del self.build.symbols["_CCHmacInit"]
        self.assertIn("-_CCHmacInit=libSystem", "\n".join(self.build.check()))

    def test_no_symbols(self):
        """An empty answer of `nm` for the object file stops the check."""
        self.build.symbols = {}
        with self.assertRaises(cb.CheckError):
            self.build.check()

    def test_a_name_of_the_provider_in_the_build(self):
        """A library of the build that defines a symbol which SQLCipher takes from outside is refused."""
        self.build.defined.append("_CCHmacInit")
        self.assertIn("_CCHmacInit", "\n".join(self.build.check()))

    def test_an_undefined_symbol_in_another_form(self):
        """A line about an undefined symbol that names no library stops the check."""
        nm = self.build.nm
        self.build.nm = lambda flags, file: [*nm(flags, file), "    (undefined) external _x (dynamically looked up)"] if flags == "-m" else nm(flags, file)
        with self.assertRaises(cb.CheckError):
            self.build.check()

    def test_the_lists_agree_with_start_cargo(self):
        """The command of the compiler holds the words of LIBSQLITE3_FLAGS that start_cargo.sh sets, in their order."""
        flags = re.search(r'^sqlite_flags="(.+)"$', (ROOT / ".github/scripts/start_cargo.sh").read_text(encoding="utf-8"), re.M)[1].split()
        command = next(command for command in cb.read_list((ROOT / cb.RECORDS / "build-commands.txt").read_text(encoding="utf-8")) if "-c" in command)
        end = command.index("-o")
        self.assertEqual(command[end - len(flags):end], flags)


if __name__ == "__main__":
    unittest.main()
