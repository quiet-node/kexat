"""Vectors of the encoding rules, the label registry and HKDF (ADR 0016, amendments of 2026-12-13 and 2026-12-22)."""

import re

from codec import (
    U64, U64_MAX, Bool, Bytes, Document, Enum, Identifier, Layout, List, Optional, PaddedText, Raw, Refused, Struct,
    Text, ZeroWhenEmpty, encoded_label, hkdf_expand, hkdf_extract, made_up,
)

STATEMENT_PREFIX = b"VAULT-APPROVAL\0"
SALT_LABELS = frozenset({"recovery-salt/v1"})

# The labels by the record that names them. The list says nothing about the status of a label.
LABELS = (
    ("ADR 0016, amendment of 2026-12-13, Evidence", (
        "anchor-mac/v1", "backup-age-identity/v1", "backup-auth/v1", "backup-delta/v1", "backup-kval-wrap/v1",
        "backup-manifest/v1", "backup-name/v1", "item-payload/v1", "log-entry/v1", "op-digest/v1", "recovery-salt/v1",
        "sqlcipher-key/v1", "vault/slot-D/v1", "break-glass-wrap/v1", "device-code-hpke/v1", "vault/slot-L/v1",
    )),
    ("ADR 0016, amendment of 2026-12-22, Decision 1", (
        "kval-wrap/v1", "anchor-input/v1", "policy-digest/v1", "backup-segment/v1", "backup-name-delta/v1",
        "backup-name-segment/v1", "backup-superseded/v1",
    )),
    ("ADR 0059, amendment of 2026-12-23 (the import set hash)", ("import-set/v1",)),
    ("ADR 0041, amendment of 2026-12-25", ("update-manifest/v1",)),
)

_LABEL_FORM = re.compile(r"[\x21-\x7e]+/v[1-9][0-9]*", re.ASCII)


def check_label(label: str, is_salt: bool = False) -> None:
    """Refuse a label that breaks the character, length or version-suffix rule (rule 3)."""
    if not 4 <= len(label) <= (63 if is_salt else 64):
        raise Refused("label_length")
    if not _LABEL_FORM.fullmatch(label):
        raise Refused("label_form")


def check_prefix_free(encoded: list[bytes]) -> None:
    """Refuse a set in which one encoded label equals another or begins it (rule 3)."""
    ordered = sorted(encoded)
    # After sorting, a prefix stands directly before some string that it begins.
    if any(after.startswith(before) for before, after in zip(ordered, ordered[1:])):
        raise Refused("label_prefix")


def named_labels(groups: tuple[tuple[str, tuple[str, ...]], ...]) -> list[tuple[str, str]]:
    """Return each label with its record, or refuse a list with two equal encoded labels or one that begins another."""
    named = [(label, record) for record, labels in groups for label in labels]
    check_prefix_free([*(encoded_label(label) for label, _ in named), STATEMENT_PREFIX])
    return named


def _registry() -> Document:
    """Return the registry vectors: every label with its record and encoded form, and what the registry test refuses."""
    document = Document(
        "label-registry",
        ["ADR 0016, amendment of 2026-12-13, rules 2 and 3", *(record for record, _ in LABELS)],
        {
            "label_length": "The label is shorter than 4 bytes or longer than 64, or 63 for a salt label.",
            "label_form": "The label has a character outside 0x21 to 0x7E or no version suffix of the right form.",
            "label_prefix": "Two encoded labels are equal, or one begins another.",
        },
    )
    for label, record in named_labels(LABELS):
        check_label(label, label in SALT_LABELS)
        document.record(label, named_in=record, inputs={"label": label, "salt": label in SALT_LABELS},
                        bytes=encoded_label(label))
    document.record("domain prefix of the approval statement, not a label", bytes=STATEMENT_PREFIX)
    document.record(
        "a version that begins another version is no prefix after encoding",
        inputs={"label": ["x/v1", "x/v10"], "salt": False},
        bytes=[encoded_label("x/v1").hex(), encoded_label("x/v10").hex()],
    )
    check_prefix_free([encoded_label("x/v1"), encoded_label("x/v10")])
    longest, longest_salt = "x" * 61 + "/v1", "x" * 60 + "/v1"
    check_label(longest)
    document.record("label of 64 bytes", inputs={"label": longest, "salt": False}, bytes=encoded_label(longest))
    check_label(longest_salt, is_salt=True)
    document.record("salt label of 63 bytes", inputs={"label": longest_salt, "salt": True},
                    bytes=encoded_label(longest_salt))
    for name, check, label in (
        ("label of 3 bytes", "label_length", "/v1"),
        ("label of 65 bytes", "label_length", "x" + longest),
        ("no version suffix", "label_form", "example"),
        ("version 0", "label_form", "example/v0"),
        ("version with a leading zero", "label_form", "example/v01"),
        ("a space", "label_form", "exam ple/v1"),
        ("a character outside ASCII", "label_form", "ex\u00e4mple/v1"),
        ("a zero byte", "label_form", "exam\0ple/v1"),
    ):
        document.refuse_call(name, check, lambda: check_label(label), inputs={"label": label, "salt": False},
                             bytes=label.encode())
    document.refuse_call(
        "salt label of 64 bytes", "label_length", lambda: check_label(longest, is_salt=True),
        inputs={"label": longest, "salt": True}, bytes=longest.encode(),
    )
    for name, pair in (
        ("the same label twice", [encoded_label("x/v1")] * 2),
        ("labels without their terminator", [b"x/v1", b"x/v10"]),
    ):
        document.refuse_call(
            name, "label_prefix", lambda: check_prefix_free(pair), bytes=[data.hex() for data in pair]
        )
    for name, groups in (
        ("a label that one record names twice", (("first record", ("x/v1", "x/v1")),)),
        ("a label that two records name", (("first record", ("x/v1",)), ("second record", ("y/v1", "x/v1")))),
        ("a label that is the prefix of the approval statement", (("first record", ("VAULT-APPROVAL",)),)),
    ):
        pairs = [(label, record) for record, labels in groups for label in labels]
        document.refuse_call(
            name, "label_prefix", lambda: named_labels(groups),
            inputs={"label": [label for label, _ in pairs], "record": [record for _, record in pairs]},
            bytes=[encoded_label(label).hex() for label, _ in pairs],
        )
    return document


