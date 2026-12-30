"""Vectors of the delta and segment MACs, their JSON members and the backup names (ADR 0015, 2026-12-22)."""

import hmac
import re
from collections.abc import Callable
from dataclasses import asdict, dataclass, replace
from datetime import datetime, timezone
from typing import Any

from codec import (
    HASH_SIZE, U64, U64_MAX, Bytes, Document, Identifier, Layout, Raw, Refused, Struct, check_identifier,
    described, encoded_label, hmac_sha256, made_up, prefixed, sha256,
)

MEMBER_CAP = 64 * 1024
TAG_SIZE = 16
TIME_MAX = 253_402_300_799  # 99991231T235959Z

K_AUTH = made_up(0x60, HASH_SIZE)
VAULT_ID = made_up(0x80, 16)
LOG_HEAD = made_up(0xE0, HASH_SIZE)
SECOND_HEAD = made_up(0x30, HASH_SIZE)
START_OF_DAY = 1_798_588_800
LEAP_DAY = 1_835_395_200
FIRST_OF_MARCH_2100 = 4_107_542_400

NAME_CHECKS = {
    "name_form": "The file name is not the canonical spelling of any backup name.",
    "name_time": "The time in the file name is no date and time from 1970 to 9999.",
    "other_vault": "The file name shows another vault id.",
    "epoch_above_live": "The file name shows an epoch above the live one, so no key is tried.",
    "tag_mismatch": "The tag does not match under any key that the rule for the shown epoch allows.",
}


@dataclass(frozen=True)
class NameKeys:
    """What a core holds to check names: the vault id, the live epoch, its K_name and the retired ones."""

    vault_id: bytes
    live_epoch: int
    current: bytes
    retired: tuple[bytes, ...]

    def check(self, layout: Layout, values: dict[str, Any], tag: str, epoch: int | None) -> None:
        """Refuse a tag that no allowed key gives. A name without an epoch is tried under every key."""
        if epoch is None:
            keys = (self.current, *self.retired)
        elif epoch > self.live_epoch:
            raise Refused("epoch_above_live")
        else:
            keys = (self.current,) if epoch == self.live_epoch else self.retired
        if not any(hmac.compare_digest(tag_of(layout, key, values), bytes.fromhex(tag)) for key in keys):
            raise Refused("tag_mismatch")

    def shown(self) -> dict[str, Any]:
        """Return the parts as they stand in a vector."""
        return {
            "vault_id": self.vault_id.hex(), "live_epoch": self.live_epoch, "current_k_name": self.current.hex(),
            "retired_k_names": [key.hex() for key in self.retired],
        }


KEYS = NameKeys(VAULT_ID, 3, made_up(0xA0, HASH_SIZE), (made_up(0xB0, HASH_SIZE), made_up(0xC0, HASH_SIZE)))


def _counted_layout(label: str) -> Layout:
    """Return the tag input that a snapshot and a change delta share, each under its own label."""
    return Layout(label, Struct((
        ("vault_id", Identifier()), ("epoch", U64(minimum=1)), ("log_count", U64()), ("time", U64(maximum=TIME_MAX)),
        ("log_head8", Raw(4)),
    )))


NAME_LAYOUTS = {
    "snapshot": _counted_layout("backup-name/v1"),
    "delta": _counted_layout("backup-name-delta/v1"),
    "segment": Layout("backup-name-segment/v1", Struct((("vault_id", Identifier()), ("segment_id", U64(minimum=1))))),
}
NAME_SIZES = {"snapshot": 114, "delta": 115, "segment": 67}

_NUMBER = "(0|[1-9][0-9]{0,19})"
_COUNTED_NAME = re.compile(
    f"([0-9a-f]{{8}})-e{_NUMBER}-(d?){_NUMBER}-([0-9]{{8}}T[0-9]{{6}}Z)-([0-9a-f]{{8}})-([0-9a-f]{{32}})[.]age"
)
_SEGMENT_NAME = re.compile(f"([0-9a-f]{{8}})-s{_NUMBER}-([0-9a-f]{{32}})[.]age")
_CONFLICT_SUFFIX = re.compile(r" [1-9][0-9]{0,2}(?=[.](?:age|marker)\Z)")


def tag_of(layout: Layout, key: bytes, values: dict[str, Any]) -> bytes:
    """Return a name tag: the first 16 bytes of the HMAC over the input."""
    return hmac_sha256(key, layout.build(values))[:TAG_SIZE]


