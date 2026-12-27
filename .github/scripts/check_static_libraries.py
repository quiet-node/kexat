"""The check that no prebuilt object file is linked into an experiment build with TLS (ADR 0044, amendment of 2026-12-25, "How a build shows that no prebuilt object file is linked").

run_experiment_crates.py calls it. It covers the fetched packages and what their build scripts write and link, not Rust's own standard library or the system SDK.
Limits: in the fetched packages it finds the formats of OBJECT below and no other. It does not see a file that a build script changed, took out of anything but a plain archive in a package, or wrote outside its output folder; a linker input that is not named like a library (the source of a crate can name one) or that comes from a folder in a variable that the linker reads (a build script can set one); an object file inside the data of an accepted member, to which the symbol table of the archive points; or a program of a documentation test, which Cargo's messages do not name. Only the reading of the packages and the entry on main stand against those cases.
"""

import hashlib
import re
from pathlib import Path

from experiment_crates import need

ARCHIVE, THIN_ARCHIVE = b"!<arch>\n", b"!<thin>\n"
UNIVERSAL = b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"
# Object files, libraries and executables by their first bytes: archives, ELF, Mach-O (32 and 64 bits, both byte orders, universal), PE, COFF (x86-64, x86, Arm64, Arm64EC, Arm64X, Arm in its three forms, large), WebAssembly, LLVM bitcode, and Apple's text stubs of dynamic libraries (YAML of all versions, JSON).
OBJECT = re.compile(b"|".join((
    *map(re.escape, (
        ARCHIVE, THIN_ARCHIVE, *UNIVERSAL, b"\x7fELF", b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xfe\xed\xfa\xce",
        b"MZ", b"\x64\x86", b"\x4c\x01", b"\x64\xaa", b"\x41\xa6", b"\x4e\xa6", b"\xc0\x01", b"\xc2\x01", b"\xc4\x01", b"\x00\x00\xff\xff", b"\x00asm", b"BC\xc0\xde", b"\xde\xc0\x17\x0b",
    )), rb"\s*---\s+(?:!tapi-tbd|archs:)", rb'\s*\{.*"tapi_tbd_version"')), re.DOTALL)