def _field_layout(shown: str, **fields: object) -> Layout:
    """Return a layout with the label `example/v1`, which only these vectors use, and its description."""
    return Layout("example/v1", Struct(tuple(fields.items())), shown=shown)


def _rules() -> Document:
    """Return the vectors and the refusals for each of rules 4 to 12 and 17."""
    document = Document(
        "encoding-rules",
        ["ADR 0016, amendment of 2026-12-13, rules 4 to 12, 16 and 17, with the note of 2026-12-30 in rule 8"],
    )
    document.record("the label of this file", bytes=encoded_label("example/v1"),
                    note="example/v1 is a label for these vectors only and not registered.")
    counters = _field_layout("u64, u64", epoch=U64(), log_count=U64())
    first = document.vector("rule 4: epoch 1 and log count 23", counters, {"epoch": 1, "log_count": 23})
    second = document.vector("rule 4: epoch 12 and log count 3", counters, {"epoch": 12, "log_count": 3})
    pair = _field_layout("text 0 to 8, text 0 to 8", first=Text(0, 8), second=Text(0, 8))
    third = document.vector("rule 4: ab and c", pair, {"first": "ab", "second": "c"})
    fourth = document.vector("rule 4: a and bc", pair, {"first": "a", "second": "bc"})
    if first == second or third == fourth:
        raise AssertionError("two field tuples give the same bytes")

    number = _field_layout("u64", number=U64())
    document.vector("rules 5 and 6: byte order of a u64", number, {"number": 0x0102030405060708})
    document.vector("rule 6: greatest u64", number, {"number": U64_MAX})
    document.vector("rule 12: time in seconds since the Unix epoch", number, {"number": 1_798_588_800})
    document.refuse_bytes("rule 6: u64 of 7 bytes", "truncated", number, number.pack({"number": 1})[:-1])
    document.refuse_bytes("rule 6: u64 of 9 bytes", "trailing_bytes", number, number.pack({"number": 1}) + b"\0")
    for name, check, value in (
        ("rule 6: a value over 8 bytes", "over_width", U64_MAX + 1),
        ("rule 5: a negative value", "not_unsigned_integer", -1),
        ("rule 5: a floating-point number", "not_unsigned_integer", 1.0),
        ("rule 5: a number as a text", "not_unsigned_integer", "1"),
        ("rule 5: a boolean for a number", "not_unsigned_integer", True),
    ):
        document.refuse_encoding(name, check, number, {"number": value})

    small = _field_layout("enumeration 1 2, boolean", kind=Enum(frozenset({1, 2})), flag=Bool())
    document.vector("rule 6: enumeration and boolean", small, {"kind": 2, "flag": True})
    document.refuse_values("rule 6: enumeration 0", "bad_enumeration", small, {"kind": 0, "flag": False})
    document.refuse_values("rule 6: enumeration past the table", "bad_enumeration", small, {"kind": 3, "flag": False})
    document.refuse_values("rule 6: boolean 0x02", "bad_boolean", small, {"kind": 1, "flag": 2})
    document.refuse_encoding("rule 6: an enumeration over 1 byte", "over_width", small, {"kind": 256, "flag": False})

    string = _field_layout("bytes 0 to 8", value=Bytes(0, 8))
    document.vector("rule 7: empty field", string, {"value": ""})
    document.vector("rule 7: three bytes", string, {"value": "616263"})
    head = encoded_label("example/v1")
    document.refuse_bytes("rule 7: length one short", "trailing_bytes", string, head + b"\0\0\0\2abc")
    document.refuse_bytes("rule 7: length one long", "truncated", string, head + b"\0\0\0\4abc")
    document.refuse_values("rule 7: a value over its cap", "over_length_cap", string, {"value": "00" * 9})

    identifier = _field_layout("identifier", identifier=Identifier())
    document.vector("rule 8: identifier", identifier, {"identifier": made_up(0x10, 16).hex()})
    document.refuse_values(
        "rule 8: identifier of 15 bytes", "truncated", identifier, {"identifier": made_up(0x10, 15).hex()}
    )
    document.refuse_values("rule 8: identifier of zero bytes", "zero_identifier", identifier, {"identifier": "00" * 16})
    document.vector("rule 8: identifier with only its last byte set", identifier, {"identifier": "00" * 15 + "01"})

    digest = _field_layout("raw 32", hash=Raw(32))
    document.vector("rule 8: hash", digest, {"hash": made_up(0x20, 32).hex()})
    for name, layout, values in (
        ("identifier of 17 bytes", identifier, {"identifier": made_up(0x10, 17).hex()}),
        ("hash of 33 bytes", digest, {"hash": made_up(0x20, 33).hex()}),
    ):
        document.refuse_encoding(f"rule 8: {name} (encoder only)", "over_width", layout, values)

    optional = _field_layout("optional u64", pending_epoch=Optional(U64()))
    document.vector("rule 9: absent", optional, {"pending_epoch": None})
    document.vector("rule 9: present with value 0", optional, {"pending_epoch": 0})
    document.refuse_bytes(
        "rule 9: presence byte 0x02", "bad_presence_byte", optional, head + b"\2" + (1).to_bytes(8, "big")
    )
    document.refuse_bytes("rule 9: absent with a value after it", "trailing_bytes", optional, head + bytes(9))

    ascending = List(U64(), 4, key=lambda value: value)
    numbers = _field_layout("ascending list 0 to 4 of u64", numbers=ascending)
    document.vector("rule 10: empty list", numbers, {"numbers": []})
    document.vector("rule 10: two elements", numbers, {"numbers": [1, 256]})
    optional_list = _field_layout("optional ascending list 0 to 4 of u64", numbers=Optional(ascending))
    document.vector("rule 10: optional list, absent", optional_list, {"numbers": None})
    document.vector("rule 10: optional list, empty", optional_list, {"numbers": []})
    document.refuse_values("rule 10: repeated element", "duplicate", numbers, {"numbers": [7, 7]})
    document.refuse_values("rule 10: elements out of order", "wrong_order", numbers, {"numbers": [256, 1]})
    document.refuse_values("rule 10: count over the cap", "over_count_cap", numbers, {"numbers": [1, 2, 3, 4, 5]})

    text = _field_layout("text 0 to 16", text=Text(0, 16))
    composed = document.vector("rule 11: precomposed letter", text, {"text": "\u00e9"})
    decomposed = document.vector("rule 11: the same letter with a combining accent", text, {"text": "e\u0301"})
    if composed == decomposed:
        raise AssertionError("a text was normalized")
    # 17 bytes in 9 characters: the cap counts bytes.
    document.refuse_values(
        "rule 7: a text over its cap in bytes", "over_length_cap", text, {"text": "\u00e9" * 8 + "x"}
    )
    document.refuse_bytes("rule 11: invalid UTF-8", "not_utf8", text, head + b"\0\0\0\2\xc3\x28")
    document.refuse_bytes("rule 11: a surrogate", "not_utf8", text, head + b"\0\0\0\3\xed\xa0\x80")
    document.refuse_call(
        "rule 11: a surrogate (encoder only)", "not_utf8", lambda: text.build({"text": "\ud800"}),
        # Some JSON readers refuse a lone surrogate, so the file names the code point.
        inputs={"code_point": "U+D800"},
    )
    document.refuse_bytes("rule 3: another label", "wrong_label", text, encoded_label("example/v2") + bytes(4))
    document.refuse_bytes("rule 3: label without its terminator", "wrong_label", text, head[:-1] + b"\1" + bytes(4))
    _add_constant_shape(document)
    return document


