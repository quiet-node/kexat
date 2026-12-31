"""Vectors of the value seal and of the K_val wrap, up to the inputs of the AEAD (ADR 0013, ADR 0016)."""

from typing import Any

from codec import (
    U64, U64_MAX, Document, Enum, Identifier, Layout, Raw, Reader, Refused, Struct, described, made_up,
)

NONCE_SIZE = 24
TAG_SIZE = 16
SEAL_FORMAT = 2
WRAP_VERSION = 2
PLAINTEXT_CAP = 1_048_576
OVERHEAD = 1 + NONCE_SIZE + TAG_SIZE
STORED_CAP = PLAINTEXT_CAP + OVERHEAD
KEY_SIZE = 32
WRAP_SIZE = OVERHEAD + KEY_SIZE

VAULT_ID, ITEM_ID, VERSION_ID = made_up(0x80, 16), made_up(0x10, 16), made_up(0x50, 16)
NONCE = made_up(0xC8, NONCE_SIZE)
MADE_UP_TAG = made_up(0xF0, TAG_SIZE)

SEAL_AAD = Layout("item-payload/v1", Struct((
    ("vault_id", Identifier()), ("item_id", Identifier()), ("version_id", Identifier()),
    ("format_byte", Enum(frozenset({SEAL_FORMAT}))),
)))
WRAP_AAD = Layout("kval-wrap/v1", Struct((
    ("format_version", Enum(frozenset({WRAP_VERSION}))), ("vault_id", Identifier()), ("key_epoch", U64(minimum=1)),
)))
WRAP = Layout(None, Struct((
    ("format_version", Enum(frozenset({WRAP_VERSION}))), ("nonce", Raw(NONCE_SIZE)), ("ciphertext", Raw(KEY_SIZE)),
    ("tag", Raw(TAG_SIZE)),
)))

NO_CIPHER = (
    "This program has no cipher. `../known-answers/seals.json` has the stored bytes, which libsodium makes from the"
    " inputs above (ADR 0042, amendment of 2026-12-30, item 4). For a stored form of more than 1024 bytes it has the"
    " size and the SHA-256."
)
CHANGED = (
    "This program has no cipher. The run that made `../known-answers/seals.json` changed each byte of the key and of"
    " the associated data, and the stored bytes. libsodium refused each change, and `refused_changes` counts them. In a"
    " stored form of more than 1024 bytes only the first and the last byte of the ciphertext were changed."
)


def split_stored(stored: bytes) -> dict[str, bytes]:
    """Return the parts of a stored value, or refuse it before the key is used."""
    if not OVERHEAD <= len(stored) <= STORED_CAP:
        raise Refused("seal_length")
    if stored[0] != SEAL_FORMAT:
        raise Refused("seal_format")
    reader = Reader(stored[1:])
    parts = {"nonce": reader.take(NONCE_SIZE), "ciphertext": reader.take(len(stored) - OVERHEAD)}
    return parts | {"tag": reader.take(TAG_SIZE)}


def seal_inputs(associated_data: bytes, plaintext: Any, key: bytes = made_up(0x20, KEY_SIZE)) -> dict[str, Any]:
    """Return the four inputs of the cipher as they stand in a vector."""
    return {"key": key.hex(), "nonce": NONCE.hex(), "associated_data": associated_data.hex(), "plaintext": plaintext}


def check_plaintext(plaintext: bytes) -> None:
    """Refuse a plaintext that the seal does not take."""
    if len(plaintext) > PLAINTEXT_CAP:
        raise Refused("plaintext_cap")


def split_wrap(wrap: bytes) -> dict[str, object]:
    """Return the parts of a wrap, or refuse it before the key is used: the length first, then the version."""
    if len(wrap) != WRAP_SIZE:
        raise Refused("wrap_length")
    if wrap[0] != WRAP_VERSION:
        raise Refused("wrap_version")
    return WRAP.read(wrap)


