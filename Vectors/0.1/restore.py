"""Vectors of the supersession marker and of the epoch of a restored vault (ADR 0017, 2026-12-22 and 2026-12-28)."""

import re
from dataclasses import replace
from typing import Any

from backup import (
    KEYS, VAULT_ID, NameKeys, build_name, name_number, snapshot_values, strip_conflict_suffix, tag_of,
    verify_name,
)
from codec import (
    HASH_SIZE, U64, U64_MAX, Bytes, Document, Identifier, Layout, Refused, Struct, encoded_label, hmac_sha256, made_up,
)

BODY_CAP = 95
NAME_CAP = 81
EPOCH_BOUND = 1_024

MARKER = Layout("backup-superseded/v1", Struct((
    ("vault_id", Identifier()), ("old_epoch", U64(minimum=1)), ("body", Bytes(0, BODY_CAP)),
)))

_BODY = re.compile("epoch ([1-9][0-9]*) superseded by ([1-9][0-9]*) at log count (0|[1-9][0-9]*)")
_NAME = re.compile("([0-9a-f]{8})-e([1-9][0-9]{0,19})-superseded-([0-9a-f]{32})[.]marker")

MARKER_CHECKS = {
    "name_form": "The file name is not the canonical spelling of a marker name.",
    "other_vault": "The file name shows another vault id.",
    "epoch_above_live": "The file name shows an epoch above the live one, so no key is tried.",
    "tag_mismatch": "The tag does not match under any key that the rule for the shown epoch allows.",
    "body_form": "The body is not the one spelling of the recorded sentence, or a number is over the largest u64.",
    "epoch_differs": "The old epoch in the body is not the epoch in the file name.",
    "new_epoch_not_above": "The new epoch is not greater than the old one.",
}


def write_body(old_epoch: int, new_epoch: int, log_count: int) -> bytes:
    """Return the sentence of the marker body for checked numbers."""
    body = f"epoch {old_epoch} superseded by {new_epoch} at log count {log_count}".encode()
    read_body(body)
    return body


def read_body(body: bytes) -> tuple[int, int, int]:
    """Return the old epoch, the new epoch and the log count of a body."""
    found = _BODY.fullmatch(body.decode("latin-1"))
    if not found or any(int(number) > U64_MAX for number in found.groups()):
        raise Refused("body_form")
    old_epoch, new_epoch, log_count = map(int, found.groups())
    if new_epoch <= old_epoch:
        raise Refused("new_epoch_not_above")
    return old_epoch, new_epoch, log_count


def _values(old_epoch: int, body: bytes, vault_id: bytes = VAULT_ID) -> dict[str, Any]:
    """Return the fields of the tag input."""
    return {"vault_id": vault_id.hex(), "old_epoch": old_epoch, "body": body.hex()}


def _marker_name(old_epoch: int, tag: bytes) -> str:
    """Return the file name of a marker."""
    return f"{VAULT_ID.hex()[:8]}-e{old_epoch}-superseded-{tag.hex()}.marker"


def verify_marker(name: str, body: bytes, keys: NameKeys) -> dict[str, Any]:
    """Return the numbers of a marker that verifies and its effect, after the checks of the verifier in their order."""
    found = _NAME.fullmatch(strip_conflict_suffix(name))
    if not found:
        raise Refused("name_form")
    epoch = name_number(found[2])
    if found[1] != keys.vault_id.hex()[:8]:
        raise Refused("other_vault")
    if len(body) > BODY_CAP:
        raise Refused("over_length_cap")
    keys.check(MARKER, _values(epoch, body, keys.vault_id), found[3], epoch)
    old_epoch, new_epoch, log_count = read_body(body)
    if old_epoch != epoch:
        raise Refused("epoch_differs")
    effect = "holds the vault" if epoch == keys.live_epoch else "changes no state"
    return {"old_epoch": old_epoch, "new_epoch": new_epoch, "log_count": log_count, "effect": effect}