def _add_constant_shape(document: Document) -> None:
    """Add rule 17: a place, an item, a version and a reason code that keep their width when they are empty."""
    place = _field_layout("padded text 0 to 8 in 12", place=PaddedText(12, 8))
    packed = {
        document.vector(f"rule 17: {name}", place, {"place": value})
        for name, value in (("empty place", ""), ("place", "ab"), ("the same place followed by 0x00", "ab\0"))
    }
    if len(packed) != 3 or len({len(data) for data in packed}) != 1:
        raise AssertionError("two places give the same bytes or another width")
    head = encoded_label("example/v1")
    document.refuse_bytes("rule 17: a byte after the text", "nonzero_padding", place, head + b"\0\0\0\2abc" + bytes(5))
    document.refuse_values(
        "rule 17: place over its cap in bytes", "over_length_cap", place, {"place": "\u00e9" * 4 + "x"}
    )
    document.refuse_call(
        "rule 17: a place with a surrogate (encoder only)", "not_utf8", lambda: place.build({"place": "\ud800"}),
        inputs={"code_point": "U+D800"},
    )
    document.refuse_bytes(
        "rule 17: a place with a surrogate", "not_utf8", place, head + b"\0\0\0\3\xed\xa0\x80" + bytes(5)
    )
    subject = _field_layout(
        "raw 16 or zeros, u64 or zeros, enumeration 1 2 or zero",
        item=ZeroWhenEmpty(Raw(16), 16), version=ZeroWhenEmpty(U64(), 8),
        # The 0 stands in the table so that the check of the empty case, and not of the table, refuses it.
        reason_code=ZeroWhenEmpty(Enum(frozenset({0, 1, 2})), 1),
    )
    document.vector(
        "rule 17: empty item, version and reason code", subject, {"item": None, "version": None, "reason_code": None}
    )
    filled = {"item": made_up(0x10, 16).hex(), "version": 1, "reason_code": 2}
    document.vector("rule 17: item, version and reason code", subject, filled)
    document.refuse_values("rule 17: a present item of 15 bytes", "truncated", subject,
                           filled | {"item": made_up(0x10, 15).hex()})
    # In the bytes a zero is the empty case, and a value that is too wide moves the fields after it. So the decoder
    # does not refuse these by the same check.
    for name, check, change in (
        ("item of zero", "zero_value", {"item": "00" * 16}),
        ("version of zero", "zero_value", {"version": 0}),
        ("reason code of zero", "zero_value", {"reason_code": 0}),
        ("item of 17 bytes", "over_width", {"item": made_up(0x10, 17).hex()}),
        ("version over 8 bytes", "over_width", {"version": U64_MAX + 1}),
    ):
        document.refuse_encoding(f"rule 17: a present {name} (encoder only)", check, subject, filled | change)


