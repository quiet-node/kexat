"""Vectors of `manifest.json` and `manifest.hmac` (ADR 0015, amendments of 2026-12-22 and 2026-12-30)."""

import re
from dataclasses import replace
from typing import Any

from anchor import check_floor
from backup import (
    DELTA, K_AUTH, KEYS, LOG_HEAD, SECOND_HEAD, SEGMENT, START_OF_DAY, TIME_MAX, VAULT_ID, BackupFile, build_name,
    counter, entry_hash, hexadecimal, identifier, mac_of, member_text, read_object, snapshot_values, verify_file,
    version, write_object,
)
from codec import (
    HASH_SIZE, U32_MAX, U64_MAX, Bytes, Document, Layout, Refused, Struct, described, encoded_label, made_up, sha256,
)
from value_seal import WRAP_SIZE

MEMBER_CAP = 1024 * 1024
SEGMENT_CAP = 4_096
LARGEST = 880_275
_TEXT = re.compile(r"[\x20\x21\x23-\x5b\x5d-\x7e]{1,32}")


def text(value: str) -> None:
    """Refuse what is not 1 to 32 printable ASCII characters without a quotation mark and a backslash."""
    if not _TEXT.fullmatch(value):
        raise Refused("text_form")


def writer_build(value: str) -> None:
    """Refuse a build that does not have the form of the core floor."""
    text(value)
    check_floor(value)


class Manifest:
    """The JSON member of a snapshot: thirteen string fields and the list of closed segments."""

    kind = "snapshot"
    layout = Layout("backup-manifest/v1", Struct((("member", Bytes(0, MEMBER_CAP)),)))
    fields = (
        ("format_version", version("2")), ("vault_id", identifier), ("epoch", counter(1)), ("log_count", counter()),
        ("log_head", hexadecimal(64)), ("time", counter(0, TIME_MAX)), ("schema_version", counter(1)),
        ("sqlite_version", text), ("sqlcipher_version", text), ("database_sha256", hexadecimal(64)),
        ("kval_wrap", hexadecimal(2 * WRAP_SIZE)), ("writer_build", writer_build), ("canary_item_id", identifier),
    )
    segment_fields = (
        ("segment_id", counter()), ("last_seq", counter(1)), ("log_head", entry_hash),
        ("file_sha256", hexadecimal(64)),
    )

    def pack(self, values: dict[str, Any]) -> bytes:
        """Return the bytes of a member without checking a value."""
        head = {name: value for name, value in values.items() if name != "segments"}
        segments = ",".join(write_object(segment) + "}" for segment in values["segments"])
        return f'{write_object(head)},"segments":[{segments}]}}'.encode()

    def write(self, values: dict[str, Any]) -> bytes:
        """Return the bytes of a member after checking every value."""
        data = self.pack(values)
        if self.read(data) != values:
            raise ValueError("the fields of the manifest expected, in their order")
        return data

    def read(self, data: bytes) -> dict[str, Any]:
        """Return the values of a member, and refuse every byte string that `write` does not give."""
        whole = member_text(data, self.fields)
        values, at = read_object(whole, 0, self.fields)
        opening = ',"segments":['
        if not whole.startswith(opening, at):
            raise Refused("json_form")
        at += len(opening)
        segments: list[dict[str, str]] = []
        while not whole.startswith("]", at):
            if segments:
                if not whole.startswith(",", at):
                    raise Refused("json_form")
                at += 1
            if len(segments) == SEGMENT_CAP:
                raise Refused("over_count_cap")
            segment, at = read_object(whole, at, self.segment_fields)
            if not whole.startswith("}", at):
                raise Refused("json_form")
            at += 1
            segments.append(segment)
        if whole[at:] != "]}":
            raise Refused("json_form")
        self._check_log(segments, int(values["log_count"]), values["log_head"])
        return values | {"segments": segments}

    @staticmethod
    def _check_log(segments: list[dict[str, str]], log_count: int, log_head: str) -> None:
        """Refuse a hole in the segments, last numbers that do not rise and a log head that does not fit."""
        if (log_count == 0) != (log_head == bytes(HASH_SIZE).hex()):
            raise Refused("empty_log_head")
        if any(int(segment["segment_id"]) != place for place, segment in enumerate(segments, start=1)):
            raise Refused("segment_hole")
        for before, after in zip(segments, segments[1:]):
            if int(after["last_seq"]) <= int(before["last_seq"]):
                raise Refused("last_number_not_rising")
        if segments and int(segments[-1]["last_seq"]) > log_count:
            raise Refused("above_log_count")
        if segments and int(segments[-1]["last_seq"]) == log_count and segments[-1]["log_head"] != log_head:
            raise Refused("newest_head_differs")


