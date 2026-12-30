"""The key file `vault.key` of release 0.1 (ADR 0008, amendment of 2026-12-22 with its note)."""

from codec import Document, Refused, check_identifier, made_up

MAGIC = b"KEXATKEY"
VERSION = 1
VAULT_ID_SIZE = 16
MK_SIZE = 32
HEAD_SIZE = len(MAGIC) + 1
FILE_SIZE = 57


def encode(vault_id: bytes, mk: bytes) -> bytes:
    """Return the file: magic, format version, vault id, MK."""
    if len(vault_id) != VAULT_ID_SIZE or len(mk) != MK_SIZE:
        raise Refused("part_size")
    check_identifier(vault_id.hex())
    return MAGIC + bytes([VERSION]) + vault_id + mk


def decode(data: bytes) -> tuple[bytes, bytes]:
    """Return the vault id and MK, or refuse by the five checks in the order of the record."""
    if len(data) < HEAD_SIZE:
        raise Refused("too_short")
    if not data.startswith(MAGIC):
        raise Refused("magic")
    if data[len(MAGIC)] != VERSION:
        raise Refused("version")
    if len(data) != FILE_SIZE:
        raise Refused("length")
    vault_id = data[HEAD_SIZE : HEAD_SIZE + VAULT_ID_SIZE]
    check_identifier(vault_id.hex())
    return vault_id, data[HEAD_SIZE + VAULT_ID_SIZE :]


def documents() -> list[Document]:
    """Return the vector file of this module."""
    document = Document(
        "key-file",
        ["ADR 0008, amendment of 2026-12-22 (byte layout of the 0.1 key file)",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30"],
        {
            "too_short": "The file has fewer than 9 bytes.",
            "magic": "The file does not begin with KEXATKEY.",
            "version": "The format version is not 1.",
            "length": "The file does not have exactly 57 bytes.",
            "part_size": "The vault id does not have 16 bytes, or the MK does not have 32 (encoder only).",
        },
    )
    vault_id, mk = made_up(0x80, VAULT_ID_SIZE), made_up(0x20, MK_SIZE)
    good = encode(vault_id, mk)
    if decode(good) != (vault_id, mk):
        raise AssertionError("the key file does not decode to its values")
    document.record("a key file", inputs={"vault_id": vault_id.hex(), "mk": mk.hex()}, bytes=good)
    for name, check, data in (
        ("0 bytes", "too_short", b""),
        ("8 bytes", "too_short", good[:8]),
        ("9 bytes", "length", good[:9]),
        ("56 bytes", "length", good[:-1]),
        ("58 bytes", "length", good + b"\n"),
        ("a wrong magic", "magic", b"KEXATKEX" + good[8:]),
        ("a magic in lower case", "magic", good[:8].lower() + good[8:]),
        ("format version 0", "version", good[:8] + b"\0" + good[9:]),
        ("format version 2", "version", good[:8] + b"\2" + good[9:]),
        ("a vault id of zero bytes", "zero_identifier", good[:9] + bytes(VAULT_ID_SIZE) + good[25:]),
        ("a wrong magic is found before a wrong version and length", "magic", b"KEXATKEX\2" + good[9:-1]),
        ("a wrong version is found before a wrong length", "version", good[:8] + b"\2" + good[9:-1]),
        ("a wrong length is found before a zero vault id", "length", good[:9] + bytes(VAULT_ID_SIZE) + good[25:-1]),
        ("58 bytes are found before a zero vault id", "length", good[:9] + bytes(VAULT_ID_SIZE) + good[25:] + b"\n"),
    ):
        document.refuse_call(name, check, lambda: decode(data), bytes=data)
    for id_size, mk_size in ((15, 33), (17, 31), (15, 32), (17, 32), (16, 31), (16, 33)):
        parts = made_up(0x80, id_size), made_up(0x20, mk_size)
        document.refuse_call(
            f"a vault id of {id_size} bytes and an MK of {mk_size} (encoder only)", "part_size", lambda: encode(*parts),
            inputs={"vault_id": parts[0].hex(), "mk": parts[1].hex()},
        )
    zero = bytes(VAULT_ID_SIZE)
    document.refuse_call(
        "a vault id of zero bytes, encoder", "zero_identifier", lambda: encode(zero, mk),
        inputs={"vault_id": zero.hex(), "mk": mk.hex()},
    )
    document.not_made(
        "the opening checks (link, file type, owner, mode, link count, access control list) and the writer in a"
        " directory with an inheritable entry",
        "They test calls of the operating system on a file, not the bytes in it.",
    )
    return [document]
