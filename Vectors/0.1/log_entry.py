"""Vectors of the log entry hash and of the chain (ADR 0014, amendments of 2026-12-22 to 2026-12-30)."""

from dataclasses import dataclass
from typing import Any

from codec import (
    HASH_SIZE, U32_MAX, U64, U64_MAX, Document, Enum, Layout, Optional, PaddedText, Raw, Refused, Struct, Text,
    ZeroWhenEmpty, described, encoded_label, made_up, prefixed, refusal_of, sha256,
)

LABEL = "log-entry/v1"
ZERO_HASH = bytes(HASH_SIZE).hex()
NO_APPROVAL = bytes(16).hex()
HOST_CAP = 253
HOST_WIDTH = 257
PORT_MAX = 65_535
PROGRAM_CAP = 1_024
AGENT_TEXT_CAP = 1_120
SMALLEST, LARGEST = 400, 2_564

# 43 and 44 are assigned to nothing (note of 2026-12-30).
EVENT_TYPES = frozenset({*range(1, 43), 45})
# 24 is refused as long as PRD OQ-169 is open, because its meaning rests on that ruling (note of 2026-12-30).
REASON_CODES = frozenset(range(1, 30)) - {24}


NO_PLACE = {"host": "", "port": 0}
NO_CALLER = {"program_label": None, "program_start_time": None, "audit_session_id": None}
_NO_SUBJECT = {"item": None, "version": None, "place": NO_PLACE, "reason_code": None}
# The empty form of each field that the table of event types covers.
_EMPTY = NO_CALLER | _NO_SUBJECT | {"agent_text": ""}


@dataclass(frozen=True)
class TypeRule:
    """One row of the table of event types: the fields that are filled, those that are empty, and the count."""

    filled: tuple[str, ...] = ()
    empty: tuple[str, ...] = ()
    only_one: bool = False


_REST = TypeRule(only_one=True)
TYPE_RULES = {event_type: _REST for event_type in sorted(EVENT_TYPES)} | {
    1: TypeRule(filled=("item", "version", "place")),
    **dict.fromkeys(range(2, 5), TypeRule(filled=("item", "version"))),
    **dict.fromkeys(range(5, 11), TypeRule(filled=("item", "version"), only_one=True)),
    **dict.fromkeys(range(11, 22), TypeRule(filled=("program_label", "reason_code"))),
    24: TypeRule(
        filled=("program_label", "reason_code"),
        empty=("program_start_time", "audit_session_id", "item", "version", "place", "agent_text"),
    ),
    **dict.fromkeys((25, 26), TypeRule(empty=tuple(_EMPTY))),
    39: TypeRule(filled=("item", "version")),
    40: TypeRule(empty=tuple(_NO_SUBJECT)),
    **dict.fromkeys((41, 42, 45), TypeRule(empty=tuple(_EMPTY), only_one=True)),
}
# With a count of 1 an entry of these types stands for a request of one caller.
REQUEST_TYPES = frozenset({*range(1, 22), 39, 40})


def _check_place(place: dict[str, Any]) -> None:
    """Refuse a host without a port and a port without a host. The empty case has neither."""
    if place["host"] and not place["port"]:
        raise Refused("host_without_port")
    if place["port"] and not place["host"]:
        raise Refused("port_without_host")


def _check_content(entry: dict[str, Any]) -> None:
    """Refuse times and fields that contradict the count or the event type (note of 2026-12-30)."""
    rule, count = TYPE_RULES[entry["event_type"]], entry["count"]
    if entry["time"] != entry["first_time"] or count == 1 and entry["last_time"] != entry["first_time"]:
        raise Refused("times_differ")
    if any(entry[name] == _EMPTY[name] for name in rule.filled):
        raise Refused("field_empty")
    if any(entry[name] != _EMPTY[name] for name in rule.empty):
        raise Refused("field_not_empty")
    if rule.only_one and count != 1:
        raise Refused("count_not_one")
    if entry["event_type"] in REQUEST_TYPES and count == 1 and entry["program_label"] is None:
        raise Refused("caller_missing")


