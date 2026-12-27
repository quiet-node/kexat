"""The check that no prebuilt object file is linked into an experiment build with TLS (ADR 0044, amendment of 2026-12-25, "How a build shows that no prebuilt object file is linked").

run_experiment_crates.py calls it. It covers the fetched packages and what their build scripts write and link, not Rust's own standard library or the system SDK.
"""

import hashlib
import re
from pathlib import Path

from experiment_crates import need

ARCHIVE, THIN_ARCHIVE = b"!<arch>\n", b"!<thin>\n"
# The first bytes of object files, libraries and executables: archives, ELF, Mach-O (32 and 64 bits, both byte orders, universal), PE, COFF (x86-64, x86, Arm64, Arm, large), WebAssembly, LLVM bitcode.
STARTS = (
    ARCHIVE, THIN_ARCHIVE, b"\x7fELF", b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xfe\xed\xfa\xce", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf",
    b"MZ", b"\x64\x86", b"\x4c\x01", b"\x64\xaa", b"\xc4\x01", b"\x00\x00\xff\xff", b"\x00asm", b"BC\xc0\xde", b"\xde\xc0\x17\x0b",
)
# What an object file for each target holds at which position: 64-bit little-endian ELF for x86-64, and 64-bit Mach-O for Arm64.
FORMATS = {
    "x86_64-unknown-linux-gnu": ((0, b"\x7fELF\x02\x01"), (18, b"\x3e\x00")),
    "aarch64-apple-darwin": ((0, b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01"),),
}
# The tables that a linker reads at the start of an archive, by the table before them: symbols and long names in the GNU format, symbols in the BSD format. Every other member is an object file for the linker, whatever its name.
TABLES = {
    "x86_64-unknown-linux-gnu": {None: ("/", "/SYM64/", "//"), "/": ("//",), "/SYM64/": ("//",)},
    "aarch64-apple-darwin": {None: ("__.SYMDEF", "__.SYMDEF SORTED", "__.SYMDEF_64", "__.SYMDEF_64 SORTED")},
}
LIBRARY_NAME = re.compile(r"^ .*\(NEEDED\) +Shared library: \[(.+)\]$|^\t(.+) \(compatibility version ", re.MULTILINE)


def files(folder):
    """Yield every file below the folder with its first bytes."""
    for path in sorted(folder.rglob("*")):
        if path.is_file():
            with path.open("rb") as file:
                yield path, file.read(8)


def object_files(sources):
    """Return the path and SHA-256 of every object file, library and executable below the folder, found by content and not by name."""
    return {str(path.relative_to(sources)): hashlib.sha256(path.read_bytes()).hexdigest() for path, start in files(sources) if start.startswith(STARTS)}


def check_object_files(sources, listed):
    """Step 1: the fetched packages hold exactly the object files that the record lists."""
    differ = sorted({name for name, _ in object_files(sources).items() ^ listed.items()})
    need(not differ, f"object files in the fetched packages and in the record differ: {', '.join(differ)}")


def members(path, target):
    """Yield the name and the content of each member of an archive, and whether it is a table."""
    data, position, previous = path.read_bytes(), len(ARCHIVE), None
    while position < len(data):
        header = data[position:position + 60]
        name, size = header[:16].decode("ascii", "replace").rstrip(), header[48:58].rstrip()
        need(size.isdigit() and position + 60 + int(size) <= len(data), f"{path}: is not a readable archive")
        content = data[position + 60:position + 60 + int(size)]
        position += 60 + int(size) + int(size) % 2
        label = name
        if target == "aarch64-apple-darwin" and name.startswith("#1/"):
            need(name[3:].isdigit(), f"{path}: is not a readable archive")
            label, content = content[:int(name[3:])].rstrip(b"\0").decode("ascii", "replace"), content[int(name[3:]):]
        table = label in TABLES[target].get(previous, ())
        previous = label if table else ""
        yield name, content, table


def check_libraries(out_folders, listed, target):
    """Step 3: each member of each static library that the build scripts wrote is an object file for the target and none that a package brings (SHA-256 values). Return the paths of the libraries."""
    libraries = set()
    for path, start in (found for folder in out_folders for found in files(folder)):
        need(start != THIN_ARCHIVE, f"{path}: is a thin archive")
        if start == ARCHIVE:
            for name, content, table in members(path, target):
                # ranlib of macOS fills a member up to a multiple of 8 bytes and counts the added bytes in its size, so compare it also without its last bytes.
                hashes = {hashlib.sha256(content[:len(content) - added]).hexdigest() for added in range(8)}
                need(not hashes & set(listed), f"{path}: member {name} is an object file that a package brings")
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
            folder = Path(value.partition("=")[2]).resolve()
            need(any(folder.is_relative_to(out) for out in folders), f"a build script links from {value}")
            for path in sorted(folder.glob("*")):
                if path.name.lower().startswith("lib") and path.suffix.lower() in (".a", ".so", ".dylib", ".tbd"):
                    need(path in checked, f"a build script puts {path}, which is no checked library, where the linker looks")
                    found.add(path.name)
        for line in Path(message["out_dir"]).with_name("output").read_text(errors="replace").splitlines():
            key = line.strip().partition("=")[0]
            need(not (key.startswith("cargo:") and "link-arg" in key), f"a build script passes a linker argument: {line.strip()}")
    for value in (value for message in messages for value in message["linked_libs"]):
        need(value.startswith("static=") and f"lib{value[7:]}.a" in found, f"a build script links {value}")


def library_names(text):
    """Return the dynamic libraries and frameworks in the output of `readelf -d` or `otool -L` for one program."""
    return {linux or macos for linux, macos in LIBRARY_NAME.findall(text)}


def check_programs(texts, listed):
    """Step 4: the finished programs, one output of `readelf -d` or `otool -L` for each, name exactly the libraries of the record."""
    differ = sorted(set().union(*map(library_names, texts)) ^ set(listed))
    need(not differ, f"the finished programs and the record name different libraries: {', '.join(differ)}")