MANIFEST = Manifest()

CHECKS = {
    "hmac_size": "The .hmac member is not exactly 32 bytes.",
    "mac_mismatch": "The .hmac member is not the MAC of the received JSON member.",
    "json_form": "The member is not one object with exactly the fields of its table, in order, in the one spelling.",
    "format_version": "The format version is not 2.",
    "counter_form": "A counter is not decimal digits without a leading zero.",
    "hex_form": "A value is not lower-case hexadecimal of its exact length.",
    "text_form": "A text is not 1 to 32 printable ASCII characters without a quotation mark and a backslash.",
    "floor_form": "The writer build is not one to three decimal integers that each fit a u32, joined by periods.",
    "segment_hole": "The id of a segment is not its place in the list, counted from 1.",
    "zero_head": "The head of a segment is 32 zero bytes, which stand for no entry.",
    "last_number_not_rising": "The last number of a segment is not above that of the segment before it.",
    "above_log_count": "The last number of the newest segment is above the log count.",
    "newest_head_differs": "The newest segment ends with the newest entry and has another head than the log.",
    "empty_log_head": "The log head is 32 zero bytes and the log is not empty, or the other way round.",
    "name_differs": "The file name does not show the values of the member.",
    "database_digest": "The database member does not have the SHA-256 that the JSON member states.",
}


def _segment(segment_id: int, last_seq: int) -> dict[str, str]:
    """Return a made-up closed segment."""
    return {
        "segment_id": str(segment_id), "last_seq": str(last_seq), "log_head": SECOND_HEAD.hex(),
        "file_sha256": "5a" * 32,
    }


ZERO_HEAD = bytes(HASH_SIZE).hex()
DATABASE = b"made-up vault.sqlite, not a database"
VALUES = {
    "format_version": "2", "vault_id": VAULT_ID.hex(), "epoch": str(KEYS.live_epoch), "log_count": "5310",
    "log_head": LOG_HEAD.hex(), "time": str(START_OF_DAY), "schema_version": "1", "sqlite_version": "3.50.4",
    "sqlcipher_version": "4.21.0 community", "database_sha256": sha256(DATABASE).hex(),
    "kval_wrap": "02" + made_up(0x01, WRAP_SIZE - 1).hex(), "writer_build": "7",
    "canary_item_id": made_up(0x30, 16).hex(),
    "segments": [_segment(1, 4000), _segment(2, 5300)],
}


def _file(member: bytes, **changed: Any) -> BackupFile:
    """Return a snapshot with this JSON member under a valid MAC."""
    name = build_name("snapshot", KEYS.current, snapshot_values())
    return replace(BackupFile(name, member, mac_of(MANIFEST, member), DATABASE), **changed)