def build_name(kind: str, key: bytes, values: dict[str, Any]) -> str:
    """Return the file name whose fields and tag come from the same values."""
    tag = tag_of(NAME_LAYOUTS[kind], key, values).hex()
    vid8 = values["vault_id"][:8]
    if kind == "segment":
        return f"{vid8}-s{values['segment_id']}-{tag}.age"
    marker = "d" if kind == "delta" else ""
    time = datetime.fromtimestamp(values["time"], timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    return f"{vid8}-e{values['epoch']}-{marker}{values['log_count']}-{time}-{values['log_head8']}-{tag}.age"


def strip_conflict_suffix(name: str) -> str:
    """Return the name without the one known conflict suffix: a space and 1 to 999 before the extension."""
    return _CONFLICT_SUFFIX.sub("", name, count=1)


def name_number(text: str, minimum: int = 1) -> int:
    """Return a number of a name, or refuse one over the largest u64 and one under its minimum."""
    number = int(text)
    if not minimum <= number <= U64_MAX:
        raise Refused("name_form")
    return number


def _name_time(text: str) -> int:
    """Return the Unix seconds of a time in a name."""
    try:
        time = int(datetime.strptime(text, "%Y%m%dT%H%M%SZ").replace(tzinfo=timezone.utc).timestamp())
    except ValueError:
        raise Refused("name_time") from None
    if time < 0:
        raise Refused("name_time")
    return time


def parse_name(name: str) -> tuple[str, dict[str, Any], str]:
    """Return the kind, the fields that the name shows and the tag, after one known conflict suffix is stripped."""
    name = strip_conflict_suffix(name)
    if found := _SEGMENT_NAME.fullmatch(name):
        vid8, segment_id, tag = found.groups()
        return "segment", {"vid8": vid8, "segment_id": name_number(segment_id)}, tag
    if found := _COUNTED_NAME.fullmatch(name):
        vid8, epoch, marker, log_count, time, head8, tag = found.groups()
        return "delta" if marker else "snapshot", {
            "vid8": vid8, "epoch": name_number(epoch), "log_count": name_number(log_count, minimum=0),
            "time": _name_time(time), "log_head8": head8,
        }, tag
    raise Refused("name_form")


def verify_name(name: str, keys: NameKeys) -> dict[str, Any]:
    """Return the kind and the fields of a name whose tag verifies."""
    kind, fields, tag = parse_name(name)
    if fields["vid8"] != keys.vault_id.hex()[:8]:
        raise Refused("other_vault")
    values = {"vault_id": keys.vault_id.hex()} | {key: value for key, value in fields.items() if key != "vid8"}
    keys.check(NAME_LAYOUTS[kind], values, tag, fields.get("epoch"))
    return {"kind": kind} | fields


def snapshot_values(**changed: Any) -> dict[str, Any]:
    """Return the values of a made-up snapshot or change delta name of the live epoch."""
    values = {
        "vault_id": VAULT_ID.hex(), "epoch": KEYS.live_epoch, "log_count": 5310, "time": START_OF_DAY,
        "log_head8": LOG_HEAD[:4].hex(),
    }
    return values | changed


def _segment_values(segment_id: int = 7) -> dict[str, Any]:
    """Return the values of a made-up segment name."""
    return {"vault_id": VAULT_ID.hex(), "segment_id": segment_id}


def _add_names(document: Document) -> None:
    """Add input, HMAC, tag and name of each kind, with the values at both ends of each field."""
    largest = snapshot_values(epoch=U64_MAX, log_count=U64_MAX, time=TIME_MAX, log_head8="ffffffff")
    current = KEYS.current
    for name, kind, values in (
        ("snapshot", "snapshot", snapshot_values()),
        ("change delta with the same fields", "delta", snapshot_values()),
        ("log segment", "segment", _segment_values()),
        ("snapshot of an empty log, first second of 1970", "snapshot",
         snapshot_values(epoch=1, log_count=0, time=0, log_head8="00000000")),
        ("longest snapshot name", "snapshot", largest),
        ("longest change delta name", "delta", largest),
        ("longest log segment name", "segment", _segment_values(U64_MAX)),
        ("vault id whose first 4 bytes are zero", "snapshot",
         snapshot_values(vault_id=(bytes(4) + VAULT_ID[4:]).hex())),
        ("re-parse pair: epoch 1 and log count 23", "snapshot", snapshot_values(epoch=1, log_count=23)),
        ("re-parse pair: epoch 12 and log count 3", "snapshot", snapshot_values(epoch=12, log_count=3)),
    ):
        layout, file_name = NAME_LAYOUTS[kind], build_name(kind, current, values)
        if name.startswith("longest") and len(file_name) != NAME_SIZES[kind]:
            raise AssertionError(f"{name}: {len(file_name)} characters")
        document.vector(
            name, layout, values, key=current, hmac=hmac_sha256(current, layout.build(values)),
            tag=tag_of(layout, current, values), file_name=file_name,
        )
    if tag_of(NAME_LAYOUTS["snapshot"], current, snapshot_values()) == tag_of(
        NAME_LAYOUTS["delta"], current, snapshot_values()
    ):
        raise AssertionError("the labels do not separate a snapshot from a change delta")
    for name, kind, values in (
        ("tag input: epoch 0", "snapshot", snapshot_values(epoch=0)),
        ("tag input: segment id 0", "segment", _segment_values(0)),
        ("tag input: a time after the year 9999", "snapshot", snapshot_values(time=TIME_MAX + 1)),
    ):
        document.refuse_values(name, "out_of_range", NAME_LAYOUTS[kind], values)
    zero = {"vault_id": bytes(16).hex()}
    for kind, values in (
        ("snapshot", snapshot_values()), ("delta", snapshot_values()), ("segment", _segment_values())
    ):
        document.refuse_values(
            f"tag input: a {kind} with a vault id of zero bytes", "zero_identifier", NAME_LAYOUTS[kind], values | zero
        )


def _names() -> Document:
    """Return the name tags, the names and the names that a verifier does not recognise."""
    document = Document(
        "backup-names",
        ["ADR 0015, amendment of 2026-12-22 (byte layouts), items 7 to 9 and 11 with their notes of 2026-12-30",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30"],
        NAME_CHECKS,
        text_form=False,
    )
    _add_names(document)

    document.record("keys of the verifier in each case below that names no others", inputs=KEYS.shown())
    snapshot, delta, segment = (
        build_name(kind, KEYS.current, values)
        for kind, values in (
            ("snapshot", snapshot_values()), ("delta", snapshot_values()), ("segment", _segment_values())
        )
    )
    stem = snapshot.removesuffix(".age")
    older = snapshot_values(epoch=2)
    for name, file_name in (
        ("verified: snapshot of the live epoch", snapshot),
        ("verified: change delta of the live epoch", delta),
        ("verified: snapshot of a lower epoch under the first retired K_name",
         build_name("snapshot", KEYS.retired[0], older)),
        ("verified: snapshot of a lower epoch under the second retired K_name",
         build_name("snapshot", KEYS.retired[1], older)),
        ("verified: segment under the current K_name", segment),
        ("verified: segment under the first retired K_name",
         build_name("segment", KEYS.retired[0], _segment_values())),
        ("verified: segment under the second retired K_name",
         build_name("segment", KEYS.retired[1], _segment_values())),
        ("verified: conflict suffix 1", f"{stem} 1.age"),
        ("verified: conflict suffix 2", f"{stem} 2.age"),
        ("verified: conflict suffix 999", f"{stem} 999.age"),
        ("verified: conflict suffix of a change delta", delta.replace(".age", " 1.age")),
        ("verified: conflict suffix of a segment", segment.replace(".age", " 1.age")),
        ("verified: 29 February of a leap year",
         build_name("snapshot", KEYS.current, snapshot_values(time=LEAP_DAY))),
    ):
        document.record(name, inputs={"file_name": file_name}, fields=verify_name(file_name, KEYS))

    def edited(old: str, new: str, name: str = snapshot) -> str:
        """Return a name with one part replaced."""
        if name.count(old) != 1:
            raise AssertionError(f"{old} is not in the name once")
        return name.replace(old, new)

    def forged(stem: str, kind: str, key: bytes = KEYS.current, **values: int) -> str:
        """Return a name that no writer gives, with the tag of the values that a lax reader would take from it."""
        base = _segment_values() if kind == "segment" else snapshot_values()
        return f"{stem}-{hmac_sha256(key, NAME_LAYOUTS[kind].pack(base | values))[:TAG_SIZE].hex()}.age"

    def counted(epoch: int = 3, log_count: int = 5310, time: str = "20261230T000000Z") -> str:
        """Return a snapshot name without its tag."""
        return f"80818283-e{epoch}-{log_count}-{time}-e0e1e2e3"

    second_of_march = 1_772_409_600
    other_vault = snapshot_values(vault_id=(VAULT_ID[:4] + made_up(0x01, 12)).hex())
    for name, check, file_name in (
        ("renamed snapshot: another log count", "tag_mismatch", edited("-5310-", "-5311-")),
        ("renamed change delta: another log count", "tag_mismatch", edited("-d5310-", "-d5311-", delta)),
        ("renamed segment: another segment id", "tag_mismatch", edited("-s7-", "-s8-", segment)),
        ("change delta with its d removed", "tag_mismatch", edited("-d5310-", "-5310-", delta)),
        ("another vault with the same first 4 bytes of its id", "tag_mismatch",
         build_name("snapshot", KEYS.current, other_vault)),
        ("another vault", "other_vault", edited("80818283-", "90919293-")),
        ("live epoch, tagged under a retired K_name", "tag_mismatch",
         build_name("snapshot", KEYS.retired[0], snapshot_values())),
        ("live epoch, change delta tagged under a retired K_name", "tag_mismatch",
         build_name("delta", KEYS.retired[0], snapshot_values())),
        ("lower epoch, tagged under the current K_name", "tag_mismatch",
         build_name("snapshot", KEYS.current, snapshot_values(epoch=2))),
        ("higher epoch, tagged under the current K_name", "epoch_above_live",
         build_name("snapshot", KEYS.current, snapshot_values(epoch=4))),
        ("epoch with a leading zero", "name_form", edited("-e3-", "-e03-")),
        ("log count with a leading zero", "name_form", edited("-5310-", "-05310-")),
        ("log count with a digit outside ASCII", "name_form", edited("-5310-", "-531\u0660-")),
        ("segment id with a leading zero", "name_form", edited("-s7-", "-s07-", segment)),
        ("epoch 0, tagged as 0 under a retired K_name", "name_form",
         forged(counted(epoch=0), "snapshot", KEYS.retired[0], epoch=0)),
        ("segment id 0, tagged as 0", "name_form", forged("80818283-s0", "segment", segment_id=0)),
        ("log count one over the largest u64, tagged as 0", "name_form",
         forged(counted(log_count=U64_MAX + 1), "snapshot", log_count=0)),
        ("log count of 21 digits, tagged as its low 64 bits", "name_form",
         forged(counted(log_count=10**20), "snapshot", log_count=10**20 % 2**64)),
        ("upper-case hexadecimal in the log head", "name_form", edited("-e0e1e2e3-", "-E0E1E2E3-")),
        ("upper-case hexadecimal in the tag", "name_form",
         stem[: -2 * TAG_SIZE] + stem[-2 * TAG_SIZE:].upper() + ".age"),
        ("epoch over the largest u64, tagged as its low 64 bits", "name_form",
         forged(counted(epoch=2**64 + 3), "snapshot", epoch=3)),
        ("29 February of 2100, which is no leap year, tagged as 1 March", "name_time",
         forged(counted(time="21000229T000000Z"), "snapshot", time=FIRST_OF_MARCH_2100)),
        ("30 February, tagged as 2 March", "name_time",
         forged(counted(time="20260230T000000Z"), "snapshot", time=second_of_march)),
        ("second 60, tagged as the next minute", "name_time",
         forged(counted(time="20261230T000060Z"), "snapshot", time=START_OF_DAY + 60)),
        ("hour 24, tagged as the next day", "name_time",
         forged(counted(time="20261230T240000Z"), "snapshot", time=START_OF_DAY + 86_400)),
        ("a second before 1970, tagged as 2^64 - 1", "name_time",
         forged(counted(time="19691231T235959Z"), "snapshot", time=U64_MAX)),
        ("the time with lower-case letters", "name_form", edited("T000000Z", "t000000z")),
        ("an upper-case E before the epoch", "name_form", edited("-e3-", "-E3-")),
        ("an upper-case D before the log count", "name_form", edited("-d5310-", "-D5310-", delta)),
        ("an upper-case S before the segment id", "name_form", edited("-s7-", "-S7-", segment)),
        ("an upper-case extension", "name_form", edited(".age", ".AGE")),
        ("upper-case hexadecimal in the tag of a segment", "name_form",
         segment[: -2 * TAG_SIZE - 4] + segment[-2 * TAG_SIZE - 4 : -4].upper() + ".age"),
        ("conflict suffix 0", "name_form", f"{stem} 0.age"),
        ("conflict suffix 02", "name_form", f"{stem} 02.age"),
        ("conflict suffix 1000", "name_form", f"{stem} 1000.age"),
        ("conflict suffix (1)", "name_form", f"{stem} (1).age"),
        ("conflict suffix after two spaces", "name_form", f"{stem}  1.age"),
        ("conflict suffix after the extension", "name_form", f"{stem}.age 1"),
        ("two conflict suffixes", "name_form", f"{stem} 1 2.age"),
        ("a line feed at the end", "name_form", f"{snapshot}\n"),
    ):
        document.refuse_call(name, check, lambda: verify_name(file_name, KEYS), inputs={"file_name": file_name})
    keys = replace(KEYS, vault_id=made_up(0xA0, 16))
    file_name = build_name("snapshot", keys.current, snapshot_values(vault_id=keys.vault_id.hex()))
    verify_name(file_name, keys)
    upper = file_name.replace("a0a1a2a3-", "A0A1A2A3-", 1)
    document.refuse_call("upper-case hexadecimal in the vault id", "name_form", lambda: verify_name(upper, keys),
                         inputs={"file_name": upper} | keys.shown())
    return document


def counter(minimum: int = 0, maximum: int = U64_MAX) -> Callable[[str], None]:
    """Return the check of a decimal counter with its bounds."""
    def check(text: str) -> None:
        """Refuse another spelling, a number over the largest u64 and one outside the bounds."""
        if not re.fullmatch("0|[1-9][0-9]*", text):
            raise Refused("counter_form")
        # The length is compared first, so that no text of any length is turned into a number.
        if len(text) > 20 or int(text) > U64_MAX:
            raise Refused("over_width")
        if not minimum <= int(text) <= maximum:
            raise Refused("out_of_range")
    return check


def hexadecimal(length: int) -> Callable[[str], None]:
    """Return the check of a lower-case hexadecimal value of exactly `length` characters."""
    def check(text: str) -> None:
        """Refuse another length or another character."""
        if not re.fullmatch(f"[0-9a-f]{{{length}}}", text):
            raise Refused("hex_form")
    return check


def entry_hash(text: str) -> None:
    """Refuse what is not the hash of an entry in hexadecimal, 32 zero bytes included."""
    hexadecimal(2 * HASH_SIZE)(text)
    if text == "00" * HASH_SIZE:
        raise Refused("zero_head")


def identifier(text: str) -> None:
    """Refuse what is not the hexadecimal form of an identifier that the core can issue."""
    hexadecimal(32)(text)
    check_identifier(text)


# The name and the check of each string field of a JSON object, in order.
Fields = tuple[tuple[str, Callable[[str], None]], ...]


def version(expected: str) -> Callable[[str], None]:
    """Return the check of the one format version."""
    def check(text: str) -> None:
        """Refuse every other version."""
        if text != expected:
            raise Refused("format_version")
    return check


def read_object(text: str, at: int, fields: Fields) -> tuple[dict[str, str], int]:
    """Return the checked string fields of a JSON object that begins at `at`, and the place after the last of them."""
    values = {}
    for name, check in fields:
        head = ("," if values else "{") + f'"{name}":"'
        end = text.find('"', at + len(head))
        if not text.startswith(head, at) or end < 0:
            raise Refused("json_form")
        values[name] = text[at + len(head) : end]
        check(values[name])
        at = end + 1
    return values, at


def write_object(values: dict[str, str]) -> str:
    """Return the string fields of a JSON object in the one spelling, without the closing brace."""
    return "{" + ",".join(f'"{name}":"{value}"' for name, value in values.items())


def member_text(data: bytes, fields: Fields) -> str:
    """Return the text of a member whose first field, the format version, is right. Then refuse a byte outside ASCII."""
    text = data.decode("latin-1")
    read_object(text, 0, fields[:1])
    if not text.isascii():
        raise Refused("json_form")
    return text


@dataclass(frozen=True)
class Member:
    """The JSON member of one kind of file: its MAC input and its fields in order, each with its check."""

    kind: str
    layout: Layout
    fields: Fields
    size: int

    def write(self, values: dict[str, str]) -> bytes:
        """Return the exact bytes of the member after checking every value."""
        if list(values) != [name for name, _ in self.fields]:
            raise ValueError("field names of the member expected")
        data = (write_object(values) + "}").encode()
        self.read(data)
        return data

    def read(self, data: bytes) -> dict[str, str]:
        """Return the values of a member, and refuse every byte string that `write` does not give."""
        text = member_text(data, self.fields)
        values, at = read_object(text, 0, self.fields)
        if text[at:] != "}":
            raise Refused("json_form")
        if int(values["first_seq"]) > int(values["last_seq"]):
            raise Refused("sequence_order")
        return values


def _mac_layout(label: str) -> Layout:
    """Return a MAC input: the label, then the member as one byte string."""
    return Layout(label, Struct((("member", Bytes(0, MEMBER_CAP)),)))


DELTA = Member("delta", _mac_layout("backup-delta/v1"), (
    ("format_version", version("1")),
    ("vault_id", identifier),
    ("epoch", counter(1)),
    ("first_seq", counter(1)),
    ("last_seq", counter()),
    ("previous_head", hexadecimal(64)),
    ("log_head", entry_hash),
    ("time", counter(0, TIME_MAX)),
    ("database_sha256", hexadecimal(64)),
    ("schema_version", counter(1)),
), 476)

SEGMENT = Member("segment", _mac_layout("backup-segment/v1"), (
    ("format_version", version("1")),
    ("vault_id", identifier),
    ("epoch", counter(1)),
    ("segment_id", counter(1)),
    ("first_seq", counter(1)),
    ("last_seq", counter()),
    ("log_head", entry_hash),
    ("database_sha256", hexadecimal(64)),
), 367)


COUNTERS = frozenset({"epoch", "segment_id", "first_seq", "last_seq", "schema_version"})


@dataclass(frozen=True)
class BackupFile:
    """The parts of a decrypted backup file that the checks read."""

    name: str
    member: bytes
    tag: bytes
    database: bytes

    def shown(self) -> dict[str, Any]:
        """Return the parts as they stand in a vector. The member is its UTF-8 text."""
        return {
            "file_name": self.name, "json": self.member.decode(), "hmac_member": self.tag.hex(),
            "database": self.database.hex(),
        }


def mac_of(kind: Member, member: bytes) -> bytes:
    """Return the 32 bytes of the `.hmac` member."""
    return hmac_sha256(K_AUTH, kind.layout.build({"member": member.hex()}))


def verify_file(kind: Member, file: BackupFile) -> dict[str, str]:
    """Return the values of the JSON member after the checks (b) to (f) of item 5, in that order.

    `kind` is a `Member` or the manifest, which has the same `kind`, `layout` and `read`.
    """
    if len(file.tag) != HASH_SIZE:
        raise Refused("hmac_size")
    if not hmac.compare_digest(mac_of(kind, file.member), file.tag):
        raise Refused("mac_mismatch")
    values = kind.read(file.member)
    shown_kind, fields, _ = parse_name(file.name)
    stated: dict[str, Any] = {"vid8": values["vault_id"][:8]}
    if kind is SEGMENT:
        stated["segment_id"] = int(values["segment_id"])
    else:
        # The last number of a change delta is the log count that its name shows.
        log_count = values["last_seq"] if kind is DELTA else values["log_count"]
        stated |= {
            "epoch": int(values["epoch"]), "log_count": int(log_count), "time": int(values["time"]),
            "log_head8": values["log_head"][:8],
        }
    if (shown_kind, fields) != (kind.kind, stated):
        raise Refused("name_differs")
    if sha256(file.database).hex() != values["database_sha256"]:
        raise Refused("database_digest")
    return values


@dataclass(frozen=True)
class Reached:
    """What a restore has reached: the snapshot's vault, epoch and schema, and the last log entry with its hash."""

    vault_id: str
    epoch: int
    schema_version: int
    log_count: int
    log_head: str

    def check(self, delta: dict[str, str], hashes: dict[int, str]) -> None:
        """Refuse a delta that does not fit. `hashes` holds the hash of each log entry of the delta by its number."""
        first, last = int(delta["first_seq"]), int(delta["last_seq"])
        link = delta["previous_head"] if first == self.log_count + 1 else hashes.get(self.log_count)
        for differs, check in (
            (delta["vault_id"] != self.vault_id, "other_vault"),
            (int(delta["epoch"]) != self.epoch, "other_epoch"),
            (int(delta["schema_version"]) != self.schema_version, "schema_differs"),
            (first > self.log_count + 1, "entries_missing"),
            (last <= self.log_count, "nothing_new"),
            (link != self.log_head, "other_log"),
        ):
            if differs:
                raise Refused(check)

    def after(self, delta: dict[str, str]) -> "Reached":
        """Return what is reached once the delta is applied."""
        return replace(self, log_count=int(delta["last_seq"]), log_head=delta["log_head"])


SNAPSHOT = Reached(VAULT_ID.hex(), KEYS.live_epoch, 1, 5300, SECOND_HEAD.hex())


@dataclass(frozen=True)
class Span:
    """The log entries of one delta. From the entry `other_log_from` on they are those of another log."""

    first_seq: int
    last_seq: int
    other_log_from: int | None = None
    canary_row: bool = False

    def entry(self, number: int) -> tuple[int, bool]:
        """Return what stands for the hash of an entry: its number, and whether it is one of the other log."""
        return number, self.other_log_from is not None and number >= self.other_log_from

    @property
    def end(self) -> tuple[int, bool]:
        """Return the last entry."""
        return self.entry(self.last_seq)

    def links(self, reached: tuple[int, bool]) -> bool:
        """Say whether the delta links to the entry reached."""
        return self.first_seq <= reached[0] + 1 and self.last_seq > reached[0] and self.entry(reached[0]) == reached

    def holds(self, other: "Span") -> bool:
        """Say whether the log up to the end of this delta holds the last entry of the other one."""
        return other.last_seq <= self.last_seq and self.entry(other.last_seq) == other.end


def continuing(snapshot: tuple[int, bool], spans: list[Span]) -> list[Span]:
    """Return the deltas that link to the snapshot or to the end of another one that continues it."""
    found: list[Span] = []
    while more := [span for span in spans if span not in found
                   and any(span.links(reached) for reached in [snapshot, *(known.end for known in found)])]:
        found += more
    return found


def without_canary_rows(snapshot: tuple[int, bool], spans: list[Span]) -> list[Span]:
    """Leave out the deltas with a row of the canary and, where one continues the snapshot, all that reach as far."""
    starts = [span.first_seq for span in continuing(snapshot, spans) if span.canary_row]
    return [span for span in spans if not span.canary_row and all(span.last_seq < start for start in starts)]


def way_to(goal: Span, snapshot: tuple[int, bool], spans: list[Span]) -> list[Span]:
    """Return the deltas in the order in which a restore applies them until it has reached the goal."""
    reached, order = snapshot, []
    while reached != goal.end:
        order.append(max((span for span in spans if span.links(reached) and goal.holds(span)),
                         key=lambda span: span.last_seq))
        reached = order[-1].end
    return order


MAC_CHECKS = {
    "hmac_size": "The .hmac member is not exactly 32 bytes.",
    "mac_mismatch": "The .hmac member is not the MAC of the received JSON member.",
    "json_form": "The member is not one object with exactly the fields of its table, in order, in the one spelling.",
    "format_version": "The format version is not 1.",
    "counter_form": "A counter is not decimal digits without a leading zero.",
    "hex_form": "A value is not lower-case hexadecimal of its exact length.",
    "zero_head": "The log head is 32 zero bytes, which stand for no entry.",
    "sequence_order": "first_seq is greater than last_seq.",
    "name_differs": "The file name does not show the values of the member.",
    "database_digest": "The database member does not have the SHA-256 that the JSON member states.",
    "other_vault": "The vault id is not that of the snapshot.",
    "other_epoch": "The epoch is not that of the snapshot.",
    "schema_differs": "The schema version is not that of the snapshot.",
    "entries_missing": "first_seq is more than one above the log count that the restore has reached.",
    "nothing_new": "last_seq is not above the log count that the restore has reached.",
    "other_log": "The log of the delta does not hold the entry that the restore has reached.",
}


def _good_file(kind: Member) -> BackupFile:
    """Return a made-up backup file of the live epoch that passes every check."""
    database = f"made-up {kind.kind}.sqlite, not a database".encode()
    common = {"format_version": "1", "vault_id": VAULT_ID.hex(), "epoch": str(KEYS.live_epoch)}
    if kind is DELTA:
        name = build_name("delta", KEYS.current, snapshot_values())
        values = common | {
            "first_seq": "5301", "last_seq": "5310", "previous_head": SECOND_HEAD.hex(), "log_head": LOG_HEAD.hex(),
            "time": str(START_OF_DAY), "database_sha256": sha256(database).hex(),
            "schema_version": "1",
        }
    else:
        name = build_name("segment", KEYS.current, _segment_values())
        values = common | {
            "segment_id": "7", "first_seq": "4001", "last_seq": "5300", "log_head": SECOND_HEAD.hex(),
            "database_sha256": sha256(database).hex(),
        }
    member = kind.write(values)
    return BackupFile(name, member, mac_of(kind, member), database)


def _add_layout(document: Document, kind: Member, member: bytes) -> None:
    """Add the MAC vectors of one kind and the refusals of its input bytes."""
    layout, title = kind.layout, f"{kind.kind}.hmac"
    for name, data in ((title, member), (f"{title}: an empty JSON member", b"")):
        document.vector(name, layout, {"member": data.hex()}, json=data.decode(), key=K_AUTH, hmac=mac_of(kind, data))
    longest = b"x" * MEMBER_CAP
    document.record(
        f"{title}: a member at its cap (one byte repeated; it is no JSON, so only the MAC accepts it)",
        inputs={"byte": "78", "times": MEMBER_CAP}, key=K_AUTH, hmac=mac_of(kind, longest),
        bytes=described("The MAC input of this member.", layout.build({"member": longest.hex()})),
    )
    over = {"member": (longest + b"x").hex()}
    if layout.read(layout.build({"member": longest.hex()})) != {"member": longest.hex()}:
        raise AssertionError("a member at its cap does not parse back")
    document.refuse_call(
        f"{title}: a member one byte over its cap, encoder", "over_length_cap", lambda: layout.build(over),
        inputs={"byte": "78", "times": MEMBER_CAP + 1},
        bytes=described("The MAC input of this member.", layout.pack(over)),
    )
    head = encoded_label(layout.label)
    document.refuse_bytes(
        f"{title}: a member one byte over its cap (only the label and the length prefix are shown)", "over_length_cap",
        layout, head + (MEMBER_CAP + 1).to_bytes(4, "big"),
    )
    for name, check, change in (("short", "trailing_bytes", -1), ("long", "truncated", 1)):
        document.refuse_bytes(
            f"{title}: length one {name}", check, layout, head + (len(member) + change).to_bytes(4, "big") + member
        )

    greatest = {
        name: str(U64_MAX) if name in COUNTERS else str(TIME_MAX) if name == "time" else value
        for name, value in kind.read(member).items()
    }
    longest_member = kind.write(greatest)
    if len(longest_member) != kind.size:
        raise AssertionError(f"{kind.kind}.json: {len(longest_member)} bytes at the greatest length")
    document.record(
        f"{kind.kind}.json with every field at its greatest length", inputs=greatest, json=longest_member.decode(),
        bytes=longest_member, size=len(longest_member), key=K_AUTH, hmac=mac_of(kind, longest_member),
    )


def _add_file_refusals(document: Document, kind: Member, good: BackupFile) -> None:
    """Add what the checks of a whole file refuse. A changed member has a valid MAC unless the name says otherwise."""
    title, text = kind.kind, good.member.decode()

    def refuse(name: str, check: str, file: BackupFile) -> None:
        """Add one refusal of a whole file."""
        document.refuse_call(f"{title} file: {name}", check, lambda: verify_file(kind, file), inputs=file.shown())

    def with_member(member: str) -> BackupFile:
        """Return the file with another member and its valid MAC."""
        data = member.encode()
        return BackupFile(good.name, data, mac_of(kind, data), good.database)

    def edited(old: str, new: str) -> BackupFile:
        """Return the file with one part of the member replaced."""
        if text.count(old) != 1:
            raise AssertionError(f"{old} is not in the member once")
        return with_member(text.replace(old, new))

    refuse("an empty JSON member under a valid MAC", "json_form", with_member(""))
    # A value that the file name does not show, so that only the MAC finds the change.
    old, new = ('"schema_version":"1"', '"schema_version":"2"') if kind is DELTA else ('"epoch":"3"', '"epoch":"4"')
    changed = text.replace(old, new).encode()
    refuse("a changed byte in the member under the old MAC", "mac_mismatch",
           BackupFile(good.name, changed, good.tag, good.database))
    refuse("a member that is no JSON under the old MAC", "mac_mismatch",
           BackupFile(good.name, b"{", good.tag, good.database))
    for size, tag in ((31, good.tag[:31]), (33, good.tag + b"\0"), (64, good.tag.hex().encode())):
        refuse(f"an .hmac member of {size} bytes", "hmac_size", BackupFile(good.name, good.member, tag, good.database))
    epoch, vault = '"epoch":"3"', f'"vault_id":"{VAULT_ID.hex()}"'
    first, last = (f'"{name}":"{kind.read(good.member)[name]}"' for name in ("first_seq", "last_seq"))
    for name, check, old, new in (
        ("a repeated field", "json_form", epoch, f"{epoch},{epoch}"),
        ("an unknown field", "json_form", epoch, f'{epoch},"note":"1"'),
        ("a missing field", "json_form", f"{epoch},", ""),
        ("two fields out of order", "json_form", f"{vault},{epoch}", f"{epoch},{vault}"),
        ("a JSON number", "json_form", epoch, '"epoch":3'),
        ("a null", "json_form", epoch, '"epoch":null'),
        ("a space after a colon", "json_form", epoch, '"epoch": "3"'),
        ("a space after a comma", "json_form", f",{epoch}", f", {epoch}"),
        ("an escape sequence in a name", "json_form", epoch, '"\\u0065poch":"3"'),
        ("an escape sequence in a value", "counter_form", epoch, '"epoch":"\\u0033"'),
        ("a leading zero", "counter_form", epoch, '"epoch":"03"'),
        ("a plus sign", "counter_form", epoch, '"epoch":"+3"'),
        ("an empty counter", "counter_form", epoch, '"epoch":""'),
        ("a digit outside ASCII", "json_form", epoch, '"epoch":"\u0663"'),
        ("upper-case hexadecimal", "hex_form", vault, vault.replace("8a8b", "8A8B")),
        ("a hexadecimal value two characters short", "hex_form", vault, vault.replace("8e8f", "8e")),
        ("a hexadecimal value two characters long", "hex_form", vault, vault.replace("8e8f", "8e8f90")),
        ("a vault id that differs from the file name", "name_differs", vault, f'"vault_id":"{made_up(1, 16).hex()}"'),
        ("format version 2", "format_version", '"format_version":"1"', '"format_version":"2"'),
        ("format version 0", "format_version", '"format_version":"1"', '"format_version":"0"'),
        ("format version 01", "format_version", '"format_version":"1"', '"format_version":"01"'),
        ("format version 2 is found before a JSON number", "format_version", text,
         text.replace('"format_version":"1"', '"format_version":"2"').replace(epoch, '"epoch":3')),
        ("format version 2 is found before a byte outside ASCII", "format_version", text,
         text.replace('"format_version":"1"', '"format_version":"2"').replace(epoch, '"epoch":"\u0663"')),
        ("epoch 0", "out_of_range", epoch, '"epoch":"0"'),
        ("first_seq 0", "out_of_range", first, '"first_seq":"0"'),
    ):
        refuse(name, check, edited(old, new))
    zero = edited(vault, f'"vault_id":"{bytes(16).hex()}"')
    refuse("a vault id of zero bytes, shown in the file name too", "zero_identifier",
           replace(zero, name=zero.name.replace("80818283-", "00000000-")))
    # The low 64 bits of these numbers are the right value.
    wide = edited('"schema_version":"1"', f'"schema_version":"{2**64 + 1}"') if kind is DELTA else edited(
        epoch, f'"epoch":"{2**64 + 3}"')
    refuse("a number over the largest u64", "over_width", wide)
    # In a delta the file name shows last_seq, so there first_seq is the value that changes.
    above = edited(first, '"first_seq":"5311"') if kind is DELTA else edited(last, '"last_seq":"4000"')
    refuse("first_seq above last_seq", "sequence_order", above)
    head = f'"log_head":"{LOG_HEAD.hex() if kind is DELTA else SECOND_HEAD.hex()}"'
    refuse("a log head of zero bytes", "zero_head", edited(head, f'"log_head":"{bytes(HASH_SIZE).hex()}"'))
    refuse("a line feed after the closing brace", "json_form", with_member(text + "\n"))
    refuse("a byte order mark", "json_form", with_member("\ufeff" + text))
    changed_database = bytes([good.database[0] ^ 1]) + good.database[1:]
    refuse("a changed byte in the database member", "database_digest",
           BackupFile(good.name, good.member, good.tag, changed_database))
    other_name = '"segment_id":"8"' if kind is SEGMENT else '"epoch":"2"'
    refuse("a member that differs from the file name is found before a changed database", "name_differs", replace(
        edited('"segment_id":"7"' if kind is SEGMENT else epoch, other_name), database=changed_database))
    if kind is DELTA:
        at = f'"time":"{START_OF_DAY}",'
        refuse("an unknown field, extends_tag", "json_form",
               edited(at, f'{at}"extends_tag":"{made_up(0x20, 16).hex()}",'))
    values = kind.read(good.member)
    for name in ("previous_head", "log_head", "database_sha256"):
        if name in values:
            refuse(f"{name} two characters short", "hex_form",
                   edited(f'"{name}":"{values[name]}"', f'"{name}":"{values[name][:-2]}"'))
    if kind is SEGMENT:
        refuse("segment id 0", "out_of_range", edited('"segment_id":"7"', '"segment_id":"0"'))
        refuse("a segment id that differs from the file name", "name_differs",
               edited('"segment_id":"7"', '"segment_id":"8"'))
        return
    refuse("schema version 0", "out_of_range", edited('"schema_version":"1"', '"schema_version":"0"'))
    refuse("the name of a snapshot with the same fields", "name_differs",
           replace(good, name=good.name.replace("-d5310-", "-5310-")))
    refuse("a time after the year 9999", "out_of_range", edited(f'"time":"{START_OF_DAY}"', f'"time":"{TIME_MAX + 1}"'))
    for name, old, new in (
        ("an epoch", epoch, '"epoch":"2"'),
        ("a log count", last, '"last_seq":"5311"'),
        ("a time", f'"time":"{START_OF_DAY}"', f'"time":"{START_OF_DAY + 1}"'),
        ("a log head", f'"log_head":"{LOG_HEAD.hex()}"', f'"log_head":"{SECOND_HEAD.hex()}"'),
    ):
        refuse(f"{name} that differs from the file name", "name_differs", edited(old, new))


def _add_chain(document: Document, values: dict[str, str]) -> None:
    """Add deltas that link to what a restore has reached, and those that do not."""
    def log_hash(number: int) -> str:
        """Return the made-up hash of a log entry."""
        known = {5300: SECOND_HEAD, 5310: LOG_HEAD}
        return known.get(number, sha256(f"made-up log entry {number}".encode())).hex()

    def delta(first: int, last: int, **changed: str) -> dict[str, str]:
        """Return the fields of a delta over the log entries from first to last."""
        return values | {"first_seq": str(first), "last_seq": str(last), "previous_head": log_hash(first - 1),
                         "log_head": log_hash(last)} | changed

    def shown(reached: Reached, fields: dict[str, str], entry: str | None) -> dict[str, Any]:
        """Return the parts that show one case. The entry is the one of the delta with the number reached, if any."""
        return {"reached": asdict(reached), "json": DELTA.write(fields).decode(), "hash_of_the_entry_reached": entry}

    empty = replace(SNAPSHOT, log_count=0, log_head=bytes(HASH_SIZE).hex())
    shorter = SNAPSHOT.after(delta(5301, 5305))
    for name, reached, fields in (
        ("a delta that starts after the snapshot", SNAPSHOT, delta(5301, 5310)),
        ("a delta of one entry", SNAPSHOT, delta(5301, 5301)),
        ("a delta that starts below the snapshot and goes on after it", SNAPSHOT, delta(5296, 5310)),
        ("a delta that starts at the last entry of the snapshot", SNAPSHOT, delta(5300, 5310)),
        ("the longer of two deltas with one start, after the shorter one was applied", shorter, delta(5301, 5310)),
        ("a delta after a delta", SNAPSHOT.after(delta(5301, 5310)), delta(5311, 5320)),
        ("the first delta on a snapshot of an empty log", empty, delta(1, 10, previous_head=empty.log_head)),
    ):
        entry = log_hash(reached.log_count) if int(fields["first_seq"]) <= reached.log_count else None
        reached.check(fields, {reached.log_count: entry} if entry else {})
        after = reached.after(fields)
        document.record(f"delta chain: {name}", inputs=shown(reached, fields, entry),
                        reached_after={"log_count": after.log_count, "log_head": after.log_head})
    other_vault = (VAULT_ID[:4] + made_up(0x01, 12)).hex()
    other_hash = made_up(0x90, HASH_SIZE).hex()
    for name, check, fields, entry in (
        ("a delta that leaves one entry out", "entries_missing", delta(5302, 5310), None),
        ("a delta that ends at the entry reached", "nothing_new", delta(5296, 5300), log_hash(5300)),
        ("a delta that ends below the entry reached", "nothing_new", delta(5291, 5299), None),
        ("another previous_head", "other_log", delta(5301, 5310, previous_head=other_hash), None),
        ("a delta that starts lower, whose entry reached has another hash", "other_log", delta(5296, 5310), other_hash),
        ("a delta that starts lower, whose previous_head is the head reached", "other_log",
         delta(5296, 5310, previous_head=log_hash(5300)), other_hash),
        ("a schema version above that of the snapshot", "schema_differs", delta(5301, 5310, schema_version="2"), None),
        ("another vault id with the same first 4 bytes", "other_vault", delta(5301, 5310, vault_id=other_vault), None),
        ("an epoch above that of the snapshot", "other_epoch", delta(5301, 5310, epoch="4"), None),
        ("an epoch below that of the snapshot", "other_epoch", delta(5301, 5310, epoch="2"), None),
    ):
        document.refuse_call(
            f"delta chain: {name}", check, lambda: SNAPSHOT.check(fields, {5300: entry} if entry else {}),
            inputs=shown(SNAPSHOT, fields, entry),
        )
    migrated = replace(SNAPSHOT, schema_version=2)
    document.refuse_call(
        "delta chain: a schema version below that of the snapshot", "schema_differs",
        lambda: migrated.check(values, {}), inputs=shown(migrated, values, None),
    )


def _add_order(document: Document) -> None:
    """Add the choice of the deltas that a restore applies, for each history that continues the snapshot."""
    count = SNAPSHOT.log_count
    snapshot = (count, False)

    def span(first: int, last: int, other: int | None = None, canary_row: bool = False) -> Span:
        """Return a delta whose places in the log are counted from the end of the snapshot."""
        return Span(count + first, count + last, None if other is None else count + other, canary_row)

    canary = replace(span(6, 10), canary_row=True)
    for name, spans, expected in (
        ("the longer of two deltas with one start", [span(1, 5), span(1, 10)], [[1]]),
        ("the longer of two deltas with one start, offered first", [span(1, 10), span(1, 5)], [[0]]),
        ("the shorter delta and the one after it, the longer one missing", [span(1, 5), span(6, 12)], [[0, 1]]),
        ("a delta over the end of the longest one", [span(1, 10), span(6, 20), span(1, 5)], [[0, 1]]),
        ("a delta that begins below the snapshot", [span(-3, 1), span(2, 5)], [[0, 1]]),
        ("a delta missing in the middle", [span(1, 5), span(11, 20)], [[0]]),
        ("no delta that continues the snapshot", [span(2, 10)], []),
        ("no delta", [], []),
        ("another log that split off before the snapshot, with the higher count",
         [span(-4, 20, -2), span(1, 5)], [[1]]),
        ("another log that split off at the last entry of the snapshot", [span(1, 20, 0), span(1, 5)], [[1]]),
        ("two histories that split off after the snapshot", [span(1, 10), span(1, 12, 6)], [[0], [1]]),
        ("two histories from the first entry after the snapshot on", [span(1, 10), span(1, 12, 1)], [[0], [1]]),
        ("two histories with one delta before the split", [span(1, 5), span(6, 10), span(6, 12, 6)], [[0, 1], [0, 2]]),
        ("two histories, only one of the two deltas links to the snapshot",
         [span(1, 3), span(4, 9), span(1, 7, 4)], [[0, 1], [2]]),
        ("two histories, and a delta of the longer one that the shorter one refuses",
         [span(1, 4), span(3, 8, 5), span(5, 12), span(9, 11, 5)], [[0, 1, 3], [0, 2]]),
        ("a row of the canary in the last delta", [span(1, 5), canary], [[0]]),
        ("a row of the canary, and a delta that ends inside the range of that one",
         [span(1, 5), canary, span(1, 6)], [[0]]),
        ("a row of the canary, and later deltas", [span(1, 5), canary, span(11, 15), span(1, 12)], [[0]]),
        ("a row of the canary in the first delta", [replace(span(1, 5), canary_row=True), span(6, 10)], []),
        ("a row of the canary in a delta that the snapshot covers",
         [replace(span(-9, 0), canary_row=True), span(1, 5)], [[1]]),
        ("a row of the canary in a delta after a gap", [span(1, 5), replace(span(8, 10), canary_row=True), span(6, 7)],
         [[0, 2]]),
        ("a row of the canary in a delta after a gap that stays", [span(1, 5), replace(span(8, 10), canary_row=True)],
         [[0]]),
        ("a row of the canary in another log that split off before the snapshot",
         [replace(span(-4, 9, -2), canary_row=True), span(1, 10)], [[1]]),
        ("a row of the canary in one of two histories",
         [span(1, 5), span(6, 10), replace(span(6, 12, 6), canary_row=True)], [[0]]),
    ):
        used = continuing(snapshot, without_canary_rows(snapshot, spans))
        ends = [span for span in used if not any(other.end != span.end and other.holds(span) for other in used)]
        ways = sorted([spans.index(span) for span in way_to(end, snapshot, used)] for end in ends)
        if ways != expected:
            raise AssertionError(f"{name}: applied {ways}")
        document.record(
            f"delta order: {name}", inputs={"log_count_of_the_snapshot": count, "deltas": [asdict(s) for s in spans]},
            applied_for_each_history=ways,
        )


def _macs() -> Document:
    """Return the MAC inputs, the JSON members and the checks of a change delta and of a segment file."""
    document = Document(
        "backup-macs",
        ["ADR 0015, amendment of 2026-12-22 (byte layouts), items 3 to 6 and 12 with its notes of 2026-12-30",
         "ADR 0015, amendment of 2026-12-30 (how a restore applies change deltas), points 3 to 5 and 8",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30"],
        MAC_CHECKS,
        text_form=False,
    )
    files = {kind.kind: (kind, _good_file(kind)) for kind in (DELTA, SEGMENT)}
    for kind, good in files.values():
        document.record(
            f"{kind.kind} file that passes every check", inputs=good.shown(), values=verify_file(kind, good), key=K_AUTH
        )
        _add_layout(document, kind, good.member)
        _add_file_refusals(document, kind, good)
    delta, good = files["delta"]
    same = mac_of(SEGMENT, good.member)
    if same == good.tag:
        raise AssertionError("the labels do not separate the two MACs")
    document.record("the bytes of delta.json as segment.json give another MAC", inputs={"json": good.member.decode()},
                    bytes=encoded_label(SEGMENT.layout.label) + prefixed(good.member), key=K_AUTH, hmac=same)

    _add_chain(document, delta.read(good.member))
    _add_order(document)
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_macs(), _names()]
