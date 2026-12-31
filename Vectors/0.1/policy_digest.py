"""Vectors of the policy digest (ADR 0016, amendment of 2026-12-22, Decision 4, with its later amendments)."""

from typing import Any

from codec import (
    U64, U64_MAX, Bool, Document, Enum, Identifier, Layout, List, Optional, Refused, Struct, Text, described,
    encoded_label, made_up, prefixed, sha256,
)

LABEL = "policy-digest/v1"
API_KEY, LOGIN, CANARY = 1, 3, 9
ACTIVE, PENDING, DELETED = 1, 2, 3
FREE = 1
BLIND, VISIBLE = 1, 2
API_HOST, WEBSITE_HOST = 1, 2
ITEM_CAP, PLACE_CAP, LIMIT_CAP = 1_048_576, 64, 16
PATH_CAP = 1_024
HOST_CAP = 253
EMPTY_SIZE = 27
CANARY_SIZE = 25


# For each kind of record its mark, whether it can have an injected header, and the kind of its places.
RECORD_FORMS = {API_KEY: (BLIND, True, API_HOST), LOGIN: (VISIBLE, False, WEBSITE_HOST)}


def _check_item(item: dict[str, Any]) -> None:
    """Refuse a guard level that 0.1 does not have, and a form that no item of the type has in 0.1."""
    if item["guard_level"] != FREE:
        raise Refused("guard_level")
    if item["item_type"] == CANARY:
        if (item["status"], item["mark"], item["header"], item["places"]) != (ACTIVE, BLIND, None, []):
            raise Refused("canary_form")
        return
    mark, may_have_header, place_kind = RECORD_FORMS[item["item_type"]]
    if item["mark"] != mark or item["header"] and not may_have_header or any(
        place["kind"] != place_kind for place in item["places"]
    ):
        raise Refused("record_form")


def _check_policy(policy: dict[str, Any]) -> None:
    """Refuse a place id that stands in two items, and a second canary."""
    places = [place["place_id"] for item in policy["items"] for place in item["places"]]
    if len(set(places)) != len(places):
        raise Refused("duplicate")
    if [item["item_type"] for item in policy["items"]].count(CANARY) > 1:
        raise Refused("second_canary")


PLACE = Struct((
    ("place_id", Identifier()), ("kind", Enum(frozenset({API_HOST, WEBSITE_HOST}))), ("scheme", Enum(frozenset({1}))),
    ("host", Text(1, HOST_CAP)), ("port", U64(1, 65_535)), ("recorded_as_private", Bool()),
    ("status", Enum(frozenset({1, 2, 3, 4}))),
))
ITEM = Struct((
    ("item_id", Identifier()),
    ("item_type", Enum(frozenset({API_KEY, LOGIN, CANARY}))),
    ("status", Enum(frozenset({ACTIVE, PENDING, DELETED}))), ("guard_level", Enum(frozenset({FREE, 2, 3}))),
    ("mark", Enum(frozenset({BLIND, VISIBLE}))),
    ("header", Optional(Struct((("name", Text(1, 64)), ("prefix", Text(0, 32)))))),
    ("places", List(PLACE, PLACE_CAP, key=lambda place: place["place_id"])),
), _check_item)
LIMIT = Struct((("kind", Enum(frozenset(range(1, 17)))), ("value", U64())))
POLICY = Layout(LABEL, Struct((
    ("items", List(ITEM, ITEM_CAP, key=lambda item: item["item_id"])),
    ("backup_place_1", Optional(Text(1, PATH_CAP))), ("backup_place_2", Optional(Text(1, PATH_CAP))),
    ("write_limits", List(LIMIT, LIMIT_CAP, key=lambda limit: limit["kind"])),
), _check_policy))


def in_order(policy: dict[str, Any]) -> dict[str, Any]:
    """Return the policy with each list in its recorded order, whatever the order in which the rows were read."""
    items = [
        item | {"places": sorted(item["places"], key=lambda place: place["place_id"])} for item in policy["items"]
    ]
    return policy | {
        "items": sorted(items, key=lambda item: item["item_id"]),
        "write_limits": sorted(policy["write_limits"], key=lambda limit: limit["kind"]),
    }