def _add_accepted(document: Document) -> None:
    """Add snapshots that pass every check, and the largest member."""
    for name, change in (
        ("a snapshot that passes every check", {}),
        ("no closed segment", {"segments": []}),
        ("epoch 1", {"epoch": "1"}),
        ("time 0", {"time": "0"}),
        ("a snapshot of an empty log", {"log_count": "0", "log_head": ZERO_HEAD, "segments": []}),
        ("the newest last_seq equals the log count",
         {"segments": [_segment(1, 4000), _segment(2, 5310) | {"log_head": LOG_HEAD.hex()}]}),
        ("a writer build of 32 characters", {"writer_build": ".".join([str(U32_MAX)] * 3)}),
        ("a wrap that begins with 01, which only its opening refuses", {"kval_wrap": "01" + VALUES["kval_wrap"][2:]}),
        ("versions of 1 and of 32 characters", {"sqlite_version": " ", "sqlcipher_version": "~" * 32}),
    ):
        good = _file(MANIFEST.write(VALUES | change))
        shown = VALUES | change
        named = snapshot_values(epoch=int(shown["epoch"]), log_count=int(shown["log_count"]), time=int(shown["time"]),
                                log_head8=shown["log_head"][:8])
        good = replace(good, name=build_name("snapshot", KEYS.current, named))
        verify_file(MANIFEST, good)
        document.record(name, inputs=good.shown(), key=K_AUTH)
    member = MANIFEST.write(VALUES)
    for name, data in (("manifest.hmac", member), ("manifest.hmac: an empty JSON member", b"")):
        document.vector(name, MANIFEST.layout, {"member": data.hex()}, key=K_AUTH, hmac=mac_of(MANIFEST, data))
    # The log count is the greatest number too, so the newest segment ends with the newest entry.
    top = U64_MAX - SEGMENT_CAP
    greatest = VALUES | {
        "epoch": str(U64_MAX), "log_count": str(U64_MAX), "time": str(TIME_MAX), "schema_version": str(U64_MAX),
        "log_head": SECOND_HEAD.hex(), "sqlite_version": "s" * 32, "sqlcipher_version": "c" * 32,
        "writer_build": ".".join([str(U32_MAX)] * 3),
        "segments": [_segment(number, top + number) for number in range(1, SEGMENT_CAP + 1)],
    }
    largest = MANIFEST.write(greatest)
    if len(largest) != LARGEST:
        raise AssertionError(f"the largest manifest has {len(largest)} bytes")
    document.record(
        "the largest manifest.json", inputs=greatest | {"segments": {
            "count": SEGMENT_CAP, "first": greatest["segments"][0], "last": greatest["segments"][-1],
            "rule": "Each next segment has a segment_id and a last_seq one higher, and the same two hashes.",
        }}, bytes=described("The bytes of the inputs.", largest), key=K_AUTH, hmac=mac_of(MANIFEST, largest),
    )
    over = MANIFEST.pack(greatest | {
        "segments": [_segment(number, top - 1 + number) for number in range(1, SEGMENT_CAP + 2)]
    })
    document.refuse_call(
        "4,097 segments", "over_count_cap", lambda: MANIFEST.read(over),
        bytes=described("The largest manifest.json with 4,097 segments, each last_seq one lower than there.", over),
        key=K_AUTH, hmac=mac_of(MANIFEST, over),
    )


def _add_mac(document: Document, member: bytes) -> None:
    """Add the ends of the MAC input and the separation of the three labels."""
    layout = MANIFEST.layout
    longest = {"member": (b"x" * MEMBER_CAP).hex()}
    if layout.read(layout.build(longest)) != longest:
        raise AssertionError("a member at its cap does not parse back")
    document.record(
        "manifest.hmac: a member of 1 MiB (one byte repeated; it is no JSON, so only the MAC accepts it)",
        inputs={"byte": "78", "times": MEMBER_CAP}, key=K_AUTH, hmac=mac_of(MANIFEST, b"x" * MEMBER_CAP),
        bytes=described("The MAC input of this member.", layout.build(longest)),
    )
    over = {"member": (b"x" * (MEMBER_CAP + 1)).hex()}
    data = layout.pack(over)
    for side, action in (("encoder", lambda: layout.build(over)), ("bytes", lambda: layout.read(data))):
        document.refuse_call(
            f"manifest.hmac: a member of 1 MiB and one byte, {side}", "over_length_cap", action,
            inputs={"byte": "78", "times": MEMBER_CAP + 1}, bytes=described("The MAC input of this member.", data),
        )
    head = encoded_label("backup-manifest/v1")
    for name, check, change in (("short", "trailing_bytes", -1), ("long", "truncated", 1)):
        document.refuse_bytes(f"manifest.hmac: length one {name}", check, layout,
                              head + (len(member) + change).to_bytes(4, "big") + member)
    macs = {f"{kind.kind}.hmac": mac_of(kind, member).hex() for kind in (MANIFEST, DELTA, SEGMENT)}
    if len(set(macs.values())) != 3:
        raise AssertionError("the labels do not separate the three MACs")
    document.record("the same bytes as each of the three JSON members give three MACs",
                    inputs={"member": member.decode()}, key=K_AUTH, macs=macs)