# What an object file for each target holds at which position: 64-bit little-endian ELF for x86-64, and 64-bit Mach-O for Arm64, each with the file type of a plain object file, not of a program or a shared library.
FORMATS = {
    "x86_64-unknown-linux-gnu": ((0, b"\x7fELF\x02\x01"), (16, b"\x01\x00\x3e\x00")),
    "aarch64-apple-darwin": ((0, b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01"), (12, b"\x01\x00\x00\x00")),
}
# The tables that a linker reads at the start of an archive, by the table before them: symbols and long names in the GNU format, symbols in the BSD format. Every other member is an object file for the linker, whatever its name.
TABLES = {
    "x86_64-unknown-linux-gnu": {None: ("/", "/SYM64/", "//"), "/": ("//",), "/SYM64/": ("//",)},
    "aarch64-apple-darwin": {None: ("__.SYMDEF", "__.SYMDEF SORTED", "__.SYMDEF_64", "__.SYMDEF_64 SORTED")},
}
# The instructions of a build script whose name starts with `rustc-` and that hand the linker nothing but libraries and folders, which Cargo repeats in its messages.
INSTRUCTIONS = ("link-lib", "link-search", "flags", "cfg", "check-cfg", "env")
LIBRARY_NAME = re.compile(r" 0x[0-9a-f]+ \(NEEDED\) +Shared library: \[(.+)\]|\t(.+) \(compatibility version .*")


def files(folder):
    """Yield every file below the folder with its content. A folder that cannot be listed is an error, which `rglob` would hide."""
    for path in sorted(folder.iterdir()):
        if path.is_dir() and not path.is_symlink():
            yield from files(path)
        elif path.is_file():
            yield path, path.read_bytes()


def sha256(data):
    """Return the SHA-256 of the data in the form of the record."""
    return hashlib.sha256(data).hexdigest()


def object_files(sources):
    """Return the path and SHA-256 of every object file, library and executable below the folder, found by content and not by name."""
    return {str(path.relative_to(sources)): sha256(data) for path, data in files(sources) if OBJECT.match(data)}


def check_object_files(sources, listed):
    """Step 1: the fetched packages hold exactly the object files that the record lists."""
    differ = sorted({name for name, _ in object_files(sources).items() ^ listed.items()})
    need(not differ, f"object files in the fetched packages and in the record differ: {', '.join(differ)}")


def members(path, data, target):
    """Yield the name and the content of each member of an archive, and whether it is a table. Only spaces fill up a name or a size: any other byte is a part of it."""
    position, previous = len(ARCHIVE), None
    while position < len(data):
        header = data[position:position + 60]
        name, size = header[:16].decode("ascii", "replace").rstrip(" "), header[48:58].rstrip(b" ")
        need(size.isdigit() and header[58:] == b"`\n" and position + 60 + int(size) <= len(data), f"{path}: is not a readable archive")
        content = data[position + 60:position + 60 + int(size)]
        position += 60 + int(size) + int(size) % 2
        label = name
        if name.startswith("#1/"):  # A long name in the BSD format, which stands before the content. A package can bring such an archive for any target, but only macOS has tables with such a name.
            need(name[3:].isdigit() and int(name[3:]) <= len(content), f"{path}: is not a readable archive")
            long_name, content = content[:int(name[3:])], content[int(name[3:]):]
            if target == "aarch64-apple-darwin":
                label = long_name.rstrip(b"\0").decode("ascii", "replace")
        table = label in TABLES[target].get(previous, ())
        previous = label if table else ""
        yield name, content, table


def archive_members(sources, target):
    """Return the SHA-256 of every member of the archives in the fetched packages: a build script can copy such a library, and `ranlib` changes the archive around its members."""
    found = set()
    for path, data in files(sources):
        need(not data.startswith(UNIVERSAL), f"{path}: is a universal file, whose parts the script cannot compare")
        if data.startswith(ARCHIVE):
            found |= {sha256(content) for _, content, _ in members(path, data, target)}
    return found


def check_libraries(out_folders, brought, target):
    """Step 3: each member of each static library that the build scripts wrote is an object file for the target, and neither a member nor a written file is one that a package brings (SHA-256 values). Return the paths of the libraries."""
    libraries, brought = set(), set(brought)
    for path, data in (found for folder in out_folders for found in files(folder)):
        need(not data.startswith((THIN_ARCHIVE, *UNIVERSAL)), f"{path}: is a thin archive or a universal file")
        need(sha256(data) not in brought, f"{path}: is a file that a package brings")
        if data.startswith(ARCHIVE):
            for name, content, table in members(path, data, target):
                # ranlib of macOS fills a member up to a multiple of 8 bytes and counts the added bytes in its size, so compare it also without its last bytes.
                hashes = {sha256(content[:len(content) - added]) for added in range(8)}
                need(not hashes & brought, f"{path}: member {name} is an object file that a package brings")
                need(table or all(content.startswith(part, position) for position, part in FORMATS[target]), f"{path}: member {name} is not an object file for the build target")
            libraries.add(path)
    return libraries


def check_links(messages, libraries):
    """Step 4: the link instructions of the build scripts, from Cargo's `build-script-executed` messages and the saved output beside each `out_dir`, name only the checked libraries."""
    folders = [Path(message["out_dir"]).resolve() for message in messages]
    checked, found = {path.resolve() for path in libraries}, set()
    for message in messages:
        print("Link instructions:", message["out_dir"], message["linked_libs"], message["linked_paths"])
        for value in message["linked_paths"]:
            folder = Path(value.removeprefix("native=")).resolve()
            need(value.startswith("native=/") and any(folder.is_relative_to(out) for out in folders), f"a build script links from {value}; only native= and a folder that a build script wrote are allowed")
            for path in sorted(folder.iterdir()):
                if path.name.casefold().startswith("lib") and path.suffix.casefold() in (".a", ".so", ".dylib", ".tbd"):
                    need(path in checked, f"a build script puts {path}, which is no checked library, where the linker looks")
                    found.add(path.name)
        for line in Path(message["out_dir"]).with_name("output").read_text(errors="replace").splitlines():
            instruction = re.match("cargo::?rustc-([^=]*)", line.strip())
            need(not instruction or instruction[1] in INSTRUCTIONS, f"a build script gives Cargo an instruction that is not allowed: {line.strip()}")
    for value in (value for message in messages for value in message["linked_libs"]):
        need(value.startswith("static=") and ":" not in value and f"lib{value[7:]}.a" in found, f"a build script links {value}")  # rustc reads what follows a colon as a new name.


def library_names(text):
    """Return the dynamic libraries and frameworks in the output of `readelf -d` or `otool -L`."""
    names = set()
    for line in text.split("\n"):
        if line.startswith("\t") or "(NEEDED)" in line or " library: [" in line:
            found = LIBRARY_NAME.fullmatch(line)
            need(found, f"no name of a library can be read from this line: {line.strip()}")
            names.add(found[1] or found[2])
    return names


def check_programs(texts, listed):
    """Step 4: the finished programs together, by the output of `readelf -d` or `otool -L`, name exactly the libraries of the record."""
    differ = sorted(set().union(*map(library_names, texts)) ^ set(listed))
    need(not differ, f"the finished programs and the record name different libraries: {', '.join(differ)}")