def _place(number: int, kind: int = API_HOST, **changed: Any) -> dict[str, Any]:
    """Return a made-up place."""
    return {
        "place_id": made_up(number, 16).hex(), "kind": kind, "scheme": 1, "host": "api.example.com", "port": 443,
        "recorded_as_private": False, "status": 1,
    } | changed


def _item(number: int, item_type: int = API_KEY, **changed: Any) -> dict[str, Any]:
    """Return a made-up active item without a header and without a place."""
    return {
        "item_id": made_up(number, 16).hex(), "item_type": item_type, "status": ACTIVE, "guard_level": FREE,
        "mark": VISIBLE if item_type == LOGIN else BLIND, "header": None, "places": [],
    } | changed


def _policy(*items: dict[str, Any], **changed: Any) -> dict[str, Any]:
    """Return a policy of these items with no backup place and no write limit."""
    return {"items": list(items), "backup_place_1": None, "backup_place_2": None, "write_limits": []} | changed


BEARER = {"name": "Authorization", "prefix": "Bearer "}
KEY_ITEM = _item(0x10, header=BEARER, places=[_place(0x60)])
LOGIN_ITEM = _item(0x20, LOGIN, places=[_place(0x70, WEBSITE_HOST, host="www.example.com")])
CANARY_ITEM = _item(0x30, CANARY)
PATH, SECOND_PATH = "/Volumes/made-up/Kexat", "/Users/made-up/Kexat"
ALL_LIMITS = [{"kind": kind, "value": 1_000 * kind} for kind in range(1, 17)]


def _add(document: Document, name: str, policy: dict[str, Any]) -> bytes:
    """Add a policy as its rows were read, with the input and the digest, and return the digest."""
    ordered = in_order(policy)
    data = POLICY.build(ordered)
    if POLICY.read(data) != ordered:
        raise AssertionError(f"{name}: the bytes do not parse back")
    digest = sha256(data)
    document.record(name, inputs=policy, bytes=data, size=len(data), digest=digest)
    return digest