def _add_refusals(document: Document, member: bytes) -> None:
    """Add what the checks of a snapshot refuse. A changed member has a valid MAC unless the name says otherwise."""
    good, whole = _file(member), member.decode()

    def refuse(name: str, check: str, file: BackupFile) -> None:
        """Add one refusal of a whole file."""
        document.refuse_call(name, check, lambda: verify_file(MANIFEST, file), inputs=file.shown(), key=K_AUTH)

    refuse("a changed byte in the member under the old MAC", "mac_mismatch",
           replace(good, member=member.replace(b'"schema_version":"1"', b'"schema_version":"2"')))
    for size, tag in ((31, good.tag[:31]), (33, good.tag + b"\0"), (64, good.tag.hex().encode())):
        refuse(f"an .hmac member of {size} bytes", "hmac_size", replace(good, tag=tag))
    refuse("a changed byte in vault.sqlite", "database_digest", replace(good, database=b"M" + DATABASE[1:]))
    refuse("an empty JSON member under a valid MAC", "json_form", _file(b""))

    epoch, wrap = '"epoch":"3"', f'"kval_wrap":"{VALUES["kval_wrap"]}"'
    first, second = (write_object(segment) + "}" for segment in VALUES["segments"])
    for name, check, old, new in (
        ("a repeated field", "json_form", epoch, f"{epoch},{epoch}"),
        ("an unknown field", "json_form", epoch, f'{epoch},"note":"1"'),
        ("a missing field", "json_form", f"{epoch},", ""),
        ("two fields out of order", "json_form", f'{epoch},"log_count":"5310"', f'"log_count":"5310",{epoch}'),
        ("a JSON number", "json_form", epoch, '"epoch":3'),
        ("a null", "json_form", epoch, '"epoch":null'),
        ("a space after a comma", "json_form", f",{epoch}", f", {epoch}"),
        ("an escape sequence in a name", "json_form", epoch, '"\\u0065poch":"3"'),
        ("a digit outside ASCII", "json_form", epoch, '"epoch":"\u0663"'),
        ("a leading zero", "counter_form", epoch, '"epoch":"03"'),
        ("a number over the largest u64", "over_width", '"log_count":"5310"', f'"log_count":"{2**64 + 5310}"'),
        ("segments as null", "json_form", f"[{first},{second}]", "null"),
        ("a missing segments field", "json_form", f',"segments":[{first},{second}]', ""),
        ("another name for the segments", "json_form", '"segments":[', '"segmentz":['),
        ("a semicolon between two segments", "json_form", f"{first},", f"{first};"),
        ("a segment that ends with a bracket", "json_form", f"{first},", f"{first[:-1]}],"),
        ("format version 3 is found before a byte outside ASCII", "format_version", whole,
         whole.replace('"format_version":"2"', '"format_version":"3"').replace(epoch, '"epoch":"\u0663"')),
        ("format version 1 with the wrap of 61 bytes that it had", "format_version", whole,
         whole.replace('"format_version":"2"', '"format_version":"1"').replace(
             wrap, f'"kval_wrap":"01{VALUES["kval_wrap"][2:122]}"')),
        ("a comma after the last segment", "json_form", f"{second}]", f"{second},]"),
        ("two segments without a comma", "json_form", f"{first},", first),
        ("a segment with an unknown field", "json_form", f"{second}]", second[:-1] + ',"state":"1"}]'),
        ("a segment without its last field", "json_form", second, second[: second.index(',"file_sha256"')] + "}"),
        ("a line feed between two segments", "json_form", f"{first},", f"{first},\n"),
        ("a wrap in upper-case hexadecimal", "hex_form", wrap, f'"kval_wrap":"{VALUES["kval_wrap"].upper()}"'),
        ("a wrap of 61 bytes", "hex_form", wrap, f'"kval_wrap":"{VALUES["kval_wrap"][:122]}"'),
        ("a wrap of 74 bytes", "hex_form", wrap, f'"kval_wrap":"{VALUES["kval_wrap"]}00"'),
        ("a version text with a quotation mark in an escape sequence", "text_form", '"3.50.4"', '"3.50\\"4"'),
        ("a version text with a backslash", "text_form", '"3.50.4"', '"3.50\\4"'),
        ("a version text with the byte 0x7F", "text_form", '"3.50.4"', '"3.50\x7f4"'),
    ):
        if whole.count(old) != 1:
            raise AssertionError(f"{old} is not in the member once")
        refuse(name, check, _file(whole.replace(old, new).encode()))
    refuse("a byte after the closing brace", "json_form", _file(member + b"\n"))

    for name, check, change in (
        *((f"format version {value}", "format_version", {"format_version": value}) for value in "013"),
        ("a vault id of zero bytes", "zero_identifier", {"vault_id": "00" * 16}),
        ("a canary item id of zero bytes", "zero_identifier", {"canary_item_id": "00" * 16}),
        ("epoch 0", "out_of_range", {"epoch": "0"}),
        ("schema version 0", "out_of_range", {"schema_version": "0"}),
        ("a time after the year 9999", "out_of_range", {"time": str(TIME_MAX + 1)}),
        ("an empty version text", "text_form", {"sqlite_version": ""}),
        ("a version text of 33 characters", "text_form", {"sqlcipher_version": "c" * 33}),
        ("the writer build made-up", "floor_form", {"writer_build": "made-up"}),
        ("the writer build 1.2.3.4", "floor_form", {"writer_build": "1.2.3.4"}),
        ("the writer build 01", "floor_form", {"writer_build": "01"}),
        ("the writer build 4294967296", "floor_form", {"writer_build": str(U32_MAX + 1)}),
        ("segment id 0", "segment_hole", {"segments": [_segment(0, 4000)]}),
        ("a repeated segment id", "segment_hole", {"segments": [_segment(1, 4000), _segment(1, 5300)]}),
        ("segments out of order", "segment_hole", {"segments": [_segment(2, 4000), _segment(1, 5300)]}),
        ("the segment ids 1 and 3", "segment_hole", {"segments": [_segment(1, 4000), _segment(3, 5300)]}),
        ("the single segment id 2", "segment_hole", {"segments": [_segment(2, 4000)]}),
        ("a segment with a log head of zero bytes", "zero_head",
         {"segments": [_segment(1, 4000) | {"log_head": ZERO_HEAD}]}),
        ("last_seq 0", "out_of_range", {"segments": [_segment(1, 0)]}),
        ("last_seq equal to that of the segment before", "last_number_not_rising",
         {"segments": [_segment(1, 4000), _segment(2, 4000)]}),
        ("last_seq below that of the segment before", "last_number_not_rising",
         {"segments": [_segment(1, 4000), _segment(2, 3999)]}),
        ("last_seq above the log count", "above_log_count",
         {"segments": [_segment(1, 4000), _segment(2, 5311)]}),
        ("the newest last_seq equals the log count and its head is another one", "newest_head_differs",
         {"segments": [_segment(1, 4000), _segment(2, 5310)]}),
        ("a log head of zero bytes with entries in the log", "empty_log_head", {"log_head": ZERO_HEAD}),
        ("log count 1 with a log head of zero bytes", "empty_log_head",
         {"log_count": "1", "log_head": ZERO_HEAD, "segments": []}),
        ("log count 0 with another log head", "empty_log_head", {"log_count": "0", "segments": []}),
        ("log count 0 with a closed segment", "above_log_count",
         {"log_count": "0", "log_head": ZERO_HEAD, "segments": [_segment(1, 1)]}),
        ("another vault id than the file name", "name_differs", {"vault_id": made_up(1, 16).hex()}),
        ("another epoch than the file name", "name_differs", {"epoch": "2"}),
        ("another log count than the file name", "name_differs", {"log_count": "5311"}),
        ("another log head than the file name", "name_differs", {"log_head": SECOND_HEAD.hex()}),
        ("another time than the file name", "name_differs", {"time": str(START_OF_DAY + 1)}),
    ):
        refuse(name, check, _file(MANIFEST.pack(VALUES | change)))
    delta_name = build_name("delta", KEYS.current, snapshot_values())
    refuse("the name of a change delta with the same fields", "name_differs", _file(member, name=delta_name))


def documents() -> list[Document]:
    """Return the vector file of this module."""
    document = Document(
        "backup-manifest",
        ["ADR 0015, amendment of 2026-12-22 (byte layouts), items 2, 5 and 12 with its notes of 2026-12-30",
         "ADR 0015, amendment of 2026-12-30 (the wrap of K_val in the manifest)",
         "ADR 0015, amendment of 2026-12-30 (segment ids without a hole, a head of zero bytes, and where the"
         " wrap is checked)",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30"],
        CHECKS,
        text_form=False,
    )
    member = MANIFEST.write(VALUES)
    _add_accepted(document)
    _add_mac(document, member)
    _add_refusals(document, member)
    return [document]