def _check_entry(entry: dict[str, Any]) -> None:
    """Refuse a version of no item, every approval reference but the reserved constant, and wrong content."""
    if entry["version"] is not None and entry["item"] is None:
        raise Refused("version_without_item")
    if entry["approval_reference"] != NO_APPROVAL:
        raise Refused("approval_reference")
    _check_content(entry)


PLACE = Struct((("host", PaddedText(HOST_WIDTH, HOST_CAP)), ("port", U64(maximum=PORT_MAX))), _check_place)

ENTRY = Layout(LABEL, Struct((
    ("previous_hash", Raw(HASH_SIZE)),
    ("layout_version", Enum(frozenset({1}))),
    ("sequence_number", U64(minimum=1)),
    ("time", U64()),
    ("program_label", Optional(Text(1, PROGRAM_CAP))),
    ("program_start_time", Optional(U64())),
    ("audit_session_id", Optional(U64(maximum=U32_MAX))),
    ("event_type", Enum(EVENT_TYPES)),
    ("item", ZeroWhenEmpty(Raw(16), 16)),
    ("version", ZeroWhenEmpty(U64(), 8)),
    ("place", PLACE),
    # 0 passes the enumeration here, because the wrapper refuses it by its own check.
    ("reason_code", ZeroWhenEmpty(Enum(frozenset({0, *REASON_CODES})), 1)),
    ("count", U64(minimum=1)),
    ("first_time", U64()),
    ("last_time", U64()),
    ("approval_reference", Raw(16)),
    ("agent_text", Text(0, AGENT_TEXT_CAP)),
), _check_entry))

ENTRY_CHECKS = {
    "host_without_port": "The place has a host and port 0.",
    "port_without_host": "The place has a port and no host.",
    "version_without_item": "The entry has a version number and an empty item.",
    "approval_reference": "The reserved approval reference is not 16 zero bytes.",
    "times_differ": "The time is not the first time, or an entry of one event has another last time.",
    "field_not_empty": "The entry holds a field that its event type leaves empty.",
    "field_empty": "The entry lacks a field that its event type fills.",
    "count_not_one": "An entry of a type that stands for one event has another count.",
    "caller_missing": "An entry of one request has no program label.",
}

PLACE_443 = {"host": "api.example.com", "port": 443}
ITEM = made_up(0x10, 16).hex()
START_OF_DAY = 1_798_588_800
CHANGED = "The bytes of the named vector with the changed fields."


def _entry(previous_hash: str, sequence_number: int, event_type: int, **changed: Any) -> dict[str, Any]:
    """Return an entry of one event with a caller and with every other field empty, then the changed fields."""
    time = changed.get("time", START_OF_DAY + sequence_number)
    entry = {
        "previous_hash": previous_hash, "layout_version": 1, "sequence_number": sequence_number, "time": time,
        "program_label": "/made-up/agent", "program_start_time": START_OF_DAY - 60, "audit_session_id": 100_004,
        "event_type": event_type, "item": None, "version": None, "place": NO_PLACE, "reason_code": None, "count": 1,
        "first_time": time, "last_time": time, "approval_reference": NO_APPROVAL, "agent_text": "",
    }
    if changed.keys() - entry.keys():
        raise ValueError("unknown field name")
    return entry | changed


def entry_hash(entry: dict[str, Any]) -> str:
    """Return the entry hash in hexadecimal."""
    return sha256(ENTRY.build(entry)).hex()


def _add(document: Document, name: str, entry: dict[str, Any]) -> bytes:
    """Add an entry with its input bytes and its hash, and return the input bytes."""
    data = document.vector(name, ENTRY, entry, size=len(ENTRY.build(entry)), sha256=entry_hash(entry))
    if not SMALLEST <= len(data) <= LARGEST:
        raise AssertionError(f"{name}: {len(data)} bytes are outside the stated sizes")
    return data


def _add_changed(document: Document, name: str, like: str, entry: dict[str, Any], changed: dict[str, Any]) -> None:
    """Add a passing entry as its difference from the vector `like`, whose values are `entry`."""
    data = ENTRY.build(entry | changed)
    if ENTRY.read(data) != entry | changed:
        raise AssertionError(f"{name}: the bytes do not parse back")
    document.record(name, inputs={"as_in_vector": like, "changed": changed}, bytes=described(CHANGED, data))


