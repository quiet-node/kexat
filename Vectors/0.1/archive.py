"""The ustar framing and the `pad` member of a backup file (ADR 0015, amendment of 2026-12-22, item 6)."""

import re
from typing import Any

from codec import Document, Refused, described, made_up

RECORD = 512
END_SIZE = 2 * RECORD
KIB = 1024
SIZE_AT = 124
CHECKSUM_AT = 148

# The kind of file and the unit that the size of its whole archive is a multiple of.
UNITS = {"manifest": KIB * KIB, "delta": 64 * KIB, "segment": KIB * KIB}


def member_names(kind: str) -> tuple[str, ...]:
    """Return the four member names in their order."""
    return f"{kind}.json", f"{kind}.hmac", f"{'vault' if kind == 'manifest' else kind}.sqlite", "pad"


def _with_checksum(data: bytes) -> bytes:
    """Return a header with the checksum of POSIX: the sum of its bytes, its own field read as eight spaces."""
    before, after = data[:CHECKSUM_AT], data[CHECKSUM_AT + 8 :]
    return before + f"{sum(before + b' ' * 8 + after):06o}\0 ".encode() + after


def header(name: str, size: int) -> bytes:
    """Return the 512 bytes of a member header."""
    before = (
        name.encode().ljust(100, b"\0")
        + b"0000600\0" + b"0000000\0" * 2  # mode, uid, gid
        + f"{size:011o}\0".encode() + b"0" * 11 + b"\0"  # size, mtime
    )
    # typeflag, linkname, magic, version, uname and gname, devmajor and devminor
    after = b"0" + bytes(100) + b"ustar\0" + b"00" + bytes(64) + b"0000000\0" * 2
    after = after.ljust(RECORD - CHECKSUM_AT - 8, b"\0")
    return _with_checksum(before + bytes(8) + after)


def fill_size(size: int) -> int:
    """Return the number of bytes that fill the last record of a member."""
    return -size % RECORD


def pad_size(sizes: tuple[int, ...], unit: int) -> int:
    """Return the size of `pad` after three members of the given sizes."""
    taken = sum(RECORD + size + fill_size(size) for size in sizes) + RECORD + END_SIZE
    return -taken % unit


def write_member(name: str, content: bytes) -> bytes:
    """Return the header, the content and the fill of one member."""
    return header(name, len(content)) + content + bytes(fill_size(len(content)))


def write_archive(kind: str, contents: tuple[bytes, ...], pad: bytes | None = None) -> bytes:
    """Return a whole archive. Another `pad` than the right one is given only for a refusal."""
    if pad is None:
        pad = bytes(pad_size(tuple(map(len, contents)), UNITS[kind]))
    return b"".join(map(write_member, member_names(kind), (*contents, pad))) + bytes(END_SIZE)


def read_archive(kind: str, data: bytes) -> tuple[bytes, ...]:
    """Return the first three members, and refuse every byte string that `write_archive` does not give."""
    contents, fills, at = [], b"", 0
    for name in member_names(kind):
        found = data[at : at + RECORD]
        digits = found[SIZE_AT : SIZE_AT + 11]
        if len(digits) != 11 or any(digit not in b"01234567" for digit in digits):
            raise Refused("header")
        size = int(digits, 8)
        if found != header(name, size):
            raise Refused("header")
        start, end = at + RECORD, at + RECORD + size
        at = end + fill_size(size)
        if at > len(data):
            raise Refused("past_the_end")
        contents.append(data[start:end])
        fills += data[end:at]
    *members, pad = contents
    # A real reader verifies the MAC before the checks below.
    if len(pad) != pad_size(tuple(map(len, members)), UNITS[kind]):
        raise Refused("pad_size")
    if any(pad) or any(fills):
        raise Refused("not_zero")
    if data[at:] != bytes(END_SIZE):
        raise Refused("end_records")
    return tuple(members)


def _shown(kind: str, data: bytes) -> dict[str, Any]:
    """Return an archive as parts, each some bytes and the count of the zero bytes that follow them."""
    parts = re.findall(rb"(.*?)(\0{64,}|\Z)", data, re.DOTALL)
    return {
        "kind": kind,
        "parts": [{"bytes": kept.hex(), "zeros": len(zeros)} for kept, zeros in parts if kept or zeros],
    }


def _changes(good: bytes, data: bytes) -> list[dict[str, Any]]:
    """Return each run of bytes in which an archive differs from another one of the same length."""
    different = bytes(old != new for old, new in zip(good, data, strict=True))
    runs = re.finditer(rb"\x01+", different)
    return [{"offset": run.start(), "bytes": data[run.start() : run.end()].hex()} for run in runs]


