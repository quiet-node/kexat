"""Vectors of the version payload and of the canary item (ADR 0051, amendments of 2026-12-23, -24 and -30)."""

from typing import Any

from codec import (
    Bytes, Document, Enum, Layout, Optional, Refused, Struct, Text, described, made_up, refusal_of,
)
from totp import SEED_RECORD, SeedRecord
from value_seal import (
    CHANGED, ITEM_ID, NO_CIPHER, OVERHEAD, SEAL_AAD, SEAL_FORMAT, VAULT_ID, VERSION_ID, seal_inputs,
)

API_KEY, LOGIN, CANARY = 1, 3, 9
PAYLOAD_VERSION = 1
FIELD_CAP = 65_536
LARGEST = 196_708
CANARY_NAME = "kexat setup canary"
CANARY_PAYLOAD = bytes.fromhex("010900000012" + "6b657861742073657475702063616e617279")


def _layout(item_type: int, *fields: tuple[str, Any]) -> Layout:
    """Return the layout of one type: version, type and name, then its own fields."""
    head = (
        ("payload_version", Enum(frozenset({PAYLOAD_VERSION}))), ("item_type", Enum(frozenset({item_type}))),
        ("name", Text(0, FIELD_CAP)),
    )
    return Layout(None, Struct(head + fields))


LAYOUTS = {
    API_KEY: _layout(API_KEY, ("value", Bytes(1, FIELD_CAP))),
    LOGIN: _layout(
        LOGIN, ("password", Optional(Bytes(1, FIELD_CAP))), ("username", Optional(Text(0, FIELD_CAP))),
        ("seed_record", Optional(SeedRecord(25, 79))),
    ),
}


def decode(data: bytes, row_type: int) -> dict[str, Any]:
    """Return the fields of a payload that stands in a row of the given type."""
    if not data:
        raise Refused("truncated")
    if data[0] != PAYLOAD_VERSION:
        raise Refused("payload_version")
    if len(data) < 2:
        raise Refused("truncated")
    if data[1] not in (*LAYOUTS, CANARY):
        raise Refused("item_type")
    if data[1] != row_type:
        raise Refused("other_row_type")
    if row_type == CANARY:
        if data != CANARY_PAYLOAD:
            raise Refused("canary_payload")
        return {"payload_version": PAYLOAD_VERSION, "item_type": CANARY, "name": CANARY_NAME}
    return LAYOUTS[row_type].read(data)


def encode(values: dict[str, Any], row_type: int) -> bytes:
    """Return the payload of the fields. The canary takes none."""
    if values["item_type"] not in LAYOUTS:
        raise Refused("item_type")
    if values["item_type"] != row_type:
        raise Refused("other_row_type")
    return LAYOUTS[row_type].build(values)


def _seed(size: int) -> str:
    """Return a seed record with a made-up seed of `size` bytes, in hexadecimal."""
    return SEED_RECORD.build({
        "record_version": 1, "algorithm": 1, "digits": 6, "period": 30, "seed": made_up(0x41, size).hex(),
    }).hex()


NAME = "made-up record"
KEY_VALUES = {
    "payload_version": PAYLOAD_VERSION, "item_type": API_KEY, "name": NAME, "value": b"made-up-api-key-0001".hex(),
}
SEED = _seed(20)
LOGIN_VALUES = {
    "payload_version": PAYLOAD_VERSION, "item_type": LOGIN, "name": NAME, "password": b"made-up password".hex(),
    "username": "made.up@example", "seed_record": SEED,
}
ABSENT = {"password": None, "username": None, "seed_record": None}