def _add_items(document: Document) -> None:
    """Add the items and the places that the records list."""
    if len(POLICY.build(_policy())) != EMPTY_SIZE:
        raise AssertionError("the input with nothing in it does not have its stated size")
    if len(ITEM.pack(CANARY_ITEM)) != CANARY_SIZE:
        raise AssertionError("the canary does not have its stated size")
    _add(document, "no item, no backup place and no write limit", _policy())
    _add(document, "an API key with a header and a place", _policy(KEY_ITEM))
    _add(document, "the same item without a header", _policy(KEY_ITEM | {"header": None}))
    _add(document, "a header with an empty prefix", _policy(KEY_ITEM | {"header": BEARER | {"prefix": ""}}))
    _add(document, "a header with its name and its prefix at their caps",
         _policy(KEY_ITEM | {"header": {"name": "n" * 64, "prefix": "p" * 32}}))
    _add(document, "a header name of 1 byte", _policy(KEY_ITEM | {"header": BEARER | {"name": "n"}}))
    _add(document, "a website login", _policy(LOGIN_ITEM))
    _add(document, "a login with no place", _policy(LOGIN_ITEM | {"places": []}))
    for status, title in ((PENDING, "pending owner confirmation"), (DELETED, "deleted")):
        _add(document, f"an item that is {title}", _policy(KEY_ITEM | {"status": status}))
    for status in (2, 3, 4):
        _add(document, f"place status {status}", _policy(KEY_ITEM | {"places": [_place(0x60, status=status)]}))
    _add(document, "a place that is recorded as private",
         _policy(KEY_ITEM | {"places": [_place(0x60, recorded_as_private=True, port=8443)]}))
    longest = ".".join(["a" * 63, "b" * 63, "c" * 63, "d" * 61])
    for name, change in (("a host of 1 byte and port 1", {"host": "a", "port": 1}),
                         ("a host of 253 bytes and port 65,535", {"host": longest, "port": 65_535})):
        _add(document, name, _policy(KEY_ITEM | {"places": [_place(0x60, **change)]}))
    _add(document, "an item with 64 places",
         _policy(LOGIN_ITEM | {"places": [_place(number, WEBSITE_HOST, host="a") for number in range(1, 65)]}))
    _add(document, "the canary alone", _policy(CANARY_ITEM))

    two_places = [_place(0x60), _place(0x61, host="b.example.com")]
    # Ids that a comparison of signed bytes, or one from the last byte on, puts in the other order.
    low, high = b"\x01" + bytes(14) + b"\xff", b"\x80" + bytes(14) + b"\x01"
    low_item, high_item = (KEY_ITEM | {"item_id": number.hex()} for number in (low, high))
    low_place, high_place = (_place(0x60) | {"place_id": number.hex()} for number in (low, high))
    for name, rows, reversed_rows in (
        ("two items", [KEY_ITEM, LOGIN_ITEM], [LOGIN_ITEM, KEY_ITEM]),
        ("two places", [KEY_ITEM | {"places": two_places}], [KEY_ITEM | {"places": two_places[::-1]}]),
        ("two items with the ids 01 .. ff and 80 .. 01", [low_item | {"places": []}, high_item],
         [high_item, low_item | {"places": []}]),
        ("two places with the ids 01 .. ff and 80 .. 01", [KEY_ITEM | {"places": [low_place, high_place]}],
         [KEY_ITEM | {"places": [high_place, low_place]}]),
        ("the canary and an API key", [KEY_ITEM, CANARY_ITEM], [CANARY_ITEM, KEY_ITEM]),
    ):
        first = _add(document, f"{name}, read in ascending order", _policy(*rows))
        if first != _add(document, f"{name}, read in the other order", _policy(*reversed_rows)):
            raise AssertionError(f"{name}: the digest follows the order in which the rows are read")


def _add_settings(document: Document) -> None:
    """Add the backup places and the write limits."""
    _add(document, "backup place: copy 1 alone", _policy(backup_place_1=PATH))
    _add(document, "backup place: both copies", _policy(backup_place_1=PATH, backup_place_2=SECOND_PATH))
    _add(document, "backup place: the same path in both copies", _policy(backup_place_1=PATH, backup_place_2=PATH))
    _add(document, "backup place: copy 2 alone", _policy(backup_place_2=SECOND_PATH))
    _add(document, "backup place: a path of 1 byte in both copies", _policy(backup_place_1="/", backup_place_2="/"))
    _add(document, "backup place: a path of 1,024 bytes", _policy(backup_place_1="/" + "p" * (PATH_CAP - 1)))
    _add(document, "backup place: a relative path, encoded as stored", _policy(backup_place_1="made-up/Kexat"))
    _add(document, "backup place: a path that ends in e and U+0301, encoded as stored",
         _policy(backup_place_1="/Volumes/Cafe\u0301"))
    _add(document, "write limits: all 16", _policy(write_limits=ALL_LIMITS))
    two = [{"kind": 1, "value": 200}, {"kind": 8, "value": 10}]
    if _add(document, "write limits: two, read in ascending order", _policy(write_limits=two)) != _add(
        document, "write limits: the same two, read in the other order", _policy(write_limits=two[::-1])
    ):
        raise AssertionError("the digest follows the order in which the limits are read")
    for value, title in ((0, "0"), (2**63 - 1, "2^63 - 1, the greatest that can be stored"),
                         (U64_MAX, "2^64 - 1, which only a direct call of the encoder can give")):
        _add(document, f"write limits: the value {title}", _policy(write_limits=[{"kind": 1, "value": value}]))
    _add(document, "items, both backup places and all limits together", _policy(
        KEY_ITEM, LOGIN_ITEM, CANARY_ITEM, backup_place_1=PATH, backup_place_2=SECOND_PATH, write_limits=ALL_LIMITS))