def _add_refusals(document: Document, contents: tuple[bytes, ...]) -> None:
    """Add archives of a change delta that differ from the right one in one place."""
    good = write_archive("delta", contents)

    def refuse(name: str, check: str, data: bytes) -> None:
        """Add one refused archive."""
        if len(data) == len(good):
            shown = {"as_in_vector": "archive with delta.json", "changed": _changes(good, data)}
        else:
            shown = _shown("delta", data)
        whole = described("The bytes of the archive that the inputs describe.", data)
        document.refuse_call(name, check, lambda: read_archive("delta", data), inputs=shown, bytes=whole)

    def changed(at: int, byte: bytes) -> bytes:
        """Return the right archive with one other byte."""
        if good[at : at + 1] == byte:
            raise AssertionError("the byte is not changed")
        return good[:at] + byte + good[at + 1 :]

    for field, at, byte in (
        ("size", 134, b"0"), ("checksum", 153, b"0"), ("the space after the checksum", 155, b"\0"),
    ):
        refuse(f"first header, changed: {field}", "header", changed(at, byte))
    # A reader that compares only the name, the size and the checksum would take most of these.
    for field, at, byte in (
        ("name", 0, b"e"), ("the byte after the name", 10, b"x"), ("mode", 104, b"7"), ("uid", 114, b"1"),
        ("gid", 122, b"1"), ("size, not octal", 134, b"9"),
        ("size, a space for its first zero", 124, b" "), ("the byte after the size", 135, b" "),
        ("mtime", 146, b"1"), ("typeflag", 156, b"5"),
        ("linkname", 157, b"x"), ("magic", 257, b"U"), ("the NUL after the magic", 262, b" "), ("version", 264, b"1"),
        ("uname", 265, b"r"), ("gname", 297, b"w"), ("devmajor", 335, b"1"), ("devminor", 343, b"1"),
        ("prefix", 345, b"x"), ("the last byte", 511, b"x"),
    ):
        data = changed(at, byte)
        refuse(f"first header, changed with a right checksum: {field}", "header",
               _with_checksum(data[:RECORD]) + data[RECORD:])
    at = 0
    for number, content in enumerate(contents, start=2):
        fill = at + RECORD + len(content)
        at = fill + fill_size(len(content))
        refuse(f"a byte other than zero in the fill of member {number - 1}", "not_zero", changed(fill, b"x"))
        refuse(f"another last byte in the fill of member {number - 1}", "not_zero", changed(at - 1, b"x"))
        # The last byte of the field devminor.
        data = changed(at + 343, b"1")
        refuse(f"header {number}, changed with a right checksum: devminor", "header",
               data[:at] + _with_checksum(data[at : at + RECORD]) + data[at + RECORD :])
    refuse("a byte other than zero in pad", "not_zero", changed(len(good) - END_SIZE - 1, b"x"))
    refuse("a byte other than zero in the end records", "end_records", changed(len(good) - 1, b"x"))
    refuse("a byte after the end records", "end_records", good + b"\0")
    refuse("one end record", "end_records", good[:-RECORD])
    refuse("cut inside pad", "past_the_end", good[: 5 * KIB])
    refuse("an empty input", "header", b"")
    refuse("a fifth member", "end_records", good[:-END_SIZE] + write_member("more", b"x") + bytes(END_SIZE))
    right = pad_size(tuple(map(len, contents)), UNITS["delta"])
    refuse("pad one record too long", "pad_size", write_archive("delta", contents, bytes(right + RECORD)))
    refuse("pad one record too short", "pad_size", write_archive("delta", contents, bytes(right - RECORD)))
    refuse("pad one whole unit too long", "pad_size", write_archive("delta", contents, bytes(right + UNITS["delta"])))
    refuse("a size that runs past the end of the archive", "past_the_end",
           header("delta.json", 8**11 - 1) + good[RECORD:])
    swapped = write_member("delta.hmac", contents[1]) + write_member("delta.json", contents[0])
    refuse("the first two members in the other order", "header", swapped + good[len(swapped) :])


def documents() -> list[Document]:
    """Return the vector file of this module."""
    document = Document(
        "backup-archive",
        ["ADR 0015, amendment of 2026-12-22 (byte layouts), item 6 with its note of 2026-12-30",
         "ADR 0015, Security and operational implications (the members of a snapshot in their order)",
         "POSIX.1-2024, pax, ustar Interchange Format (the checksum)"],
        {
            "header": "The 512 bytes of a header are not those of the expected name and the size.",
            "past_the_end": "A member runs past the end of the archive.",
            "pad_size": "pad has another size than the rule gives.",
            "not_zero": "pad or the fill of a member holds a byte other than zero.",
            "end_records": "pad is not followed by exactly 1,024 zero bytes.",
        },
        text_form=False,
    )
    contents = (b'{"made-up":"json"}', made_up(0x60, 32), b"made-up database, " * 2)
    for kind, unit in UNITS.items():
        data = write_archive(kind, contents)
        if len(data) % unit or read_archive(kind, data) != contents:
            raise AssertionError(f"{kind}: the archive has another size or does not read back")
        document.record(
            f"archive with {kind}.json", inputs={"members": dict(zip(member_names(kind), (c.hex() for c in contents)))},
            pad_size=pad_size(tuple(map(len, contents)), unit), bytes=described("The bytes of the parts.", data),
            **_shown(kind, data),
        )
    unit = UNITS["delta"]
    # The headers of the first three members take 1,536 bytes and those of a one-byte JSON and a MAC two records.
    before_database = 3 * RECORD + 2 * RECORD
    for name, database, expected in (
        ("the first three members end on the boundary", unit - before_database, unit - RECORD - END_SIZE),
        ("pad has size 0", unit - before_database - RECORD - END_SIZE, 0),
        ("pad has size 0, last record of the database filled by one byte less", unit - before_database - 1537, 0),
        ("one byte more than for size 0", unit - before_database - RECORD - END_SIZE + 1, unit - RECORD),
    ):
        sizes = (1, 32, database)
        # Zero bytes stand for the database, so that the archive is short to show.
        edge = (b"x", made_up(0x60, 32), bytes(database))
        data = write_archive("delta", edge)
        if pad_size(sizes, unit) != expected or read_archive("delta", data) != edge:
            raise AssertionError(f"{name}: {pad_size(sizes, unit)}")
        document.record(
            f"size of pad in a change delta: {name}", inputs={"member_sizes": list(sizes)}, pad_size=expected,
            bytes=described("The bytes of the parts.", data), **_shown("delta", data),
        )
    _add_refusals(document, contents)
    return [document]