def _add_chain(document: Document) -> list[dict[str, Any]]:
    """Add the six entries that the ADR names as one chain, and return them."""
    chain: list[dict[str, Any]] = []
    for name, event_type, changed in (
        ("first entry: setup finished, no caller", 27, NO_CALLER),
        ("second entry, chained to the first: record created", 5, {"item": ITEM, "version": 1, "place": PLACE_443}),
        ("refusal with empty item, version and place", 14, {"reason_code": 1}),
        ("refusal with all four constant-shape fields filled", 12,
         {"item": ITEM, "version": 1, "place": PLACE_443, "reason_code": 2}),
        ("merged entry: five uses, callers with different start times and sessions", 1,
         {"item": ITEM, "version": 1, "place": PLACE_443, "count": 5, "last_time": START_OF_DAY + 45,
          "program_start_time": None, "audit_session_id": None}),
        ("first entry of a new segment: core started", 28, NO_CALLER),
    ):
        previous = entry_hash(chain[-1]) if chain else ZERO_HASH
        chain.append(_entry(previous, len(chain) + 1, event_type, **changed))
        _add(document, name, chain[-1])
    if len(ENTRY.build(chain[2])) != len(ENTRY.build(chain[3])):
        raise AssertionError("the two refusals have inputs of different lengths")
    return chain


