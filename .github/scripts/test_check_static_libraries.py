"""Tests for check_static_libraries.py with made-up files: nothing is compiled or linked."""

import contextlib
import hashlib
import io
import tempfile
import unittest
from pathlib import Path

import check_static_libraries as csl
from experiment_crates import CheckError

LINUX, MACOS = "x86_64-unknown-linux-gnu", "aarch64-apple-darwin"
ELF = b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x01\x00\x3e\x00" + bytes(40)
MACHO = b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01" + bytes(24)
COFF = b"\x64\x86\x02\x00" + bytes(16)


def member(name, data, size=None):
    """Return one member of an archive."""
    header = f"{name:<16}{0:<12}{0:<6}{0:<6}{644:<8}{len(data) if size is None else size:<10}`\n".encode()
    return header + data + b"\n" * (len(data) % 2)


def archive(*members):
    return b"!<arch>\n" + b"".join(members)


GOOD = archive(member("/", bytes(8)), member("//", b"a_long_member_name.o/\n"), member("/0", ELF), member("sha256.o/", ELF + b"1"))


class Libraries(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()

    def write(self, files):
        for name, data in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

    def refused(self, reason, function, *arguments):
        with self.assertRaises(CheckError) as caught:
            function(*arguments)
        self.assertEqual(str(caught.exception), reason)

    def test_object_files_are_found_by_content(self):
        found = {f"ring-0.17.14/{number}.txt": start + b"rest" for number, start in enumerate((
            ELF, MACHO, b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xfe\xed\xfa\xce", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf", b"MZ\x90\x00", COFF, b"\x4c\x01\x02\x00", b"\x64\xaa\x02\x00",
            b"\x00\x00\xff\xff\x02\x00", b"!<arch>\n", b"!<thin>\n", b"\x00asm\x01\x00\x00\x00", b"BC\xc0\xde", b"\xde\xc0\x17\x0b"))}
        self.write(found | {"ring-0.17.14/src/lib.rs": b"fn main() {}\n", "ring-0.17.14/empty.o": b"", "ring-0.17.14/text.o": b"text"})
        self.assertEqual(csl.object_files(self.root), {name: hashlib.sha256(data).hexdigest() for name, data in found.items()})

    def test_object_files_of_the_record(self):
        self.write({"ring-0.17.14/a-nasm.o": COFF, "ring-0.17.14/src/lib.rs": b""})
        listed = {"ring-0.17.14/a-nasm.o": hashlib.sha256(COFF).hexdigest()}
        csl.check_object_files(self.root, listed)
        reason = "object files in the fetched packages and in the record differ: "
        self.refused(reason + "ring-0.17.14/a-nasm.o", csl.check_object_files, self.root, {})
        self.refused(reason + "ring-0.17.14/a-nasm.o", csl.check_object_files, self.root, {"ring-0.17.14/a-nasm.o": "0" * 64})
        self.refused(reason + "ring-0.17.14/b.o", csl.check_object_files, self.root, listed | {"ring-0.17.14/b.o": "0" * 64})

    def test_libraries_that_pass(self):
        bsd = archive(member("#1/20", b"__.SYMDEF SORTED".ljust(20, b"\0") + bytes(4)), member("#1/8", b"aes.o\0\0\0" + MACHO))
        self.write({"linux/out/libcrypto.a": GOOD, "linux/out/build.log": b"text", "macos/out/lib/libcrypto.a": bsd})
        self.assertEqual(csl.check_libraries([self.root / "linux/out"], set(), LINUX), {self.root / "linux/out/libcrypto.a"})
        self.assertEqual(csl.check_libraries([self.root / "macos/out"], set(), MACOS), {self.root / "macos/out/lib/libcrypto.a"})

    def test_libraries_that_are_refused(self):
        other = "is not an object file for the build target"
        for data, target, reason in (
            (archive(member("a.o/", ELF), member("b.o/", COFF)), LINUX, f"member b.o/ {other}"),
            (archive(member("a.o/", ELF)), MACOS, f"member a.o/ {other}"),
            (archive(member("a.o/", ELF.replace(b"\x3e", b"\xb7"))), LINUX, f"member a.o/ {other}"),
            (archive(member("a.o/", b"\x7fELF\x01" + ELF[5:])), LINUX, f"member a.o/ {other}"),
            (archive(member("a.o", MACHO.replace(b"\x0c", b"\x07"))), MACOS, f"member a.o {other}"),
            (archive(member("#1/4", b"a.o\0" + COFF)), MACOS, f"member #1/4 {other}"),
            (b"!<thin>\n" + member("a.o/", b"", 64), LINUX, "is a thin archive"),
            (archive(member("a.o/", ELF, 4096)), LINUX, "is not a readable archive"),
            (archive(member("a.o/", ELF, -60)), LINUX, "is not a readable archive"),
            (archive(member("a.o/", ELF)) + b"rest", LINUX, "is not a readable archive"),
            (archive(member("#1/x", MACHO)), MACOS, "is not a readable archive"),
        ):
            with self.subTest(reason=reason, target=target):
                self.write({"out/libcrypto.a": data})
                self.refused(f"{self.root}/out/libcrypto.a: {reason}", csl.check_libraries, [self.root / "out"], set(), target)

    def test_member_that_is_a_listed_file(self):
        self.write({"out/libcrypto.a": GOOD})
        listed = {hashlib.sha256(ELF + b"1").hexdigest()}
        self.refused(f"{self.root}/out/libcrypto.a: member sha256.o/ is an object file that a package brings", csl.check_libraries, [self.root / "out"], listed, LINUX)

    def test_link_instructions(self):
        out, library = self.root / "aws/out", self.root / "aws/out/libcrypto.a"
        self.write({"aws/out/libcrypto.a": GOOD, "aws/output": b"cargo:rerun-if-changed=link-arg\nnote: link-arg\n"})

        def message(**changed):
            return {"out_dir": str(out), "linked_libs": ["static=crypto"], "linked_paths": [f"native={out}"]} | changed

        with contextlib.redirect_stdout(io.StringIO()) as printed:
            csl.check_links([message(), message(linked_libs=[], linked_paths=[])], {library})
        self.assertEqual(printed.getvalue(), f"Link instructions: {out} ['static=crypto'] ['native={out}']\nLink instructions: {out} [] []\n")
        for changed, reason in (
            ({"linked_libs": ["static=crypto", "framework=Security"]}, "a build script links framework=Security"),
            ({"linked_libs": ["ssl"]}, "a build script links ssl"),
            ({"linked_libs": ["static=crypto:other"]}, "a build script links static=crypto:other"),
            ({"linked_paths": ["native=/usr/lib"]}, "a build script links from native=/usr/lib"),
            ({"linked_paths": [f"native={out}/../../other"]}, f"a build script links from native={out}/../../other"),
        ):
            self.refused(reason, csl.check_links, [message(), message(**changed), message()], {library})
        for line in ("cargo:rustc-link-arg=/usr/lib/x.o", "cargo::rustc-link-arg-bins=x.o", "  cargo:rustc-cdylib-link-arg=x.o"):
            self.write({"aws/output": f"note\n{line}\n".encode()})
            self.refused(f"a build script passes a linker argument: {line.strip()}", csl.check_links, [message()], {library})

    def test_names_of_dynamic_libraries(self):
        elf = "\nDynamic section at offset 0x2d8 contains 28 entries:\n  Tag        Type                         Name/Value\n" \
              " 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]\n 0x000000000000000e (SONAME)             Library soname: [other.so]\n"
        macho = "/temp/target/courier:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1356.0.0)\n" \
                "\t/System/Library/Frameworks/Security.framework/Versions/A/Security (compatibility version 1.0.0, current version 61901.0.0, weak)\n"
        self.assertEqual(csl.library_names(elf), {"libc.so.6"})
        self.assertEqual(csl.library_names(macho), {"/usr/lib/libSystem.B.dylib", "/System/Library/Frameworks/Security.framework/Versions/A/Security"})
        csl.check_programs([elf, elf], ["libc.so.6"])
        for texts, listed in (([elf], []), ([elf, macho], ["libc.so.6"]), ([], ["libc.so.6"])):
            with self.assertRaisesRegex(CheckError, "^the finished programs and the record name different libraries: "):
                csl.check_programs(texts, listed)


if __name__ == "__main__":
    unittest.main()