def _cuts(values: dict[str, Any]) -> list[tuple[int, str]]:
    """Return where the record asks for a payload to be cut, each with its place."""
    places, at = [(0, "before the version"), (1, "after the version")], 2
    for name, field in LAYOUTS[values["item_type"]].body.fields[2:]:
        places.append((at, f"before {name}"))
        size = len(field.pack(values[name]))
        if isinstance(field, Optional):
            at, size = at + 1, size - 1
            places.append((at, f"after the presence byte of {name}"))
        places += [
            (at + count, f"after {count} byte{'s' * (count > 1)} of the length of {name}") for count in (1, 2, 3, 4)
        ]
        places.append((at + 5, f"after 1 byte of {name}"))
        at += size
    return [*places, (at - 1, "before the last byte")]


def _add_refused(document: Document, name: str, check: str, data: bytes, row_type: int, **shown: Any) -> None:
    """Add bytes that the decoder refuses."""
    document.refuse_call(
        name, check, lambda: decode(data, row_type), row_type=row_type, **shown,
        bytes=data if len(data) <= 1024 else described("The bytes of the inputs.", data),
    )


def _shown(values: dict[str, Any]) -> dict[str, Any]:
    """Return the fields, each long one by its rule: the byte 0x78 repeated, or U+00E9 repeated and then one 0x78."""
    shown = {}
    for field, value in values.items():
        if len(str(value)) <= 1024:
            shown[field] = value
            continue
        data = bytes.fromhex(value) if field == "password" or field == "value" else value.encode()
        rule = f"{len(data):,} bytes 0x78."
        if data != b"x" * len(data):
            rule = f"{len(data) // 2:,} times the bytes 0xC3A9, then a byte 0x78."
            if data != b"\xc3\xa9" * (len(data) // 2) + b"x":
                raise AssertionError(f"{field}: no rule for the bytes")
        shown[field] = described(rule, data)
    return shown


def _add_both(document: Document, name: str, check: str, base: dict[str, Any], change: dict[str, Any]) -> None:
    """Add values that the encoder refuses and, by the same check, their bytes that the decoder refuses."""
    values = base | change
    if refusal_of(lambda: encode(values, base["item_type"])) != check:
        raise AssertionError(f"{name}: the encoder does not refuse by {check}")
    data = LAYOUTS[base["item_type"]].pack(values)
    _add_refused(document, name, check, data, base["item_type"], inputs=_shown(values))


def _add_accepted(document: Document) -> None:
    """Add a payload of each type, with each optional field alone and each one left out, and each field at its cap."""
    for name, values in (
        ("api_key", KEY_VALUES),
        ("login with every field", LOGIN_VALUES),
        ("login with no password", LOGIN_VALUES | {"password": None}),
        ("login with no username", LOGIN_VALUES | {"username": None}),
        ("login with an empty username", LOGIN_VALUES | {"username": ""}),
        ("login with no seed", LOGIN_VALUES | {"seed_record": None}),
        ("login with none of the three", LOGIN_VALUES | ABSENT),
        ("login with only a password", LOGIN_VALUES | ABSENT | {"password": LOGIN_VALUES["password"]}),
        ("login with only a username", LOGIN_VALUES | ABSENT | {"username": LOGIN_VALUES["username"]}),
        ("login with only a seed", LOGIN_VALUES | ABSENT | {"seed_record": LOGIN_VALUES["seed_record"]}),
        ("api_key with an empty name", KEY_VALUES | {"name": ""}),
        ("login with an empty name", LOGIN_VALUES | {"name": ""}),
        ("api_key with a value of 1 byte", KEY_VALUES | {"value": "00"}),
        ("login with a password of 1 byte that is no text", LOGIN_VALUES | {"password": "ff"}),
        ("login with a seed record of 79 bytes", LOGIN_VALUES | {"seed_record": _seed(64)}),
    ):
        row_type = values["item_type"]
        data = document.vector(name, LAYOUTS[row_type], values, row_type=row_type)
        if decode(data, row_type) != values or encode(values, row_type) != data:
            raise AssertionError(f"{name}: the checks of the row change the payload")
    long_text, long_bytes = "x" * FIELD_CAP, "78" * FIELD_CAP
    greatest = {
        "name": long_text, "password": long_bytes, "username": long_text, "seed_record": _seed(64),
    }
    for name, base, change in (
        ("api_key with its name at the cap", KEY_VALUES, {"name": long_text}),
        ("api_key with its value at the cap", KEY_VALUES, {"value": long_bytes}),
        ("login with its password at the cap", LOGIN_VALUES, {"password": long_bytes}),
        ("login with its username at the cap", LOGIN_VALUES, {"username": long_text}),
        ("the largest payload: a login with every field at its cap", LOGIN_VALUES, greatest),
    ):
        data = encode(base | change, base["item_type"])
        if decode(data, base["item_type"]) != base | change:
            raise AssertionError(f"{name}: the bytes do not parse back")
        document.record(
            name, inputs=_shown(base | change), row_type=base["item_type"],
            bytes=described("The bytes of the inputs.", data),
        )
    if len(data) != LARGEST:
        raise AssertionError(f"the largest payload has {len(data)} bytes")


def _add_cuts_after_absent(document: Document, bare: bytes) -> None:
    """Add the cuts of a login whose last three bytes are the presence bytes 0x00 of its three optional fields."""
    for count, place in ((2, "password"), (1, "username")):
        _add_refused(document, f"login: cut after the presence byte 0x00 of {place}", "truncated", bare[:-count], LOGIN)
    for size in range(len(bare)):
        if refusal_of(lambda: decode(bare[:size], LOGIN)) != "truncated":
            raise AssertionError(f"login with no optional field: the first {size} bytes are taken")


def _add_two_faults(document: Document) -> None:
    """Add payloads whose refusal shows which check comes first: two faults, or the form of another type."""
    long = LAYOUTS[API_KEY].pack(KEY_VALUES | {"value": "78" * (FIELD_CAP + 1)}) + b"\0"
    document.refuse_call(
        "api_key: a value one byte over its cap and a byte after the last field", "over_length_cap",
        lambda: decode(long, API_KEY), row_type=API_KEY,
        bytes=described("The bytes of the case 'api_key: a value one byte over its cap', then a byte 0x00.", long),
    )
    # The presence bytes and the length of this login read as the length 65,536 of an api_key value that ends there.
    both = LAYOUTS[LOGIN].build(LOGIN_VALUES | ABSENT | {"username": "u" * (FIELD_CAP - 3)})
    if LAYOUTS[API_KEY].read(both[:1] + bytes([API_KEY]) + both[2:])["name"] != NAME:
        raise AssertionError("the login does not have the form of an api_key")
    document.refuse_call(
        "a login that has the form of an api_key in a row of type 1", "other_row_type", lambda: decode(both, API_KEY),
        row_type=API_KEY, bytes=described(
            f"A login with the name '{NAME}', no password, a username of 65,533 letters u and no seed.", both),
    )
    login = LAYOUTS[LOGIN].build(LOGIN_VALUES)
    at = 2 + 4 + len(NAME)
    wrong = login[:at] + b"\2" + login[at + 1 :].replace(b"made.up@", b"\xc3\x28de.up@")
    _add_refused(document, "login: presence byte 0x02 of password and a username that is not valid UTF-8",
                 "bad_presence_byte", wrong, LOGIN)
    value = LAYOUTS[API_KEY].build(KEY_VALUES)
    at = 2 + 4 + len(NAME)
    too_long = (FIELD_CAP + 1).to_bytes(4, "big")
    _add_refused(document, "api_key: a length of value over its cap and past the end of the payload",
                 "over_length_cap", value[:at] + too_long + value[at + 4 :], API_KEY)
    _add_refused(document, "api_key: a name that is not valid UTF-8 and a length of value past the end of the payload",
                 "not_utf8", value[:6] + b"\xff" + value[7:at] + (FIELD_CAP).to_bytes(4, "big") + value[at + 4 :],
                 API_KEY)


def _add_refusals(document: Document) -> None:
    """Add what the decoder refuses and, where the encoder can be given it, what the encoder refuses too."""
    for title, values in (("api_key", KEY_VALUES), ("login", LOGIN_VALUES)):
        row_type, layout = values["item_type"], LAYOUTS[values["item_type"]]
        good = layout.build(values)
        for version in (0, 2):
            _add_refused(document, f"{title}: payload version {version}", "payload_version",
                         bytes([version]) + good[1:], row_type)
        for item_type in (0, 2, 4, 5, 6, 7, 8, 10):
            changed = values | {"item_type": item_type}
            document.refuse_call(f"{title}: item type {item_type} (encoder only)", "item_type",
                                 lambda: encode(changed, row_type), row_type=row_type, inputs=changed)
            _add_refused(document, f"{title}: item type {item_type}", "item_type",
                         bytes([1, item_type]) + good[2:], row_type)
        # A reader that trusts the type of the row and not the byte in the payload would take these fields.
        _add_refused(document, f"{title}: item type 9 with the fields of the row", "other_row_type",
                     bytes([PAYLOAD_VERSION, CANARY]) + good[2:], row_type)
        for other in (other for other in (API_KEY, LOGIN, CANARY) if other != row_type):
            document.refuse_call(f"{title} for a row of type {other} (encoder only)", "other_row_type",
                                 lambda: encode(values, other), row_type=other, inputs=values)
            _add_refused(document, f"{title} in a row of type {other}", "other_row_type", good, other)
        _add_refused(document, f"{title}: a byte after the last field", "trailing_bytes", good + b"\0", row_type)
        for size, place in _cuts(values):
            _add_refused(document, f"{title}: cut {place}", "truncated", good[:size], row_type)
        for size in range(len(good)):
            if refusal_of(lambda: decode(good[:size], row_type)) != "truncated":
                raise AssertionError(f"{title}: the first {size} bytes are taken")
        if row_type == LOGIN:
            _add_cuts_after_absent(document, layout.build(values | ABSENT))
        _add_both(document, f"{title}: name one byte over its cap", "over_length_cap", values,
                  {"name": "x" * (FIELD_CAP + 1)})
        text = good.replace(NAME.encode(), b"\xc3\x28" + NAME.encode()[2:], 1)
        _add_refused(document, f"{title}: a name that is not valid UTF-8", "not_utf8", text, row_type)
    for name, check, base, change in (
        ("api_key: a value of 0 bytes", "under_length_minimum", KEY_VALUES, {"value": ""}),
        ("api_key: a value one byte over its cap", "over_length_cap", KEY_VALUES, {"value": "78" * (FIELD_CAP + 1)}),
        ("login: a password that is present with 0 bytes", "under_length_minimum", LOGIN_VALUES, {"password": ""}),
        ("login: a password one byte over its cap", "over_length_cap", LOGIN_VALUES,
         {"password": "78" * (FIELD_CAP + 1)}),
        ("login: a username one byte over its cap", "over_length_cap", LOGIN_VALUES,
         {"username": "x" * (FIELD_CAP + 1)}),
        ("login: a username over its cap in bytes and under it in characters", "over_length_cap", LOGIN_VALUES,
         {"username": "\u00e9" * (FIELD_CAP // 2) + "x"}),
        ("login: a seed record of 24 bytes", "under_length_minimum", LOGIN_VALUES, {"seed_record": SEED[:48]}),
        ("login: a seed record of 80 bytes", "over_length_cap", LOGIN_VALUES, {"seed_record": "01" * 80}),
        ("login: 25 zero bytes as the seed record", "seed_record_form", LOGIN_VALUES, {"seed_record": "00" * 25}),
        ("login: a seed record of version 2", "seed_record_form", LOGIN_VALUES, {"seed_record": "02" + SEED[2:]}),
    ):
        _add_both(document, name, check, base, change)
    # A JSON file should hold no lone surrogate, so the file names the code point.
    for title, values, field in (
        ("api_key", KEY_VALUES, "name"), ("login", LOGIN_VALUES, "name"), ("login", LOGIN_VALUES, "username"),
    ):
        document.refuse_call(
            f"{title}: a {field} with a surrogate (encoder only)", "not_utf8",
            lambda: encode(values | {field: "\ud800"}, values["item_type"]), row_type=values["item_type"],
            inputs={"field": field, "code_point": "U+D800"},
        )
    as_canary = KEY_VALUES | {"item_type": CANARY}
    document.refuse_call("item type 9 with the fields of an api_key (encoder only)", "item_type",
                         lambda: encode(as_canary, CANARY), row_type=CANARY, inputs=as_canary)
    good = LAYOUTS[LOGIN].build(LOGIN_VALUES)
    _add_refused(document, "login: a username that is not valid UTF-8", "not_utf8",
                 good.replace(b"made.up@", b"\xc3\x28de.up@"), LOGIN)
    at = 2 + 4 + len(NAME)
    for name in ("password", "username", "seed_record"):
        if good[at] != 1:
            raise AssertionError(f"no presence byte of {name} at {at}")
        _add_refused(document, f"login: presence byte 0x02 of {name}", "bad_presence_byte",
                     good[:at] + b"\2" + good[at + 1:], LOGIN)
        at += 5 + int.from_bytes(good[at + 1 : at + 5], "big")
    key = LAYOUTS[API_KEY].build(KEY_VALUES)
    value = bytes.fromhex(KEY_VALUES["value"])
    for name, check, change in (("short", "trailing_bytes", -1), ("long", "truncated", 1)):
        size = (len(value) + change).to_bytes(4, "big")
        _add_refused(document, f"api_key: length of the value one {name}", check, key[: -len(value) - 4] + size + value,
                     API_KEY)


def _payload() -> Document:
    """Return the vectors of the version payload."""
    document = Document(
        "version-payload",
        ["ADR 0051, amendment of 2026-12-23 (serialization of the version payload in 0.1), with its notes",
         "ADR 0051, amendment of 2026-12-24 (a login with no password), the additional cut",
         "ADR 0051, amendment of 2026-12-30 (the kinds of a record and the edit of a record)",
         "ADR 0045, amendment of 2026-12-22 (byte layout of the TOTP seed record), items 1 to 3"],
        {
            "payload_version": "The payload version is not 1.",
            "item_type": "The item type is not 1, 3 or 9. The encoder refuses 9 as well: a canary takes no fields.",
            "other_row_type": "The item type of the payload is not that of the row.",
            "seed_record_form": "The bytes are not a TOTP seed record.",
        },
    )
    _add_accepted(document)
    _add_refusals(document)
    _add_two_faults(document)
    document.not_made(
        "the empty username stored as absent and the empty name refused by a save, an edit and an import",
        "They are tests of the running core. The payload takes both forms.",
    )
    return document


def _canary() -> Document:
    """Return the payload of the canary item and what the decoder refuses in its place."""
    document = Document(
        "canary-item",
        ["ADR 0051, amendment of 2026-12-24 (the canary item of setup)",
         "ADR 0051, amendment of 2026-12-30 (the kinds of a record and the edit of a record)",
         "ADR 0013, amendments of 2026-12-22 (byte layout of the value seal) and 2026-12-30 (the nonce of 24 bytes)"],
        {
            "payload_version": "The payload version is not 1.",
            "item_type": "The item type is not 1, 3 or 9.",
            "other_row_type": "The item type of the payload is not that of the row.",
            "canary_payload": "The bytes are not exactly the 24 bytes of the canary.",
        },
    )
    values = decode(CANARY_PAYLOAD, CANARY)
    size = CANARY_NAME.encode()
    if CANARY_PAYLOAD != bytes([PAYLOAD_VERSION, CANARY]) + len(size).to_bytes(4, "big") + size:
        raise AssertionError("the 24 bytes do not follow from the fields")
    document.record("the payload of every canary", inputs=values, row_type=CANARY, bytes=CANARY_PAYLOAD,
                    sealed_size=len(CANARY_PAYLOAD) + OVERHEAD)
    aad = SEAL_AAD.build({
        "vault_id": VAULT_ID.hex(), "item_id": ITEM_ID.hex(), "version_id": VERSION_ID.hex(),
        "format_byte": SEAL_FORMAT,
    })
    document.record("inputs of the seal of the canary", inputs=seal_inputs(aad, CANARY_PAYLOAD.hex()),
                    stored_size=len(CANARY_PAYLOAD) + OVERHEAD)
    name_changed = CANARY_PAYLOAD[:-1] + b"z"
    # As long as the payload of the canary, so that no comparison of lengths refuses it.
    short_key = LAYOUTS[API_KEY].build(KEY_VALUES | {"name": "made-up", "value": b"made-up".hex()})
    if len(short_key) != len(CANARY_PAYLOAD):
        raise AssertionError("the short api_key is not as long as the payload of the canary")
    longer_name = CANARY_PAYLOAD[:2] + (19).to_bytes(4, "big") + size + b"s"
    for name, check, data, row_type in (
        ("the payload in a row of type 1", "other_row_type", CANARY_PAYLOAD, API_KEY),
        ("the payload in a row of type 3", "other_row_type", CANARY_PAYLOAD, LOGIN),
        ("the payload of an api_key in a row of type 9", "other_row_type", LAYOUTS[API_KEY].build(KEY_VALUES), CANARY),
        ("the payload of an api_key of 24 bytes in a row of type 9", "other_row_type", short_key, CANARY),
        ("item type 8", "item_type", b"\1\x08" + CANARY_PAYLOAD[2:], CANARY),
        ("one byte of the name changed", "canary_payload", name_changed, CANARY),
        ("a well-formed name of 19 bytes", "canary_payload", longer_name, CANARY),
        ("one byte short", "canary_payload", CANARY_PAYLOAD[:-1], CANARY),
        ("one byte long", "canary_payload", CANARY_PAYLOAD + b"\0", CANARY),
        ("payload version 0", "payload_version", b"\0" + CANARY_PAYLOAD[1:], CANARY),
        ("payload version 2", "payload_version", b"\2" + CANARY_PAYLOAD[1:], CANARY),
    ):
        _add_refused(document, name, check, data, row_type)
    whole_check = "The canary check of ADR 0051 "
    for name, data, check, note in (
        ("one byte of the name changed", name_changed, "canary_payload",
         whole_check + "refuses it in step 4, because its 24 bytes are not those of the canary."),
        ("an api_key", LAYOUTS[API_KEY].build(KEY_VALUES), "other_row_type",
         whole_check + "never opens this seal: step 2"
         " refuses its 85 bytes, because the stored form of a canary has 65."),
        ("an api_key of 24 bytes", short_key, "other_row_type",
         whole_check + "refuses it in step 4 only, because its stored form has the 65 bytes of a canary."),
    ):
        if refusal_of(lambda: decode(data, CANARY)) != check:
            raise AssertionError(f"{name}: the decoder does not refuse the payload by {check}")
        document.record(
            f"inputs of the seal of a canary that is refused after it opens: {name}",
            inputs=seal_inputs(aad, data.hex()), stored_size=len(data) + OVERHEAD,
            note=f"The seal opens under its key, and the decoder refuses the payload by {check}. {note}",
        )
    core = "It is a test of the running core on its database and has no bytes to compare."
    document.not_made("the canary check: no item or two of type 9, a second version, a place, each row field", core)
    document.not_made("a change delta that holds a row of the canary", core)
    document.not_made("a manifest that names another item as the canary", core)
    document.not_made("the ciphertext and the tag of the sealed canary", NO_CIPHER)
    document.not_made(
        "sealed canaries that do not open: a byte short or long, a wrong key", CHANGED,
    )
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_payload(), _canary()]