# RFC 5869 appendix A.1 to A.3, the SHA-256 cases: IKM, salt, info, length, PRK, OKM.
RFC_5869_CASES = (
    (
        "RFC 5869 A.1", b"\x0b" * 22, bytes(range(0x0D)), bytes(range(0xF0, 0xFA)), 42,
        "077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5",
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865",
    ),
    (
        "RFC 5869 A.2", bytes(range(0x50)), bytes(range(0x60, 0xB0)), bytes(range(0xB0, 0x100)), 82,
        "06a6b88c5853361a06104c9ceb35b45cef760014904671014a193f40c15fc244",
        "b11e398dc80327a1c8e7f78c596a49344f012eda2d4efad8a050cc4c19afa97c59045a99cac7827271cb41c65e590e09"
        "da3275600c2f09b8367793a9aca3db71cc30c58179ec3e87c14c01d5c1f3434f1d87",
    ),
    (
        "RFC 5869 A.3", b"\x0b" * 22, b"", b"", 42,
        "19ef24a32c717b167f33a91d6f648bdf96596776afdb6377ac434c1c293ccb04",
        "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8",
    ),
)


def _hkdf() -> Document:
    """Return the published HKDF vectors after comparing this HKDF with them."""
    document = Document("hkdf-rfc5869", ["RFC 5869, appendix A.1 to A.3, https://www.rfc-editor.org/rfc/rfc5869.txt"])
    for name, ikm, salt, info, length, prk, okm in RFC_5869_CASES:
        if hkdf_extract(salt, ikm).hex() != prk or hkdf_expand(bytes.fromhex(prk), info, length).hex() != okm:
            raise AssertionError(f"{name}: this HKDF gives other bytes than the RFC")
        document.record(
            name, inputs={"ikm": ikm.hex(), "salt": salt.hex(), "info": info.hex(), "length": length}, prk=prk, okm=okm
        )
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_registry(), _rules(), _hkdf()]
