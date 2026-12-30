"""The anchor MAC of release 0.1 (ADR 0016, amendment of 2026-12-22, Decision 5)."""

import re

from codec import (
    U32_MAX, U64, Document, Enum, Layout, List, Optional, Raw, Refused, Struct, Text, described, hmac_sha256, made_up,
)

FLOOR_CAP = 32
SEGMENT_CAP = 4096
SMALLEST_INPUT = 71
GREATEST_INPUT = 200_877

LONG_RULE = (
    "The bytes of the vector 'no policy change and no closed segment' without their last 4, the count {0} as a"
    " u32, then for each number n from 1 to {0}: n as a u64, n as a u64, 32 bytes 0x11, the byte 0x01."
)
STATE_PRESENT = 1
STATE_GAP = 2

_FLOOR_FORM = re.compile(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){0,2}")


def check_floor(floor: str) -> None:
    """Refuse a build string that is not one to three integers of at most 4,294,967,295 joined by periods."""
    if not _FLOOR_FORM.fullmatch(floor) or any(int(part) > U32_MAX for part in floor.split(".")):
        raise Refused("floor_form")


_FLOOR = Text(1, FLOOR_CAP, check_floor)
_ENTRY = Struct((("sequence_number", U64(minimum=1)), ("entry_hash", Raw(32))))
_SEGMENT = Struct(
    (
        ("segment_id", U64(minimum=1)),
        ("last_sequence_number", U64(minimum=1)),
        ("head_hash", Raw(32)),
        ("state", Enum(frozenset({STATE_PRESENT, STATE_GAP}))),
    )
)


def _check_entries(values: dict[str, object]) -> None:
    """Refuse a hash of zero bytes, a hole in the segment ids and last sequence numbers that do not rise."""
    change = values["latest_policy_change"]
    if change is not None and change["entry_hash"] == "00" * 32:
        raise Refused("zero_hash")
    for place, segment in enumerate(values["segment_heads"], start=1):
        if segment["segment_id"] != place:
            raise Refused("segment_hole")
        if segment["head_hash"] == "00" * 32:
            raise Refused("zero_hash")
    last = [segment["last_sequence_number"] for segment in values["segment_heads"]]
    if any(after <= before for before, after in zip(last, last[1:])):
        raise Refused("last_number_not_rising")


ANCHOR_INPUT = Layout(
    "anchor-input/v1",
    Struct(
        (
            ("owner_uid", U64()),
            ("peer_floor", _FLOOR),
            ("core_floor", _FLOOR),
            ("policy_digest", Raw(32)),
            ("latest_policy_change", Optional(_ENTRY)),
            ("segment_heads", List(_SEGMENT, SEGMENT_CAP, key=lambda segment: segment["segment_id"])),
        ),
        _check_entries,
    ),
)


def _segment(segment_id: int, last: int, state: int = STATE_PRESENT) -> dict[str, object]:
    """Return a made-up element of the list of segment heads."""
    return {
        "segment_id": segment_id,
        "last_sequence_number": last,
        "head_hash": made_up(0x30 + segment_id % 16, 32).hex(),
        "state": state,
    }


def _many_segments(count: int) -> list[dict[str, object]]:
    """Return the segment heads that LONG_RULE describes."""
    return [
        {"segment_id": number, "last_sequence_number": number, "head_hash": "11" * 32, "state": STATE_PRESENT}
        for number in range(1, count + 1)
    ]


def _check_sizes(base: dict[str, object]) -> None:
    """Fail unless the smallest and the greatest input have the sizes that Decision 5 states."""
    smallest = ANCHOR_INPUT.build(base | {"peer_floor": "1", "core_floor": "1"})
    longest_floor = "4294967295.4294967295.4294967295"
    greatest = ANCHOR_INPUT.build(
        base
        | {
            "peer_floor": longest_floor,
            "core_floor": longest_floor,
            "latest_policy_change": {"sequence_number": 1, "entry_hash": "11" * 32},
            "segment_heads": [_segment(number, number) for number in range(1, SEGMENT_CAP + 1)],
        }
    )
    if (len(smallest), len(greatest)) != (SMALLEST_INPUT, GREATEST_INPUT):
        raise AssertionError("the anchor input has another size than the record states")


