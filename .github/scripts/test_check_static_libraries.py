"""Tests for check_static_libraries.py with made-up files: nothing is compiled or linked."""

import contextlib
import hashlib
import io
import os
import tempfile
import unittest
from pathlib import Path

import check_static_libraries as csl
from experiment_crates import CheckError

LINUX, MACOS = "x86_64-unknown-linux-gnu", "aarch64-apple-darwin"
ELF = b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x01\x00\x3e\x00" + bytes(40)
MACHO = b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01" + bytes(4) + b"\x01" + bytes(19)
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
            ELF, MACHO, b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xfe\xed\xfa\xce", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf", b"MZ\x90\x00", COFF, b"\x4c\x01\x02\x00", b"\x64\xaa\x02\x00", b"\x41\xa6\x02\x00", b"\x4e\xa6\x02\x00",
            b"\x00\x00\xff\xff\x02\x00", b"!<arch>\n", b"!<thin>\n", b"\x00asm\x01\x00\x00\x00", b"BC\xc0\xde", b"\xde\xc0\x17\x0b", b"\xc0\x01\x02\x00", b"\xc2\x01\x02\x00", b"\xc4\x01\x02\x00",
            b"--- !tapi-tbd\n", b"--- !tapi-tbd-v3\n", b"\n---\narchs: [ arm64 ]\n", b'\n {\n"main_library": {},\n"tapi_tbd_version": 5}'))}
        self.write(found | {"ring-0.17.14/src/lib.rs": b"fn main() {}\n", "ring-0.17.14/empty.o": b"", "ring-0.17.14/text.o": b"text", "ring-0.17.14/a.json": b'{"name": 5}', "ring-0.17.14/a.yml": b"---\nname: 5\n"})
        (self.root / "ring-0.17.14/link").symlink_to(self.root / "ring-0.17.14")  # Not followed: its files are found at their real place.
        self.assertEqual(csl.object_files(self.root), {name: hashlib.sha256(data).hexdigest() for name, data in found.items()})

    def test_object_files_of_the_record(self):
        self.write({"ring-0.17.14/a-nasm.o": COFF, "ring-0.17.14/src/lib.rs": b""})
        listed = {"ring-0.17.14/a-nasm.o": hashlib.sha256(COFF).hexdigest()}
        csl.check_object_files(self.root, listed)
        reason = "object files in the fetched packages and in the record differ: "
        self.refused(reason + "ring-0.17.14/a-nasm.o", csl.check_object_files, self.root, {})
        self.refused(reason + "ring-0.17.14/a-nasm.o", csl.check_object_files, self.root, {"ring-0.17.14/a-nasm.o": "0" * 64})
        self.refused(reason + "ring-0.17.14/b.o", csl.check_object_files, self.root, listed | {"ring-0.17.14/b.o": "0" * 64})

    def test_folder_that_cannot_be_listed(self):
        # Whoever knows the name of a file in such a folder can still open it.
        out = self.root / "aws/out"
        self.write({"aws/out/sub/libc.so": b"INPUT(nasm.o)", "aws/output": b""})
        (out / "sub").chmod(0o311)
        self.addCleanup((out / "sub").chmod, 0o755)
        message = {"out_dir": str(out), "linked_libs": [], "linked_paths": [f"native={out}/sub"]}
        for function, *arguments in ((csl.object_files, self.root), (csl.check_libraries, [out], set(), LINUX), (csl.check_links, [message], set())):
            with self.subTest(function=function.__name__), contextlib.redirect_stdout(io.StringIO()), self.assertRaises(PermissionError):
                function(*arguments)

    def test_members_of_the_archives_of_packages(self):
        self.write({"ring-0.17.14/a.txt": GOOD, "ring-0.17.14/b.lib": archive(member("b.obj/", COFF)), "ring-0.17.14/c.o": MACHO, "ring-0.17.14/e.a": archive(member("#1/8", b"aes.obj\0" + COFF + b"1"))})
        self.assertEqual(csl.archive_members(self.root, LINUX), {hashlib.sha256(data).hexdigest() for data in (bytes(8), b"a_long_member_name.o/\n", ELF, ELF + b"1", COFF, COFF + b"1")})
        for start in (b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"):
            self.write({"ring-0.17.14/d.a": start})
            self.refused(f"{self.root}/ring-0.17.14/d.a: is a universal file, whose parts the script cannot compare", csl.archive_members, self.root, LINUX)

    def test_libraries_that_pass(self):
        self.write({"out/build.log": b"text"})
        for target, data in (
            (LINUX, GOOD),
            (LINUX, archive(member("/SYM64/", bytes(8)), member("//", b"name"), member("a.o/", ELF))),
            (LINUX, archive(member("//", b"name"), member("a.o/", ELF))),
            (MACOS, archive(member("__.SYMDEF SORTED", bytes(4)), member("a.o", MACHO))),
            *((MACOS, archive(member("#1/20", name.ljust(20, b"\0") + bytes(4)), member("#1/8", b"aes.o\0\0\0" + MACHO))) for name in (b"__.SYMDEF", b"__.SYMDEF SORTED", b"__.SYMDEF_64", b"__.SYMDEF_64 SORTED")),
        ):
            self.write({"out/lib/libcrypto.a": data})
            self.assertEqual(csl.check_libraries([self.root / "out"], set(), target), {self.root / "out/lib/libcrypto.a"})

    def test_libraries_that_are_refused(self):
        other = "is not an object file for the build target"
        for data, target, reason in (
            (archive(member("a.o/", ELF), member("b.o/", COFF)), LINUX, f"member b.o/ {other}"),
            (archive(member("a.o/", ELF)), MACOS, f"member a.o/ {other}"),
            (archive(member("a.o/", ELF.replace(b"\x3e", b"\xb7"))), LINUX, f"member a.o/ {other}"),
            (archive(member("a.o/", b"\x7fELF\x01" + ELF[5:])), LINUX, f"member a.o/ {other}"),
            (archive(member("a.o/", ELF[:5] + b"\x02" + ELF[6:])), LINUX, f"member a.o/ {other}"),
            (archive(member("a.o", MACHO.replace(b"\x0c", b"\x07"))), MACOS, f"member a.o {other}"),
            (archive(member("a.o", MACHO[:7] + b"\x02" + MACHO[8:])), MACOS, f"member a.o {other}"),
            (archive(member("a.o/", ELF.replace(b"\x01\x00\x3e", b"\x03\x00\x3e"))), LINUX, f"member a.o/ {other}"),  # A shared library.
            (archive(member("a.o", MACHO[:12] + b"\x06" + MACHO[13:])), MACOS, f"member a.o {other}"),
            (archive(member("#1/4", b"a.o\0" + COFF)), MACOS, f"member #1/4 {other}"),
            (archive(member("#1/20", ELF[:20] + COFF)), LINUX, f"member #1/20 {other}"),  # A name that starts like an object file.
            *((start + member("a.o/", b"", 64), target, "is a thin archive or a universal file") for start, target in ((b"!<thin>\n", LINUX), (b"\xca\xfe\xba\xbe", MACOS), (b"\xca\xfe\xba\xbf", MACOS))),
            (archive(member("a.o/", ELF, 4096)), LINUX, "is not a readable archive"),
            *((archive(member("a.o/", ELF, size)), LINUX, "is not a readable archive") for size in (-60, f"{len(ELF)}\t")),
            (archive(member("a.o/", ELF)) + b"rest", LINUX, "is not a readable archive"),
            (archive(member("a.o/", ELF).replace(b"`", b"x")), LINUX, "is not a readable archive"),
            *((archive(member(name, MACHO)), MACOS, "is not a readable archive") for name in ("#1/x", f"#1/{len(MACHO) + 1}")),
            # The name of a table at another place or in the other format, or a name that only starts like one, belongs to a member that the linker may take.
            (archive(member("a.o/", ELF), member("/", COFF)), LINUX, f"member / {other}"),
            *((archive(member(name, COFF)), target, f"member {name} {other}") for name, target in (("/\t", LINUX), ("//\x0b", LINUX), ("/SYM64/\x1f", LINUX), ("__.SYMDEF\t", MACOS))),
            (archive(member("/", bytes(8)), member("/", COFF)), LINUX, f"member / {other}"),
            (archive(member("//", b"name"), member("//", COFF)), LINUX, f"member // {other}"),
            (archive(member("a.o/", ELF), member("/SYM64/", COFF)), LINUX, f"member /SYM64/ {other}"),
            (archive(member("a.o/", ELF), member("/", ELF), member("//", COFF)), LINUX, f"member // {other}"),
            (archive(member("#1/1", b"/" + COFF)), LINUX, f"member #1/1 {other}"),
            (archive(member("__.SYMDEF", COFF)), LINUX, f"member __.SYMDEF {other}"),
            (archive(member("/", COFF)), MACOS, f"member / {other}"),
            (archive(member("__.SYMDEF_x.o/", COFF)), LINUX, f"member __.SYMDEF_x.o/ {other}"),
            (archive(member("#1/16", b"__.SYMDEF_x.o\0\0\0" + COFF)), MACOS, f"member #1/16 {other}"),
            (archive(member("a.o", MACHO), member("#1/12", b"__.SYMDEF\0\0\0" + COFF)), MACOS, f"member #1/12 {other}"),
        ):
            with self.subTest(reason=reason, target=target):
                self.write({"out/libcrypto.a": data})
                self.refused(f"{self.root}/out/libcrypto.a: {reason}", csl.check_libraries, [self.root / "out"], set(), target)

    def test_member_that_is_a_listed_file(self):
        for name, data in (("sha256.o/", ELF + b"1"), ("/0", ELF), ("/", bytes(8))):
            self.write({"out/libcrypto.a": GOOD})
            self.refused(f"{self.root}/out/libcrypto.a: member {name} is an object file that a package brings", csl.check_libraries, [self.root / "out"], {hashlib.sha256(data).hexdigest()}, LINUX)
        self.refused(f"{self.root}/out/libcrypto.a: is a file that a package brings", csl.check_libraries, [self.root / "out"], {hashlib.sha256(GOOD).hexdigest()}, LINUX)
        self.write({"out/libcrypto.a": archive(member("a.o", MACHO + b"1" + b"\n" * 7))})
        self.refused(f"{self.root}/out/libcrypto.a: member a.o is an object file that a package brings", csl.check_libraries, [self.root / "out"], {hashlib.sha256(MACHO + b"1").hexdigest()}, MACOS)

    def test_link_instructions(self):
        out = self.root / "aws/out"
        libraries = {out / name for name in ("libcrypto.a", "libcrypto:other.a", "sub/liba.a")}
        self.write({"aws/out/libcrypto.a": GOOD, "aws/out/libcrypto:other.a": GOOD, "aws/out/sub/liba.a": GOOD, "aws/out/libcrypto.pc": b"", "aws/out/crypto.so": b"", "aws/output": b"cargo:rerun-if-changed=link-arg\nnote: link-arg \xff\ncargo:rustc-cfg=a\ncargo::rustc-check-cfg=a\ncargo:rustc-link-lib=static=crypto\ncargo:rustc-link-search=native=/a\ncargo:rustc-flags=-l static=crypto\ncargo:rustc-env=A=b\n"})

        def message(**changed):
            return {"out_dir": str(out), "linked_libs": ["static=crypto"], "linked_paths": [f"native={out}"]} | changed

        with contextlib.redirect_stdout(io.StringIO()) as printed:
            csl.check_links([message(), message(linked_libs=[], linked_paths=[])], libraries)
        self.assertEqual(printed.getvalue(), f"Link instructions: {out} ['static=crypto'] ['native={out}']\nLink instructions: {out} [] []\n")
        (self.root / "link").symlink_to(self.root / "aws")
        csl.check_links([message(out_dir=str(self.root / "link/out"))], {self.root / "link" / path.relative_to(self.root / "aws") for path in libraries})
        for changed, reason in (
            ({"linked_libs": ["static=crypto", "framework=Security"]}, "a build script links framework=Security"),
            *(({"linked_libs": [value]}, f"a build script links {value}") for value in ("static=ssl", "crypto", "static_crypto", "dylib=crypto", "raw-dylib=crypto", "framework=crypto", "static:+verbatim=crypto", "static=crypto:other")),
            *(({"linked_paths": [value]}, f"a build script links from {value}; only native= and a folder that a build script wrote are allowed") for value in (
                "native=/usr/lib", f"native={out}/../../other", str(out), f"/tmp/x={out}", f"native={os.path.relpath(out)}", *(f"{kind}={out}" for kind in ("framework", "all", "dependency", "crate", "other")))),
        ):
            self.refused(reason, csl.check_links, [message(), message(**changed), message()], libraries)
        self.refused("a build script links static=crypto", csl.check_links, [message(linked_paths=[])], libraries)
        # A text file with this name can be a linker script, which names further files.
        for name in ("sub/libcrypto.a", "sub/libcrypto.so", "sub/LibSystem.TBD", "sub/libc.dylib", "sub/libc.\u017fo"):  # The last one is `.so` in a file system that ignores letter case.
            self.write({f"aws/out/{name}": b"INPUT(nasm.o)"})
            self.refused(f"a build script puts {out}/{name}, which is no checked library, where the linker looks", csl.check_links, [message(), message(linked_libs=[], linked_paths=[f"native={out}/sub"])], libraries)
            (out / name).unlink()
        for line in ("cargo:rustc-link-arg=/usr/lib/x.o", "cargo::rustc-link-arg-bins=x.o", "  cargo:rustc-cdylib-link-arg=x.o", "cargo:rustc-new=x.o"):
            self.write({"aws/output": f"note\n{line}\n".encode()})
            self.refused(f"a build script gives Cargo an instruction that is not allowed: {line.strip()}", csl.check_links, [message()], libraries)

    def test_names_of_dynamic_libraries(self):
        elf = "\nDynamic section at offset 0x2d8 contains 28 entries:\n  Tag        Type                         Name/Value\n" \
              " 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]\n 0x000000000000000e (SONAME)             Library soname: [other.so]\n"
        macho = "/temp/target/courier:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1356.0.0)\n" \
                "\t/System/Library/Frameworks/Security.framework/Versions/A/Security (compatibility version 1.0.0, current version 61901.0.0, weak)\nother:\tname (compatibility version 1.0.0, current version 1.0.0)\n"
        self.assertEqual(csl.library_names(elf), {"libc.so.6"})
        self.assertEqual(csl.library_names(macho), {"/usr/lib/libSystem.B.dylib", "/System/Library/Frameworks/Security.framework/Versions/A/Security"})
        self.assertEqual(csl.library_names(elf.replace("[libc", "[a (NEEDED) Shared library: [libc")), {"a (NEEDED) Shared library: [libc.so.6"})
        csl.check_programs([elf, elf], ["libc.so.6"])
        for texts, listed in (([elf], []), ([elf, macho], ["libc.so.6"]), ([], ["libc.so.6"])):
            with self.assertRaisesRegex(CheckError, "^the finished programs and the record name different libraries: "):
                csl.check_programs(texts, listed)
        for line in (" 0x0000000000000001 (NEEDED)             other.so", " 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6] other.so", " 0x000000007ffffffd (AUXILIARY)          Auxiliary library: [other.so]", "\t/usr/lib/other.dylib"):
            self.refused(f"no name of a library can be read from this line: {line.strip()}", csl.library_names, elf + line + "\n")


if __name__ == "__main__":
    unittest.main()