def _seal() -> Document:
    """Return the vectors of the value seal."""
    document = Document(
        "value-seal",
        ["ADR 0013, amendment of 2026-12-22 (byte layout of the value seal), items 2, 3 and 5",
         "ADR 0013, amendment of 2026-12-30 (XChaCha20-Poly1305 with a random 24-byte nonce)"],
        {
            "seal_format": "The first byte is not 0x02.",
            "seal_length": "The stored form has fewer than 41 bytes or more than 1,048,617.",
            "plaintext_cap": "The plaintext has more than 1,048,576 bytes. Nothing is sealed.",
        },
    )
    ids = {"vault_id": VAULT_ID.hex(), "item_id": ITEM_ID.hex(), "version_id": VERSION_ID.hex()}
    values = ids | {"format_byte": SEAL_FORMAT}
    aad = document.vector("associated data", SEAL_AAD, values)
    if len(aad) != 65:
        raise AssertionError("the associated data is not 65 bytes")
    for name in ids:
        changed = document.vector(
            f"associated data with another {name}", SEAL_AAD, values | {name: made_up(0x01, 16).hex()}
        )
        if changed == aad:
            raise AssertionError(f"{name} is not covered")
        document.refuse_values(f"a zero {name}", "zero_identifier", SEAL_AAD, values | {name: "00" * 16})
    # A cipher may work on several blocks of 64 bytes at once, so the 1300 bytes fill 21 blocks, and no two are equal.
    counting = bytes(step % 251 for step in range(1300))
    for name, plaintext in (("3 bytes", b"abc"), ("no byte", b""), ("1300 bytes, no two blocks of 64 equal", counting)):
        document.record(
            f"inputs of a seal of {name}", inputs=seal_inputs(aad, plaintext.hex()),
            stored_size=len(plaintext) + OVERHEAD,
        )
    check_plaintext(bytes(PLAINTEXT_CAP))
    document.record(
        "inputs of a seal of 1,048,576 bytes",
        inputs=seal_inputs(aad, described("1,048,576 bytes 0x00.", bytes(PLAINTEXT_CAP))), stored_size=STORED_CAP,
    )
    over = bytes(PLAINTEXT_CAP + 1)
    document.refuse_call(
        "a plaintext of 1,048,577 bytes", "plaintext_cap", lambda: check_plaintext(over),
        inputs={"plaintext": described("1,048,577 bytes 0x00.", over)},
    )
    head = bytes([SEAL_FORMAT]) + NONCE
    for name, ciphertext in (("3 bytes", made_up(0x01, 3)), ("no byte", b"")):
        stored = head + ciphertext + MADE_UP_TAG
        document.record(
            f"parts of a stored form with a ciphertext of {name} (ciphertext and tag are made up and do not verify)",
            bytes=stored, **split_stored(stored),
        )
    longest = head + bytes(PLAINTEXT_CAP) + MADE_UP_TAG
    split_stored(longest)
    document.record(
        "the longest stored form", bytes=described(
            "The 25 bytes before the ciphertext of the vectors above, 1,048,576 bytes 0x00, the 16 bytes of their tag.",
            longest,
        ),
    )
    shortest = head + MADE_UP_TAG
    for name, check, stored in (
        ("format byte 0x00", "seal_format", b"\0" + shortest[1:]),
        ("format byte 0x01", "seal_format", b"\1" + shortest[1:]),
        ("format byte 0x03", "seal_format", b"\3" + shortest[1:]),
        ("a form of 40 bytes that begins with 0x01", "seal_length", b"\1" + shortest[1:-1]),
        ("a stored form of 40 bytes", "seal_length", shortest[:-1]),
        ("a stored form of 1 byte", "seal_length", shortest[:1]),
        ("no byte", "seal_length", b""),
    ):
        document.refuse_call(name, check, lambda: split_stored(stored), bytes=stored)
    too_long = longest + b"\0"
    document.refuse_call(
        "a stored form of 1,048,618 bytes", "seal_length", lambda: split_stored(too_long),
        bytes=described("The longest stored form above, then a byte 0x00.", too_long),
    )
    document.not_made("ciphertext and tag of each seal", NO_CIPHER)
    document.not_made("the published vectors of the construction itself",
                      "They follow the rows of F5/SP-10 (ADR 0042, amendment of 2026-12-30, item 4).")
    document.not_made("a changed identifier, nonce, ciphertext or tag, a form with a byte less or more", CHANGED)
    return document


def _wrap() -> Document:
    """Return the vectors of the K_val wrap."""
    document = Document(
        "kval-wrap",
        ["ADR 0016, amendment of 2026-12-22 (byte layouts), Decision 3",
         "ADR 0013, amendment of 2026-12-30 (XChaCha20-Poly1305 with a random 24-byte nonce)",
         "ADR 0016, amendment of 2026-12-30 (the rulings on the nonce and on the kinds of a record)"],
        {"wrap_length": "The wrap is not exactly 73 bytes.", "wrap_version": "The format version is not 2."},
    )
    values = {"format_version": WRAP_VERSION, "vault_id": VAULT_ID.hex(), "key_epoch": 1}
    aad = document.vector("associated data", WRAP_AAD, values)
    if len(aad) != 38:
        raise AssertionError("the associated data is not 38 bytes")
    last_aad = document.vector(
        "associated data with the greatest key epoch", WRAP_AAD, values | {"key_epoch": U64_MAX}
    )
    document.vector("associated data with another vault id", WRAP_AAD, values | {"vault_id": made_up(0x01, 16).hex()})
    document.refuse_values("a zero vault id", "zero_identifier", WRAP_AAD, values | {"vault_id": "00" * 16})
    document.refuse_values("key epoch 0", "out_of_range", WRAP_AAD, values | {"key_epoch": 0})
    for name, data in (("inputs of a wrap", aad), ("inputs of a wrap with the greatest key epoch", last_aad)):
        document.record(
            name, inputs=seal_inputs(data, made_up(0x20, KEY_SIZE).hex(), made_up(0x60, KEY_SIZE)),
            stored_size=WRAP_SIZE,
        )
    wrap = document.vector("parts of a stored wrap (ciphertext and tag are made up and do not verify)", WRAP, {
        "format_version": WRAP_VERSION, "nonce": NONCE.hex(), "ciphertext": made_up(0x01, KEY_SIZE).hex(),
        "tag": MADE_UP_TAG.hex(),
    })
    if split_wrap(wrap) != WRAP.read(wrap):
        raise AssertionError("the checks before the key change the parts")
    for name, check, data in (
        ("a wrap of 72 bytes", "wrap_length", wrap[:-1]),
        ("a wrap of 74 bytes", "wrap_length", wrap + b"\0"),
        ("no byte", "wrap_length", b""),
        ("version 0", "wrap_version", b"\0" + wrap[1:]),
        ("version 1", "wrap_version", b"\1" + wrap[1:]),
        ("version 3", "wrap_version", b"\3" + wrap[1:]),
        ("version 1 in the 61 bytes of the retired form", "wrap_length", b"\1" + wrap[1:61]),
    ):
        document.refuse_call(name, check, lambda: split_wrap(data), bytes=data)
    document.not_made("ciphertext and tag of the wrap", NO_CIPHER)
    document.not_made("a changed vault id, epoch, nonce, ciphertext or tag", CHANGED)
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_seal(), _wrap()]
