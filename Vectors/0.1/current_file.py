"""Vectors of the file `CURRENT`, which names the generation in force (ADR 0016, amendment of 2026-12-30)."""

from codec import U64_MAX, Document, Refused

SIZE_MIN = 2
SIZE_MAX = 21
READ_MAX = 22


def encode(number: int) -> bytes:
    """Return the content for a generation number."""
    if not 1 <= number <= U64_MAX:
        raise Refused("generation_range")
    return b"g%d" % number


def decode(data: bytes) -> int:
    """Return the generation number, or refuse by the six checks in the order of the record."""
    if len(data) < SIZE_MIN:
        raise Refused("too_short")
    if len(data) > SIZE_MAX:
        raise Refused("too_long")
    if data[0] != ord("g"):
        raise Refused("first_byte")
    if any(byte not in b"0123456789" for byte in data[1:]):
        raise Refused("digit")
    if data[1] == ord("0"):
        raise Refused("leading_zero")
    number = int(data[1:])
    if number > U64_MAX:
        raise Refused("over_width")
    return number


def documents() -> list[Document]:
    """Return the vector file of this module."""
    document = Document(
        "current-file",
        ["ADR 0016, amendment of 2026-12-30 (the bytes of the file `CURRENT`)"],
        {
            "too_short": "The file has fewer than 2 bytes.",
            "too_long": "The file has more than 21 bytes. The reader takes at most 22.",
            "first_byte": "The first byte is not `g`.",
            "digit": "A byte after the first is not an ASCII digit.",
            "leading_zero": "The first digit is 0.",
            "generation_range": "The number is not from 1 to the largest u64 (encoder only).",
        },
    )
    for number in (1, 7, 10, U64_MAX):
        data = encode(number)
        if decode(data) != number:
            raise AssertionError("the content does not decode to its number")
        document.record(f"generation {number}", inputs={"generation": number}, bytes=data, text=data.decode())
    for name, check, data in (
        ("the empty file", "too_short", b""),
        ("the letter alone", "too_short", b"g"),
        ("a digit alone", "too_short", b"7"),
        ("22 bytes that are wrong in every other way too", "too_long", b"G" + b"0" * 20 + b"\n"),
        ("22 bytes, a letter and 21 digits", "too_long", b"g" + b"1" * 21),
        ("a number without its letter", "first_byte", b"77"),
        ("an upper-case letter", "first_byte", b"G7"),
        ("a path before the name", "first_byte", b"../g7"),
        ("a space before the name", "first_byte", b" g7"),
        ("a plus sign", "digit", b"g+7"),
        ("a minus sign", "digit", b"g-7"),
        ("a space before the digit", "digit", b"g 7"),
        ("a line feed at the end", "digit", b"g7\n"),
        ("a carriage return and a line feed at the end", "digit", b"g7\r\n"),
        ("a zero byte at the end", "digit", b"g7\0"),
        ("a space at the end", "digit", b"g7 "),
        ("a slash at the end", "digit", b"g7/"),
        ("a digit outside ASCII", "digit", "g\u0667".encode()),
        ("a leading zero and a letter at the end", "digit", b"g07x"),
        ("generation 0", "leading_zero", b"g0"),
        ("a leading zero", "leading_zero", b"g07"),
        ("a leading zero in the longest form, 20 digits", "leading_zero", b"g0" + b"9" * 19),
        ("the largest u64 plus 1", "over_width", b"g18446744073709551616"),
        ("20 digits 9", "over_width", b"g" + b"9" * 20),
    ):
        if len(data) > READ_MAX:
            raise AssertionError("the reader never sees more than 22 bytes")
        document.refuse_call(name, check, lambda: decode(data), bytes=data)
    for number in (0, U64_MAX + 1):
        document.refuse_call(
            f"generation {number} (encoder only)", "generation_range", lambda: encode(number),
            inputs={"generation": number},
        )
    return [document]