def _marker() -> Document:
    """Return the body, tag input, tag and name of markers and everything that a verifier does not recognise."""
    document = Document(
        "superseded-marker",
        ["ADR 0017, amendment of 2026-12-22 (byte layout of the supersession marker)",
         "ADR 0017, amendment of 2026-12-22 (the epoch of a restored vault), the marker body and its checks",
         "ADR 0017, notes of 2026-12-30 in section 4 of the first of these (the name first, the numbers of the body)",
         "ADR 0015, amendment of 2026-12-22 (byte layouts), item 11 with its notes of 2026-12-30",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30"],
        MARKER_CHECKS,
        text_form=False,
    )
    document.record("keys of the verifier, with the live epoch of each case that states no other", inputs=KEYS.shown())
    lowest_of_20 = 10**19
    for name, old_epoch, new_epoch, log_count, key in (
        ("live epoch, new epoch one above", 3, 4, 5310, KEYS.current),
        ("live epoch, new epoch several above", 3, 9, 5310, KEYS.current),
        ("live epoch, new epoch at the largest u64", 3, U64_MAX, 5310, KEYS.current),
        ("log count 0", 3, 4, 0, KEYS.current),
        ("lower epoch under a retired K_name", 2, 3, 4000, KEYS.retired[1]),
        ("every number at 20 digits", lowest_of_20, U64_MAX, U64_MAX, KEYS.current),
    ):
        keys = replace(KEYS, live_epoch=max(old_epoch, KEYS.live_epoch))
        body = write_body(old_epoch, new_epoch, log_count)
        values = _values(old_epoch, body)
        file_name = _marker_name(old_epoch, tag_of(MARKER, key, values))
        if old_epoch == lowest_of_20 and (len(body), len(file_name)) != (BODY_CAP, NAME_CAP):
            raise AssertionError("the body or the name does not have its greatest length")
        document.vector(
            name, MARKER, values, body_text=body.decode(), key=key, hmac=hmac_sha256(key, MARKER.build(values)),
            tag=tag_of(MARKER, key, values), file_name=file_name, live_epoch=keys.live_epoch,
            verified=verify_marker(file_name, body, keys),
        )
    body = write_body(3, 4, 5310)
    tag = tag_of(MARKER, KEYS.current, _values(3, body))
    suffixed = _marker_name(3, tag).replace(".marker", " 1.marker")
    document.record("conflict suffix 1 before the extension", inputs={"file_name": suffixed, "body": body.decode()},
                    verified=verify_marker(suffixed, body, KEYS))
    _add_input_refusals(document, body)
    _add_file_refusals(document, body, tag)
    return document


def _add_input_refusals(document: Document, body: bytes) -> None:
    """Add the refusals of the tag input itself."""
    head = encoded_label(MARKER.label) + VAULT_ID + (3).to_bytes(8, "big")
    for name, check, change in (("short", "trailing_bytes", -1), ("long", "truncated", 1)):
        document.refuse_bytes(
            f"tag input: length one {name}", check, MARKER, head + (len(body) + change).to_bytes(4, "big") + body
        )
    document.refuse_values(
        "tag input: a body of 96 bytes", "over_length_cap", MARKER, _values(3, b"x" * (BODY_CAP + 1))
    )
    document.refuse_values("tag input: old epoch 0", "out_of_range", MARKER, _values(0, body))
    document.refuse_values(
        "tag input: a vault id of zero bytes", "zero_identifier", MARKER, _values(3, body, bytes(16))
    )


def _add_file_refusals(document: Document, body: bytes, tag: bytes) -> None:
    """Add the markers that do not verify, first by their name, key or tag and then by their body."""
    def refuse(name: str, check: str, file_name: str, data: bytes) -> None:
        """Add one marker file that is not recognised."""
        document.refuse_call(
            name, check, lambda: verify_marker(file_name, data, KEYS),
            inputs={"file_name": file_name, "body": data.decode()},
        )

    def tagged(epoch: int, data: bytes, key: bytes = KEYS.current, vault_id: bytes = VAULT_ID) -> str:
        """Return the name of a marker with the tag of its own epoch and body."""
        return _marker_name(epoch, tag_of(MARKER, key, _values(epoch, data, vault_id)))

    good, older, higher = _marker_name(3, tag), write_body(2, 3, 4000), write_body(4, 5, 5310)
    retired = KEYS.retired[1]
    # The same fields under the label of the snapshot name.
    other_label = Layout("backup-name/v1", MARKER.body)
    for name, check, file_name, data in (
        ("live epoch renamed to a lower one", "tag_mismatch", _marker_name(2, tag), body),
        ("lower epoch renamed to the live one", "tag_mismatch",
         tagged(2, older, retired).replace("-e2-", "-e3-"), older),
        ("tag made for another vault with the same first 4 bytes of its id", "tag_mismatch",
         tagged(3, body, vault_id=VAULT_ID[:4] + made_up(0x01, 12)), body),
        ("name of another vault", "other_vault", good.replace("80818283-", "90919293-"), body),
        ("a changed byte in the body", "tag_mismatch", good, body.replace(b"5310", b"5311")),
        ("a K_name that this vault never had", "tag_mismatch", tagged(3, body, made_up(0xF0, HASH_SIZE)), body),
        ("live epoch, tagged under a retired K_name", "tag_mismatch", tagged(3, body, retired), body),
        ("lower epoch, tagged under the current K_name", "tag_mismatch", tagged(2, older), older),
        ("epoch above the live one, tagged under the current K_name", "epoch_above_live", tagged(4, higher), higher),
        ("epoch above the live one, tagged under a retired K_name", "epoch_above_live",
         tagged(4, higher, retired), higher),
        ("the same fields under the label backup-name/v1", "tag_mismatch",
         _marker_name(3, tag_of(other_label, KEYS.current, _values(3, body))), body),
        ("name with a leading zero in the epoch", "name_form", good.replace("-e3-", "-e03-"), body),
        ("name with epoch 0", "name_form", good.replace("-e3-", "-e0-"), body),
        ("name with an epoch one above the largest u64", "name_form", good.replace("-e3-", f"-e{U64_MAX + 1}-"), body),
        ("name with an epoch of 2^64 + 3, tagged as 3", "name_form", good.replace("-e3-", f"-e{2**64 + 3}-"), body),
        ("name with the largest u64 as its epoch, above the live one", "epoch_above_live",
         good.replace("-e3-", f"-e{U64_MAX}-"), body),
        ("name with an upper-case E", "name_form", good.replace("-e3-", "-E3-"), body),
        ("name with an upper-case extension", "name_form", good.replace(".marker", ".MARKER"), body),
        ("a body of another form under the tag of the right body", "tag_mismatch", good, b"epoch 3"),
        ("a wrong name with a body of 96 bytes", "name_form", good + "x", b"x" * (BODY_CAP + 1)),
        ("name with a digit outside ASCII in the epoch", "name_form", good.replace("-e3-", "-e\u0663-"), body),
        ("name with a letter after the extension", "name_form", good + "x", body),
        ("name with a line feed after the extension", "name_form", good + "\n", body),
        ("name with an upper-case tag", "name_form", _marker_name(3, tag).replace(tag.hex(), tag.hex().upper()), body),
        ("conflict suffix 0", "name_form", good.replace(".marker", " 0.marker"), body),
        ("a body of 96 bytes, refused before the tag", "over_length_cap", good, b"x" * (BODY_CAP + 1)),
    ):
        refuse(name, check, file_name, data)
    for name, check, text in (
        ("another old epoch than the name", "epoch_differs", "epoch 2 superseded by 4 at log count 5310"),
        ("a new epoch equal to the old one", "new_epoch_not_above", "epoch 3 superseded by 3 at log count 5310"),
        ("a new epoch below the old one", "new_epoch_not_above", "epoch 3 superseded by 2 at log count 5310"),
        ("a log count one above the largest u64", "body_form", f"epoch 3 superseded by 4 at log count {U64_MAX + 1}"),
        ("a new epoch one above the largest u64", "body_form",
         f"epoch 3 superseded by {U64_MAX + 1} at log count 5310"),
        ("a new epoch of 2^64 + 4", "body_form", f"epoch 3 superseded by {2**64 + 4} at log count 5310"),
        ("a leading zero in the log count", "body_form", "epoch 3 superseded by 4 at log count 05310"),
        ("a leading zero in the old epoch", "body_form", "epoch 03 superseded by 4 at log count 5310"),
        ("a leading zero in the new epoch", "body_form", "epoch 3 superseded by 04 at log count 5310"),
        ("a new epoch of 0", "body_form", "epoch 3 superseded by 0 at log count 5310"),
        ("a log count of 00", "body_form", "epoch 3 superseded by 4 at log count 00"),
        ("a plus sign", "body_form", "epoch 3 superseded by 4 at log count +1"),
        ("a digit outside ASCII", "body_form", "epoch 3 superseded by \u0664 at log count 5310"),
        ("old epoch 0", "body_form", "epoch 0 superseded by 4 at log count 5310"),
        ("a trailing line feed", "body_form", "epoch 3 superseded by 4 at log count 5310\n"),
        ("a double space", "body_form", "epoch 3 superseded  by 4 at log count 5310"),
        ("an empty body", "body_form", ""),
    ):
        refuse(f"valid tag, body with {name}", check, tagged(3, text.encode()), text.encode())
    largest = replace(KEYS, live_epoch=U64_MAX)
    text = f"epoch {U64_MAX} superseded by {U64_MAX} at log count 5310".encode()
    file_name = tagged(U64_MAX, text)
    document.refuse_call(
        "valid tag, body with the largest u64 as the old epoch, which is the live one here", "new_epoch_not_above",
        lambda: verify_marker(file_name, text, largest),
        inputs={"file_name": file_name, "body": text.decode(), "live_epoch": U64_MAX},
    )


def restored_epoch(chosen: int, generations: list[int], mark: int | None, new_epochs: list[int]) -> dict[str, Any]:
    """Return the base B, the marker epochs that count and the epoch of the restored vault.

    `generations` holds the epoch of each generation that opens, and `new_epochs` that of each marker that verifies.
    """
    base = max([chosen, *generations, *([] if mark is None else [mark])])
    if base == U64_MAX:
        raise Refused("no_epoch_above")
    bound = min(base + EPOCH_BOUND, U64_MAX)
    counted = [epoch for epoch in new_epochs if epoch <= bound and epoch != U64_MAX]
    return {"base": base, "counted": counted, "restored_epoch": max([base, *counted]) + 1}


def rotated_epoch(epoch: int) -> int:
    """Return the epoch of a rotation without a restore."""
    if epoch == U64_MAX:
        raise Refused("no_epoch_above")
    return epoch + 1


def _add_epochs(document: Document) -> None:
    """Add the epoch of a restored vault for each kind of input, and the two refusals at the largest u64."""
    below_largest = U64_MAX - 1
    for name, chosen, generations, mark, new_epochs, expected in (
        ("no marker", 3, [3], 3, [], 4),
        ("the vault in force does not open and the mark cannot be read", 1, [], None, [2], 3),
        ("the mark is the highest", 2, [3], 5, [], 6),
        ("more than one generation opens", 2, [3, 6, 4], 5, [], 7),
        ("a marker that counts and is below B", 5, [5], 5, [2], 6),
        ("two markers count, the higher one first", 3, [3], 3, [9, 7], 10),
        ("two markers count, the higher one last", 3, [3], 3, [7, 9], 10),
        ("a marker at B + 1,024 counts", 3, [3], 3, [3 + 1024], 1028),
        ("a marker at B + 1,025 is left out", 3, [3], 3, [3 + 1025], 4),
        ("a marker at the largest u64 is left out", 3, [3], 3, [U64_MAX], 4),
        ("one marker counts and one is left out", 3, [3], 3, [7, U64_MAX], 8),
        ("B one below the largest u64", 3, [below_largest], 3, [], U64_MAX),
        ("B one below the largest u64, with a marker at the largest u64", 3, [below_largest], 3, [U64_MAX], U64_MAX),
        ("B 1,025 below the largest u64, with a marker at its bound", 3, [U64_MAX - 1025], 3, [below_largest], U64_MAX),
    ):
        got = restored_epoch(chosen, generations, mark, new_epochs)
        if got["restored_epoch"] != expected:
            raise AssertionError(f"{name}: {got}")
        document.record(name, inputs={
            "chosen_backup": chosen, "generations_that_open": generations, "high_water_mark": mark,
            "new_epochs_of_verified_markers": new_epochs,
        }, **got)
    document.record("rotation without a restore", inputs={"epoch": 3}, new_epoch=rotated_epoch(3))
    for name, source, inputs in (
        ("restore: the chosen backup has the largest u64", "the chosen backup", (U64_MAX, [3], 3, [])),
        ("restore: a generation that opens has the largest u64", "a generation", (3, [U64_MAX], 3, [])),
        ("restore: the mark has the largest u64", "the high-water mark", (3, [3], U64_MAX, [])),
    ):
        document.refuse_call(name, "no_epoch_above", lambda: restored_epoch(*inputs), inputs=dict(zip(
            ("chosen_backup", "generations_that_open", "high_water_mark", "new_epochs_of_verified_markers"), inputs
        )), source_that_the_error_names=source)
    document.refuse_call(
        "rotation: the epoch is the largest u64", "no_epoch_above", lambda: rotated_epoch(U64_MAX),
        inputs={"epoch": U64_MAX},
    )
    above = build_name("snapshot", KEYS.retired[0], snapshot_values(epoch=4))
    document.refuse_call(
        "a backup name above the live epoch 3, tagged under a retired K_name, does not verify and adds nothing",
        "epoch_above_live", lambda: verify_name(above, KEYS), inputs={"file_name": above, **KEYS.shown()},
    )


def _add_marker_pairs(document: Document) -> None:
    """Add the two markers of a restore whose backup has another epoch or K_name than the vault in force."""
    chosen_key, in_force_key = made_up(0x50, HASH_SIZE), made_up(0x70, HASH_SIZE)
    for name, chosen, in_force in (
        ("restore of a backup of an earlier epoch", (2, 4000), (3, 5310)),
        ("restore of a backup of a later epoch", (5, 9000), (3, 5310)),
        ("restore of a backup of the same epoch with another K_name", (3, 4000), (3, 5310)),
    ):
        new_epoch = restored_epoch(chosen[0], [in_force[0]], None, [])["restored_epoch"]
        markers = {}
        for title, (epoch, log_count), key in (
            ("chosen_backup", chosen, chosen_key), ("vault_in_force", in_force, in_force_key)
        ):
            body = write_body(epoch, new_epoch, log_count)
            values = _values(epoch, body)
            markers[title] = {
                "k_name": key.hex(), "body": body.decode(), "bytes": MARKER.build(values).hex(),
                "file_name": _marker_name(epoch, tag_of(MARKER, key, values)),
            }
        document.record(f"both markers after a {name}", inputs={
            "chosen_backup": {"epoch": chosen[0], "log_count_carried_over": chosen[1]},
            "vault_in_force": {"epoch": in_force[0], "log_count_at_the_write_hold": in_force[1]},
        }, new_epoch=new_epoch, markers=markers)


def _epoch() -> Document:
    """Return the epoch rule and the markers that follow from it."""
    document = Document(
        "restore-epoch",
        ["ADR 0017, amendment of 2026-12-22 (the epoch of a restored vault)",
         "ADR 0017, amendment of 2026-12-22 (rollback detection and failed opens in 0.1), the markers of a restore",
         "ADR 0017, amendment of 2026-12-28 (a restore that finds more than one generation)"],
        {
            "no_epoch_above": "The epoch that counts is the largest u64, so there is none above it.",
            "epoch_above_live": "The file name shows an epoch above the live one, so no key is tried.",
        },
        text_form=False,
    )
    _add_epochs(document)
    _add_marker_pairs(document)
    document.not_made(
        "nothing is written after a refusal at the largest u64", "It is a test of the core and has no bytes to compare."
    )
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_marker(), _epoch()]