def _add_refusals(document: Document) -> None:
    """Add the rows for which no digest is built."""
    zero = "00" * 16
    item_changes = [
        *((f"item type {value}", "bad_enumeration", {"item_type": value}) for value in (0, 2, 4, 5, 6, 7, 8, 10)),
        *((f"item status {value}", "bad_enumeration", {"status": value}) for value in (0, 4)),
        *((f"guard level {value}", "bad_enumeration", {"guard_level": value}) for value in (0, 4)),
        *((f"guard level {value}, which 0.1 does not have", "guard_level", {"guard_level": value}) for value in (2, 3)),
        *((f"mark {value}", "bad_enumeration", {"mark": value}) for value in (0, 3)),
        ("a header with an empty name", "under_length_minimum", {"header": BEARER | {"name": ""}}),
        ("a header name of 65 bytes", "over_length_cap", {"header": BEARER | {"name": "n" * 65}}),
        ("a header prefix of 33 bytes", "over_length_cap", {"header": BEARER | {"prefix": "p" * 33}}),
        ("an item id of zero bytes", "zero_identifier", {"item_id": zero}),
        ("a place id repeated in one item", "duplicate", {"places": [_place(0x60), _place(0x60, host="b.example")]}),
    ]
    for name, check, change in item_changes:
        document.refuse_values(name, check, POLICY, _policy(KEY_ITEM | change))
    for name, item in (
        ("an api_key with mark 2", KEY_ITEM | {"mark": VISIBLE}),
        ("an api_key with a place of kind 2", KEY_ITEM | {"places": [_place(0x60, WEBSITE_HOST)]}),
        ("a login with mark 1", LOGIN_ITEM | {"mark": BLIND}),
        ("a login with an injected header", LOGIN_ITEM | {"header": BEARER}),
        ("a login with a place of kind 1", LOGIN_ITEM | {"places": [_place(0x70)]}),
    ):
        document.refuse_values(name, "record_form", POLICY, _policy(item))
    for name, check, change in (
        *((f"place kind {value}", "bad_enumeration", {"kind": value}) for value in (0, 3)),
        *((f"scheme {value}", "bad_enumeration", {"scheme": value}) for value in (0, 2)),
        *((f"place status {value}", "bad_enumeration", {"status": value}) for value in (0, 5)),
        ("a place that is recorded as private by the byte 0x02", "bad_boolean", {"recorded_as_private": 2}),
        ("an empty host", "under_length_minimum", {"host": ""}),
        ("a host of 254 bytes", "over_length_cap", {"host": "h" * 254}),
        ("port 0", "out_of_range", {"port": 0}),
        ("port 65,536", "out_of_range", {"port": 65_536}),
        ("a place id of zero bytes", "zero_identifier", {"place_id": zero}),
    ):
        document.refuse_values(name, check, POLICY, _policy(KEY_ITEM | {"places": [_place(0x60, **change)]}))
    good = POLICY.build(_policy(KEY_ITEM))
    for name, text in (
        ("host", KEY_ITEM["places"][0]["host"]), ("header name", BEARER["name"]), ("header prefix", BEARER["prefix"]),
    ):
        right, wrong = prefixed(text.encode()), prefixed(b"\xc3\x28" + text.encode()[2:])
        if good.count(right) != 1:
            raise AssertionError(f"the {name} does not stand in the bytes once")
        document.refuse_bytes(f"a {name} that is not valid UTF-8", "not_utf8", POLICY, good.replace(right, wrong))
    many = _policy(LOGIN_ITEM | {"places": [_place(number, WEBSITE_HOST, host="a") for number in range(1, 66)]})
    data = POLICY.pack(many)
    rule = "The vector 'an item with 64 places' with the count 65 and a 65th place."
    for side, action in (("values", lambda: POLICY.build(many)), ("bytes", lambda: POLICY.read(data))):
        document.refuse_call(f"65 places, as {side}", "over_count_cap", action, bytes=described(rule, data),
                             inputs={"place_65": many["items"][0]["places"][64]})
    document.refuse_bytes(
        "1,048,577 items (only the label and the count are shown)", "over_count_cap", POLICY,
        encoded_label(LABEL) + (ITEM_CAP + 1).to_bytes(4, "big"),
    )
    shared = LOGIN_ITEM | {"places": [_place(0x60, WEBSITE_HOST)]}
    document.refuse_values("a place id that stands in two items", "duplicate", POLICY, _policy(KEY_ITEM, shared))
    document.refuse_values("a repeated item id", "duplicate", POLICY,
                           _policy(KEY_ITEM, KEY_ITEM | {"places": [], "status": DELETED}))
    for name, check, change in (
        *((f"the canary with status {value}", "canary_form", {"status": value}) for value in (2, 3)),
        *((f"the canary with guard level {value}", "guard_level", {"guard_level": value}) for value in (2, 3)),
        ("the canary with mark 2", "canary_form", {"mark": VISIBLE}),
        ("the canary with a header", "canary_form", {"header": BEARER}),
        ("the canary with a place", "canary_form", {"places": [_place(0x60)]}),
    ):
        document.refuse_values(name, check, POLICY, _policy(CANARY_ITEM | change))
    document.refuse_values("two items of type 9", "second_canary", POLICY, _policy(CANARY_ITEM, _item(0x40, CANARY)))
    _add_setting_refusals(document)