def _add_accepted(document: Document, previous: str) -> None:
    """Add the sizes at both ends, the split pair, special entries and the reason codes."""
    smallest = _add(document, "smallest input", _entry(previous, 7, 36, **NO_CALLER))
    longest_host = ".".join(["a" * 63, "b" * 63, "c" * 63, "d" * 61])
    largest = _add(document, "largest input: program label, host and agent text at their caps", _entry(
        previous, 7, 12, program_label="p" * PROGRAM_CAP, audit_session_id=U32_MAX, item=ITEM, version=1,
        place={"host": longest_host, "port": PORT_MAX}, reason_code=2, agent_text="t" * AGENT_TEXT_CAP,
    ))
    if (len(smallest), len(largest), len(longest_host)) != (SMALLEST, LARGEST, HOST_CAP):
        raise AssertionError("the sizes at the ends are not the stated ones")
    split = [
        _add(document, f"split pair: program label {label}, agent text {text}", _entry(
            previous, 7, 21, reason_code=3, program_label=label, agent_text=text))
        for label, text in (("ab", "c"), ("a", "bc"))
    ]
    if split[0] == split[1]:
        raise AssertionError("two field tuples give the same bytes")
    _add(document, "merged entry whose last time is before its first time", _entry(
        previous, 7, 1, item=ITEM, version=1, place=PLACE_443, count=2, last_time=START_OF_DAY - 5))
    # Both numbers have a presence byte of their own, so 0 is a value and each may be there without the other.
    for name, start_time, session_id in (
        ("a caller with start time 0 and audit session id 0", 0, 0),
        ("a caller with start time 0 and no audit session id", 0, None),
        ("a caller with audit session id 0 and no start time", None, 0),
    ):
        _add(document, name, _entry(
            previous, 7, 21, reason_code=3, program_start_time=start_time, audit_session_id=session_id))
    # Two bytes for each character: the caps count bytes.
    _add(document, "program label and agent text at their caps, in half as many characters", _entry(
        previous, 7, 21, reason_code=3, program_label="\u00e9" * (PROGRAM_CAP // 2),
        agent_text="\u00e9" * (AGENT_TEXT_CAP // 2)))
    _add(document, "every number at the greatest value of its field", _entry(
        previous, U64_MAX, 1, item=ITEM, version=U64_MAX, place={"host": "example.com", "port": PORT_MAX},
        count=U64_MAX, time=U64_MAX, first_time=U64_MAX, last_time=U64_MAX, program_start_time=U64_MAX,
        audit_session_id=U32_MAX))
    # The form in which a host is stored is no check of an entry (note of 2026-12-30 on the place).
    _add(document, "a host of 253 bytes in 127 characters", _entry(
        previous, 7, 1, item=ITEM, version=1, place={"host": "\u00e9" * (HOST_CAP // 2) + "h", "port": 443}))
    _add(document, "a host in capital letters", _entry(
        previous, 7, 1, item=ITEM, version=1, place={"host": "EXAMPLE.COM", "port": 443}))
    _add(document, "a host with a line feed, which only a display escapes", _entry(
        previous, 7, 1, item=ITEM, version=1, place={"host": "example.com\n", "port": 443}))
    _add(document, "a caller whose program cannot be read", _entry(
        previous, 7, 21, reason_code=3, program_label="unknown program"))
    for reason, meaning, event_type, changed in (
        (25, "private_address", 12, {"item": ITEM, "version": 1, "place": PLACE_443}),
        (26, "owner_channel_busy", 21, {}),
        (27, "remote_session", 15, {"item": ITEM, "version": 1}),
        (28, "clock_error", 13, {"item": ITEM, "version": 1}),
        (29, "random_error", 16, {}),
    ):
        _add(document, f"reason code {reason}: {meaning}", _entry(
            previous, 7, event_type, reason_code=reason, **changed))
    refusal = _typed_entry(previous, 21)
    for reason in range(4, 24):
        _add_changed(document, f"reason code {reason}", "event type 21", refusal, {"reason_code": reason})


def _add_places(document: Document) -> None:
    """Add the place field alone, where one more zero byte in the text changes the length and so the bytes."""
    field = PaddedText(HOST_WIDTH, HOST_CAP)
    places = {"empty place": "", "a place": "example.com", "the same place followed by 0x00": "example.com\0"}
    packed = [field.pack(host) for host in places.values()]
    if len(set(packed)) != len(packed) or {len(data) for data in packed} != {HOST_WIDTH}:
        raise AssertionError("two places give the same bytes or another width")
    for name, data in zip(places, packed):
        document.record(f"rule 17, host part of the place only: {name}", inputs={"host": places[name]}, bytes=data)


def _typed_entry(previous: str, event_type: int) -> dict[str, Any]:
    """Return a passing entry of one event of the type, with no field filled beyond its row and its caller."""
    rule = TYPE_RULES[event_type]
    values = {"item": ITEM, "version": 1, "place": PLACE_443, "reason_code": 2}
    caller = {} if event_type in REQUEST_TYPES else NO_CALLER
    if "program_label" in rule.filled:
        caller = caller | {"program_label": "/made-up/agent"}
    return _entry(previous, 7, event_type, **caller, **{name: values[name] for name in rule.filled if name in values})


def _add_types(document: Document, previous: str) -> None:
    """Add, for each event type, a passing entry, a merged one where the type merges, and a refusal for each cell."""
    filled = {
        "program_label": "/made-up/agent", "program_start_time": START_OF_DAY - 60, "audit_session_id": 100_004,
        "item": ITEM, "version": 1, "place": PLACE_443, "reason_code": 2, "agent_text": "text",
    }
    merged = {"count": 2, "last_time": START_OF_DAY + 50}
    for event_type, rule in TYPE_RULES.items():
        like, entry = f"event type {event_type}", _typed_entry(previous, event_type)
        _add(document, like, entry)
        passing = {"count 2": merged} if not rule.only_one else {}
        if event_type in REQUEST_TYPES and passing and "program_label" not in rule.filled:
            passing["count 2 and no program label"] = merged | NO_CALLER
        for title, changed in passing.items():
            _add_changed(document, f"{like} with {title}", like, entry, changed)
        if rule.only_one:
            _refuse(document, f"{like} with count 2", "count_not_one", like, entry, merged)
        if event_type in REQUEST_TYPES and "program_label" not in rule.filled:
            _refuse(document, f"{like} with no program label", "caller_missing", like, entry, NO_CALLER)
        for name in rule.filled:
            # With a count of 2 the rule on the caller of one request does not hide the row of the table.
            changed = {name: _EMPTY[name]} | (merged if name == "program_label" else {})
            # A version needs an item in every type, so that rule hides the row where only one of the two is there.
            check = "version_without_item" if name == "item" else "field_empty"
            _refuse(document, f"{like} without {name}", check, like, entry, changed)
        for name in rule.empty:
            check = "version_without_item" if name == "version" else "field_not_empty"
            _refuse(document, f"{like} with {name}", check, like, entry, {name: filled[name]})


def _refuse(
    document: Document, name: str, check: str, like: str, entry: dict[str, Any], changed: dict[str, Any],
) -> None:
    """Add an entry that differs from a named vector and that the encoder and the verifier refuse by one check."""
    refused = entry | changed
    if refusal_of(lambda: ENTRY.build(refused)) != check:
        raise AssertionError(f"{name}: the encoder does not refuse by {check}")
    data = ENTRY.pack(refused)
    document.refuse_call(name, check, lambda: ENTRY.read(data), inputs={"as_in_vector": like, "changed": changed},
                         bytes=described(CHANGED, data))


def _add_refusals(document: Document, previous: str) -> None:
    """Add the refusals of one entry."""
    like = "a refusal with every constant-shape field filled"
    filled = _entry(previous, 7, 12, item=ITEM, version=1, place=PLACE_443, reason_code=2)
    _add(document, like, filled)

    for name, check, values in (
        ("layout version 0", "bad_enumeration", {"layout_version": 0}),
        ("layout version 2", "bad_enumeration", {"layout_version": 2}),
        ("event type 0", "bad_enumeration", {"event_type": 0}),
        ("event type 43, assigned to nothing", "bad_enumeration", {"event_type": 43}),
        ("event type 44, assigned to nothing", "bad_enumeration", {"event_type": 44}),
        ("event type 46, one past the last", "bad_enumeration", {"event_type": 46}),
        ("reason code 30, one past the last", "bad_enumeration", {"reason_code": 30}),
        ("sequence number 0", "out_of_range", {"sequence_number": 0}),
        ("count 0", "out_of_range", {"count": 0}),
        ("reason code 24, without a settled meaning", "bad_enumeration", {"reason_code": 24}),
        ("count 1 with a later first and last time", "times_differ",
         {"first_time": START_OF_DAY + 8, "last_time": START_OF_DAY + 8}),
        ("count 1 with an earlier first and last time", "times_differ",
         {"first_time": START_OF_DAY + 6, "last_time": START_OF_DAY + 6}),
        ("count 1 with a later first time alone", "times_differ", {"first_time": START_OF_DAY + 8}),
        ("count 1 with an earlier first time alone", "times_differ", {"first_time": START_OF_DAY + 6}),
        ("count 1 with a later last time", "times_differ", {"last_time": START_OF_DAY + 8}),
        ("count 1 with an earlier last time", "times_differ", {"last_time": START_OF_DAY + 6}),
        ("count 2 with a time after the first time", "times_differ", {"count": 2, "time": START_OF_DAY + 8}),
        ("count 2 with a time before the first time", "times_differ", {"count": 2, "time": START_OF_DAY + 6}),
        ("audit session id of 4,294,967,296", "out_of_range", {"audit_session_id": U32_MAX + 1}),
        ("version number with an empty item", "version_without_item", {"item": None}),
        ("approval reference that is not zero", "approval_reference", {"approval_reference": "00" * 15 + "01"}),
        ("a program label of length 0", "under_length_minimum", {"program_label": ""}),
        ("program label one byte over its cap", "over_length_cap", {"program_label": "p" * (PROGRAM_CAP + 1)}),
        ("agent text one byte over its cap", "over_length_cap", {"agent_text": "t" * (AGENT_TEXT_CAP + 1)}),
        ("program label one byte over its cap, in half as many characters", "over_length_cap",
         {"program_label": "\u00e9" * (PROGRAM_CAP // 2) + "p"}),
        ("agent text one byte over its cap, in half as many characters", "over_length_cap",
         {"agent_text": "\u00e9" * (AGENT_TEXT_CAP // 2) + "t"}),
        ("host of 254 bytes", "over_length_cap", {"place": {"host": "h" * (HOST_CAP + 1), "port": 443}}),
        ("host of 254 bytes in 127 characters", "over_length_cap",
         {"place": {"host": "\u00e9" * ((HOST_CAP + 1) // 2), "port": 443}}),
        ("port 0 with a host", "host_without_port", {"place": {"host": "example.com", "port": 0}}),
        ("port with an empty host", "port_without_host", {"place": {"host": "", "port": 443}}),
        ("port 65,536", "out_of_range", {"place": {"host": "example.com", "port": PORT_MAX + 1}}),
    ):
        _refuse(document, name, check, like, filled, values)
    _refuse(document, "a program label of length 0 in an entry without a caller", "under_length_minimum",
            "event type 27", _typed_entry(previous, 27), {"program_label": ""})
    # In the bytes a zero is the empty case, so where the table names no filled field only the encoder can refuse it.
    for name, base, entry, values in (
        ("item id of zeros where an item exists", like, filled,
         {"item": bytes(16).hex(), "version": None}),
        ("version number 0 where a version exists", like, filled, {"version": 0}),
        ("reason code 0 where a reason exists", "event type 22", _typed_entry(previous, 22), {"reason_code": 0}),
    ):
        refused = entry | values
        if refusal_of(lambda: ENTRY.read(ENTRY.pack(refused))):
            raise AssertionError(f"{name}: the verifier refuses it too")
        document.refuse_call(f"{name} (encoder only)", "zero_value", lambda: ENTRY.build(refused),
                             inputs={"as_in_vector": base, "changed": values})

    for field in ("sequence_number", "time", "program_start_time", "version", "count", "first_time", "last_time"):
        wide = {field: U64_MAX + 1}
        document.refuse_call(f"{field} over 8 bytes (encoder only)", "over_width", lambda: ENTRY.build(filled | wide),
                             inputs={"as_in_vector": like, "changed": wide})

    text = ENTRY.build(filled | {"agent_text": "abc"})
    tail = len(b"\0\0\0\3abc")
    document.refuse_bytes("agent text: length one short", "trailing_bytes", ENTRY, text[:-tail] + b"\0\0\0\2abc")
    document.refuse_bytes("agent text: length one long", "truncated", ENTRY, text[:-tail] + b"\0\0\0\4abc")
    document.refuse_bytes("agent text: invalid UTF-8", "not_utf8", ENTRY, text[:-tail] + b"\0\0\0\2\xc3\x28")
    presence = len(encoded_label(LABEL)) + HASH_SIZE + 1 + 8 + 8
    document.refuse_bytes(
        "program label: presence byte 0x02", "bad_presence_byte", ENTRY, text[:presence] + b"\2" + text[presence + 1:]
    )
    label = len(filled["program_label"].encode())
    start_time = presence + 1 + 4 + label
    session_id = start_time + 1 + 8
    for name, at in (("program start time", start_time), ("audit session id", session_id)):
        if text[at] != 1:
            raise AssertionError(f"no presence byte of the {name} at {at}")
        document.refuse_bytes(
            f"{name}: presence byte 0x02", "bad_presence_byte", ENTRY, text[:at] + b"\2" + text[at + 1 :]
        )
    for name, right in (("program label", filled["program_label"]), ("place", PLACE_443["host"])):
        right = prefixed(right.encode())
        if text.count(right) != 1:
            raise AssertionError(f"the {name} does not stand in the bytes once")
        document.refuse_bytes(
            f"{name}: invalid UTF-8", "not_utf8", ENTRY, text.replace(right, right[:4] + b"\xc3\x28" + right[6:])
        )
    host = PLACE_443["host"].encode()
    place = len(host).to_bytes(4, "big") + host
    short = (len(host) - 1).to_bytes(4, "big") + host
    document.refuse_bytes(
        "place: length one short, so that a byte after the text is not zero", "nonzero_padding", ENTRY,
        text.replace(place, short),
    )
    document.refuse_bytes(
        "place: a byte other than zero after the text", "nonzero_padding", ENTRY,
        text.replace(place + b"\0\0", place + b"\0\1"),
    )
    document.refuse_bytes("a byte after the last field", "trailing_bytes", ENTRY, text + b"\0")


def check_stored_hash(data: bytes, stored: str) -> None:
    """Refuse an entry whose stored hash is not the one of its input."""
    if sha256(data).hex() != stored:
        raise Refused("hash_differs")


def check_chain(entries: list[bytes], head: str, last: int) -> None:
    """Refuse a chain that does not go on from `head` and `last`: the start of a log, or the segment before it."""
    for data in entries:
        entry = ENTRY.read(data)
        if entry["previous_hash"] != head or entry["sequence_number"] != last + 1:
            raise Refused("broken_chain")
        head, last = sha256(data).hex(), last + 1


def _chain(chain: list[dict[str, Any]]) -> Document:
    """Return the chain checks inside a segment, at the start of the log, across segments and across a gap."""
    document = Document(
        "log-chain",
        ["ADR 0014, amendment of 2026-12-22 (byte layout), sections 2 and 5",
         "ADR 0014, amendment of 2026-12-27 (the restore entry and the first entry of the log), rules 2 and 3"],
        {
            "broken_chain": "A previous hash or a sequence number does not follow from the entry or segment before.",
            "hash_differs": "The stored hash of an entry is not the SHA-256 of its input.",
        },
    )
    data = [ENTRY.build(entry) for entry in chain]
    # The first segment of the chain holds five entries; the sixth opens the next one.
    closed = {"head": chain[5]["previous_hash"], "last": 5}
    start = {"head": ZERO_HASH, "last": 0}

    def shown(entries: list[bytes], before: dict[str, Any]) -> dict[str, Any]:
        """Return the parts that show one case."""
        return {
            "before": {"head_hash": before["head"], "last_sequence_number": before["last"]},
            "entries": [entry.hex() for entry in entries],
        }

    after_gap = "first entry after a closed segment, or after a segment that a restore flagged as a gap"
    for name, entries, before in (
        ("the whole log from its first entry", data, start),
        ("a log whose first closed segment starts with sequence number 1 and a zero hash", data[:5], start),
        (after_gap, data[5:], closed),
    ):
        check_chain(entries, **before)
        document.record(name, inputs=shown(entries, before))

    def altered(index: int, **changed: Any) -> bytes:
        """Return one entry of the chain with other values."""
        return ENTRY.build(chain[index] | changed)

    other_hash = made_up(0xD0, HASH_SIZE).hex()
    for name, entries, before in (
        ("a changed previous hash", [data[0], altered(1, previous_hash=other_hash)], start),
        ("a sequence number that repeats", [data[0], altered(1, sequence_number=1)], start),
        ("a sequence number that skips one", [data[0], altered(1, sequence_number=3)], start),
        ("a first entry with sequence number 1 and another previous hash", [altered(0, previous_hash=other_hash)],
         start),
        ("a first entry with a zero previous hash and sequence number 2", [altered(0, sequence_number=2)], start),
        ("a log that starts at a higher number while the trust anchors list no segment", data[5:], start),
        (f"{after_gap}: wrong previous hash", [altered(5, previous_hash=other_hash)], closed),
        (f"{after_gap}: wrong sequence number", [altered(5, sequence_number=7)], closed),
        (f"{after_gap}: the two values of a first entry", [altered(5, previous_hash=ZERO_HASH, sequence_number=1)],
         closed),
    ):
        document.refuse_call(name, "broken_chain", lambda: check_chain(entries, **before),
                             inputs=shown(entries, before))
    document.refuse_call(
        "an entry whose stored hash belongs to another entry", "hash_differs",
        lambda: check_stored_hash(data[0], entry_hash(chain[1])),
        inputs={"entry": data[0].hex(), "stored_hash": entry_hash(chain[1])},
    )
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    document = Document(
        "log-entry",
        ["ADR 0014, amendment of 2026-12-22 (byte layout of the log entry hash), with its notes of 2026-12-30",
         "ADR 0014, amendments of 2026-12-22 and 2026-12-27 (reason codes 25 to 29)",
         "ADR 0014, amendments of 2026-12-27 and 2026-12-28 (event types 41, 42 and 45), with the note of 2026-12-30",
         "ADR 0059, amendments of 2026-12-22 (event types 39 and 40)",
         "ADR 0016, amendment of 2026-12-13, rules 16 and 17"],
        ENTRY_CHECKS,
    )
    chain = _add_chain(document)
    previous = entry_hash(chain[-1])
    _add_accepted(document, previous)
    _add_places(document)
    _add_types(document, previous)
    _add_refusals(document, previous)
    return [document, _chain(chain)]