def documents() -> list[Document]:
    """Return the vector file of this module."""
    document = Document(
        "anchor-mac",
        [
            "ADR 0016, amendment of 2026-12-22, Decision 5, with its note of 2026-12-30",
            "ADR 0016, amendments of 2026-12-24, 2026-12-27 and 2026-12-30 on the anchors",
        ],
        {
            "floor_form": "The floor is not one to three integers of at most 4,294,967,295, with no leading zero.",
            "segment_hole": "The id of a segment is not its place in the list, counted from 1.",
            "zero_hash": "The head of a segment or the hash of the policy change is 32 zero bytes: no entry has it.",
            "last_number_not_rising": "A segment does not end after the segment before it.",
        },
    )
    base = {
        "owner_uid": 501,
        "peer_floor": "1.2.0",
        "core_floor": "1.2",
        "policy_digest": made_up(0x60, 32).hex(),
        "latest_policy_change": None,
        "segment_heads": [],
    }
    _check_sizes(base)
    key = made_up(0xA0, 32)
    entry = {"sequence_number": 42, "entry_hash": made_up(0x90, 32).hex()}
    heads = [_segment(1, 17), _segment(2, 40)]
    for name, change in (
        ("no policy change and no closed segment", {}),
        ("a policy change", {"latest_policy_change": entry}),
        ("two closed segments", {"latest_policy_change": entry, "segment_heads": heads}),
        (
            "a flagged gap before a present segment",
            {"latest_policy_change": entry, "segment_heads": [_segment(1, 17, STATE_GAP), _segment(2, 40)]},
        ),
        ("a raised core floor", {"core_floor": "1.3"}),
        ("the longest floor", {"peer_floor": "4294967295.4294967295.4294967295"}),
        ("the floors 1.23 and 4", {"peer_floor": "1.23", "core_floor": "4"}),
        ("the floors 1.2 and 34, the same digits in the same order", {"peer_floor": "1.2", "core_floor": "34"}),
        ("floors of one integer and of 0", {"peer_floor": "7", "core_floor": "0"}),
    ):
        data = ANCHOR_INPUT.build(base | change)
        document.vector(name, ANCHOR_INPUT, base | change, key=key, output=hmac_sha256(key, data))
    data = ANCHOR_INPUT.build(base | {"segment_heads": _many_segments(SEGMENT_CAP)})
    ANCHOR_INPUT.read(data)
    document.record(
        "4,096 segment heads", bytes=described(LONG_RULE.format("4,096"), data), key=key, output=hmac_sha256(key, data)
    )
    for name, check, change in (
        ("segment state 0", "bad_enumeration", {"segment_heads": [_segment(1, 17, 0)]}),
        ("segment state 3", "bad_enumeration", {"segment_heads": [_segment(1, 17, 3)]}),
        ("segment id 0", "out_of_range", {"segment_heads": [_segment(0, 17)]}),
        ("a repeated segment id", "duplicate", {"segment_heads": [_segment(1, 17), _segment(1, 40)]}),
        ("the segment ids 1 and 3", "segment_hole", {"segment_heads": [_segment(1, 17), _segment(3, 40)]}),
        ("the single segment id 2", "segment_hole", {"segment_heads": [_segment(2, 17)]}),
        ("the segment ids 1 and 3, the second a flagged gap", "segment_hole",
         {"segment_heads": [_segment(1, 17), _segment(3, 40, STATE_GAP)]}),
        ("the single segment id 2, a flagged gap", "segment_hole", {"segment_heads": [_segment(2, 17, STATE_GAP)]}),
        ("a hole in the segment ids after a flagged gap", "segment_hole",
         {"segment_heads": [_segment(1, 17, STATE_GAP), _segment(3, 40)]}),
        ("a segment head of zero bytes", "zero_hash",
         {"segment_heads": [_segment(1, 17) | {"head_hash": "00" * 32}]}),
        ("a flagged gap with a head of zero bytes", "zero_hash",
         {"segment_heads": [_segment(1, 17, STATE_GAP) | {"head_hash": "00" * 32}]}),
        ("segment heads out of order", "wrong_order", {"segment_heads": [_segment(2, 17), _segment(1, 40)]}),
        ("latest policy change with a hash of zero bytes", "zero_hash",
         {"latest_policy_change": entry | {"entry_hash": "00" * 32}}),
        ("latest policy change with sequence number 0", "out_of_range",
         {"latest_policy_change": entry | {"sequence_number": 0}}),
        ("last sequence number 0", "out_of_range", {"segment_heads": [_segment(1, 0)]}),
        ("last sequence number 0 in a flagged gap", "out_of_range", {"segment_heads": [_segment(1, 0, STATE_GAP)]}),
        ("two segments with the same last sequence number", "last_number_not_rising",
         {"segment_heads": [_segment(1, 17), _segment(2, 17)]}),
        ("a last sequence number below that of the flagged gap before it", "last_number_not_rising",
         {"segment_heads": [_segment(1, 17, STATE_GAP), _segment(2, 16)]}),
        ("an empty floor", "under_length_minimum", {"peer_floor": ""}),
        ("a floor of 33 bytes", "over_length_cap", {"peer_floor": "1" * 33}),
        ("a floor with a leading zero", "floor_form", {"peer_floor": "1.02"}),
        ("a floor with a leading zero in its first integer", "floor_form", {"peer_floor": "01.2"}),
        ("a floor with a leading zero in its third integer", "floor_form", {"peer_floor": "1.2.03"}),
        ("a floor of four integers", "floor_form", {"core_floor": "1.2.3.4"}),
        ("a floor with an integer of 4,294,967,296", "floor_form", {"core_floor": "1.4294967296"}),
        ("a floor that ends with a period", "floor_form", {"core_floor": "1.2."}),
        ("a floor with a letter", "floor_form", {"core_floor": "1.2b3"}),
        ("a floor with a line feed at its end", "floor_form", {"core_floor": "1.2\n"}),
        ("a floor with a digit outside ASCII", "floor_form", {"core_floor": "1.\u0662"}),
        ("a floor with a digit outside ASCII in its first integer", "floor_form", {"core_floor": "\u0661.2"}),
    ):
        document.refuse_values(name, check, ANCHOR_INPUT, base | change)
    over = base | {"segment_heads": _many_segments(SEGMENT_CAP + 1)}
    data = ANCHOR_INPUT.pack(over)
    shown = described(LONG_RULE.format("4,097"), data)
    for side, action in (("values", lambda: ANCHOR_INPUT.build(over)), ("bytes", lambda: ANCHOR_INPUT.read(data))):
        document.refuse_call(f"4,097 segment heads, as {side}", "over_count_cap", action, bytes=shown)
    present = ANCHOR_INPUT.build(base | {"latest_policy_change": entry})
    # Behind the presence byte stand the entry of 40 bytes and the empty list of 4 bytes.
    at = len(present) - 45
    document.refuse_bytes(
        "presence byte 0x02 before the latest policy change", "bad_presence_byte", ANCHOR_INPUT,
        present[:at] + b"\2" + present[at + 1 :],
    )
    document.not_made(
        "the unlock checks (an older anchor row put back, a missing or flagged segment)",
        "They test what a running core does with its database, not the bytes of a layout.",
    )
    return [document]