def _add_setting_refusals(document: Document) -> None:
    """Add the backup places and the write limits for which no digest is built."""
    for copy in ("backup_place_1", "backup_place_2"):
        document.refuse_values(f"{copy}: an empty path", "under_length_minimum", POLICY, _policy(**{copy: ""}))
        document.refuse_values(f"{copy}: a path of 1,025 bytes", "over_length_cap", POLICY,
                               _policy(**{copy: "/" + "p" * PATH_CAP}))
    document.refuse_values("backup_place_1: a path of 1,025 bytes in 513 characters", "over_length_cap", POLICY,
                           _policy(backup_place_1="/" + "\u00e9" * (PATH_CAP // 2)))
    good = POLICY.build(_policy(backup_place_1=PATH))
    document.refuse_bytes("backup_place_1: a path that is not valid UTF-8", "not_utf8", POLICY,
                          good.replace(b"/Vol", b"/\xc3\x28l"))
    for kind in (0, 17):
        document.refuse_values(f"limit kind {kind}", "bad_enumeration", POLICY,
                               _policy(write_limits=[{"kind": kind, "value": 1}]))
    wide = _policy(write_limits=[{"kind": 1, "value": U64_MAX + 1}])
    document.refuse_call("a limit over 8 bytes", "over_width", lambda: POLICY.build(wide), inputs=wide)
    document.refuse_values("a repeated limit kind", "duplicate", POLICY,
                           _policy(write_limits=[{"kind": 1, "value": 1}, {"kind": 1, "value": 2}]))
    for title, value in (("-1", -1), ("1.5", 1.5), ("the text 1", "1")):
        policy = _policy(write_limits=[{"kind": 1, "value": value}])
        document.refuse_call(f"a limit value of {title} (encoder only)", "not_unsigned_integer",
                             lambda: POLICY.build(policy), inputs=policy)


def documents() -> list[Document]:
    """Return the vector file of this module."""
    document = Document(
        "policy-digest",
        ["ADR 0016, amendment of 2026-12-22 (byte layouts), Decision 4",
         "ADR 0016, amendment of 2026-12-23 (the backup place and the write limits in the policy digest)",
         "ADR 0016, amendment of 2026-12-24 (the canary item in the policy digest)",
         "ADR 0016, amendment of 2026-12-30 (the rulings on the nonce and on the kinds of a record)"],
        {
            "guard_level": "The guard level is not Free, the one level of 0.1.",
            "record_form": "The mark, the header or the kind of a place is not one that the item type has in 0.1.",
            "canary_form": "An item of type 9 has another status or mark, a header or a place.",
            "second_canary": "There are two items of type 9.",
        },
        text_form=False,
    )
    _add_items(document)
    _add_settings(document)
    _add_refusals(document)
    return [document]
