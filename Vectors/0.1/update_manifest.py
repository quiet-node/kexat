"""Vectors of the signed body of the update manifest and of the checks behind its signature (ADR 0041, 2026-12-25)."""

from dataclasses import dataclass, replace
from typing import Any

from codec import HASH_SIZE, U32_MAX, U64_MAX, Document, Reader, Refused, encoded_label, made_up

LABEL = "update-manifest/v1"
SIGNATURE_SIZE = 64
RESPONSE_MIN, RESPONSE_MAX = 156, 165
NAME_MIN, NAME_MAX = 11, 20
FILE_SIZE_MAX = 2**30
AHEAD_MAX = 86_400
NANOSECONDS = 10**9

ERRORS = {
    "manifest_size": "The response is shorter than 156 or longer than 165 bytes.",
    "manifest_truncated": "Fewer bytes remain than the next field needs.",
    "manifest_label": "The first 19 bytes are not the encoded label.",
    "manifest_version": "The format version is not 0x01.",
    "manifest_build": "The build number is 0 or above 4,294,967,295.",
    "manifest_flag": "The security flag is neither 0x00 nor 0x01.",
    "manifest_name_length": "The byte count of the file name is below 11 or above 20.",
    "manifest_file_size": "The file size is 0 or above 1,073,741,824.",
    "manifest_trailing": "A byte is left after the last field.",
    "manifest_name": "The file name is not the one of the build number.",
    "manifest_time_ahead": "The issue time is over 86,400 seconds ahead, or the clock gives no usable time.",
    "manifest_below_running": "The build number is below the running build.",
    "manifest_older_build": "The build number is below that of the mark.",
    "manifest_older_time": "The issue time is below that of the mark.",
}


@dataclass(frozen=True)
class Mark:
    """The build number and issue time of the newest accepted manifest, with the public key that verified it."""

    key: bytes
    build_number: int
    issue_time: int

    def shown(self) -> dict[str, Any]:
        """Return the mark as JSON values."""
        return {"key": self.key.hex(), "build_number": self.build_number, "issue_time": self.issue_time}


@dataclass(frozen=True)
class Core:
    """What the core compares a manifest with. `clock` is seconds and nanoseconds, or None when it is unreadable."""

    key: bytes
    running_build: int
    build_time: int
    clock: tuple[int, int] | None
    stored_mark: Mark | None

    @property
    def mark(self) -> Mark:
        """Return the stored mark, or the fresh one of a first install and of a build with another key."""
        if self.stored_mark is None or self.stored_mark.key != self.key:
            return Mark(self.key, self.running_build, self.build_time)
        return self.stored_mark

    def shown(self) -> dict[str, Any]:
        """Return the state as JSON values."""
        clock = None if self.clock is None else {"seconds": self.clock[0], "nanoseconds": self.clock[1]}
        return {
            "compiled_in_key": self.key.hex(), "running_build": self.running_build, "build_time": self.build_time,
            "clock": clock, "stored_mark": self.stored_mark and self.stored_mark.shown(),
        }


TIME = 1_798_588_800
# Made-up bytes that stand for public keys: this program checks no signature.
KEY, OTHER_KEY = made_up(0x10, HASH_SIZE), made_up(0x50, HASH_SIZE)
CORE = Core(KEY, 5, TIME - 900_000, (TIME + 3_600, 0), Mark(KEY, 8, TIME - 86_400))
# The key of the build with one bit changed, in its first and in its last byte: the whole key counts.
FIRST_BYTE_KEY, LAST_BYTE_KEY = bytes([KEY[0] ^ 1]) + KEY[1:], KEY[:-1] + bytes([KEY[-1] ^ 1])
FILE_HASH = made_up(0xA0, HASH_SIZE)


def file_name(build: int) -> bytes:
    """Return the one file name of a build."""
    return b"Kexat-%d.pkg" % build


def pack(
    build: int = 10, *, label: bytes = encoded_label(LABEL), version: int = 1, issue_time: int = TIME, flag: int = 0,
    name: bytes | None = None, name_count: int | None = None, file_size: int = 20_000_000,
) -> bytes:
    """Return the bytes of a body without checking a value, so that a refused value can be shown as bytes."""
    name = file_name(build) if name is None else name
    count = len(name) if name_count is None else name_count
    return b"".join((
        label, bytes([version]), build.to_bytes(8, "big"), issue_time.to_bytes(8, "big"), bytes([flag]),
        count.to_bytes(4, "big"), name, file_size.to_bytes(8, "big"), FILE_HASH,
    ))


def read_body(body: bytes) -> dict[str, Any]:
    """Return the eight values of a body (steps 3 and 4 of the reading order)."""
    reader = Reader(body)

    def take(size: int) -> bytes:
        """Return the next bytes, or refuse with the error of this layout."""
        try:
            return reader.take(size)
        except Refused:
            raise Refused("manifest_truncated") from None

    def number(size: int, low: int, high: int, error: str) -> int:
        """Return the next integer when it lies in its range."""
        value = int.from_bytes(take(size), "big")
        if not low <= value <= high:
            raise Refused(error)
        return value

    if take(len(LABEL) + 1) != encoded_label(LABEL):
        raise Refused("manifest_label")
    values = {
        "label": LABEL,
        "format_version": number(1, 1, 1, "manifest_version"),
        "build_number": number(8, 1, U32_MAX, "manifest_build"),
        "issue_time": int.from_bytes(take(8), "big"),
        "security_release": number(1, 0, 1, "manifest_flag") == 1,
        # The name is any byte string until step 5 compares it.
        "file_name": take(number(4, NAME_MIN, NAME_MAX, "manifest_name_length")).decode("latin-1"),
        "file_size": number(8, 1, FILE_SIZE_MAX, "manifest_file_size"),
        "file_sha256": take(HASH_SIZE).hex(),
    }
    try:
        reader.end()
    except Refused:
        raise Refused("manifest_trailing") from None
    return values


def check_response_size(size: int) -> None:
    """Refuse a response by its length alone (step 1)."""
    if not RESPONSE_MIN <= size <= RESPONSE_MAX:
        raise Refused("manifest_size")


def check_issue_time(issue_time: int, clock: tuple[int, int] | None) -> None:
    """Refuse an issue time too far ahead, and every clock that gives no usable limit (step 5 (b))."""
    if clock is None or clock[0] < 0 or clock[0] + AHEAD_MAX > U64_MAX or issue_time > clock[0] + AHEAD_MAX:
        raise Refused("manifest_time_ahead")


def accept(body: bytes, core: Core) -> tuple[dict[str, Any], Mark]:
    """Return the values of a manifest and the new mark after steps 1, 3, 4 and 5. Its signature counts as valid."""
    check_response_size(SIGNATURE_SIZE + len(body))
    values = read_body(body)
    build, issue_time, mark = values["build_number"], values["issue_time"], core.mark
    if values["file_name"].encode("latin-1") != file_name(build):
        raise Refused("manifest_name")
    check_issue_time(issue_time, core.clock)
    for older, error in (
        (build < core.running_build, "manifest_below_running"),
        (build < mark.build_number, "manifest_older_build"),
        (issue_time < mark.issue_time, "manifest_older_time"),
    ):
        if older:
            raise Refused(error)
    return values, Mark(core.key, build, issue_time)


def _add_accepted(document: Document) -> None:
    """Add every accepted end of a limit and every way in which a manifest moves the mark."""
    first = replace(CORE, running_build=1, stored_mark=Mark(KEY, 1, TIME - 86_400))
    at_limit = TIME + 3_600 + AHEAD_MAX
    for name, body, core in (
        ("shortest response: build 1, name of 11 bytes", pack(1), first),
        ("longest response: build 4,294,967,295, name of 20 bytes", pack(U32_MAX), CORE),
        ("build 10, not a security release", pack(), CORE),
        ("build 10, a security release", pack(flag=1), CORE),
        ("file size 1", pack(file_size=1), CORE),
        ("file size 1,073,741,824", pack(file_size=FILE_SIZE_MAX), CORE),
        ("issue time exactly 86,400 seconds ahead", pack(issue_time=at_limit), CORE),
        ("build number and issue time equal to the mark, build number equal to the running build", pack(),
         replace(CORE, running_build=10, stored_mark=Mark(KEY, 10, TIME))),
        ("the latest clock to which 86,400 seconds can be added", pack(),
         replace(CORE, clock=(U64_MAX - AHEAD_MAX, 0))),
        ("mark: first install", pack(), replace(CORE, stored_mark=None)),
        ("mark: a stored mark of another key, with higher values", pack(),
         replace(CORE, stored_mark=Mark(OTHER_KEY, 900, TIME + 900))),
        ("mark: a stored mark whose key differs in the first byte only, with higher values", pack(),
         replace(CORE, stored_mark=Mark(FIRST_BYTE_KEY, 900, TIME + 900))),
        ("mark: a stored mark whose key differs in the last byte only, with higher values", pack(),
         replace(CORE, stored_mark=Mark(LAST_BYTE_KEY, 900, TIME + 900))),
        ("mark: higher build number, equal issue time", pack(), replace(CORE, stored_mark=Mark(KEY, 9, TIME))),
        ("mark: equal build number, later issue time", pack(), replace(CORE, stored_mark=Mark(KEY, 10, TIME - 1))),
        ("mark: higher build number, later issue time", pack(), replace(CORE, stored_mark=Mark(KEY, 9, TIME - 1))),
    ):
        values, mark = accept(body, core)
        document.record(
            name, inputs={"core": core.shown()}, bytes=body, response_size=SIGNATURE_SIZE + len(body), decoded=values,
            mark_after=mark.shown(), update_available=mark.build_number > core.running_build,
        )
    for issue_time in (0, U64_MAX):
        body = pack(issue_time=issue_time)
        document.record(f"steps 3 and 4 alone: issue time {issue_time}", bytes=body, decoded=read_body(body))
    for name, stored in (
        ("above the running build", Mark(KEY, 6, TIME)), ("at the running build", Mark(KEY, 5, TIME)),
        ("below the running build", Mark(KEY, 4, TIME)),
        ("of another key, above the running build", Mark(OTHER_KEY, 6, TIME)),
    ):
        core = replace(CORE, stored_mark=stored)
        document.record(
            f"update available: a stored mark {name}", inputs={"core": core.shown()}, mark=core.mark.shown(),
            update_available=core.mark.build_number > core.running_build,
            issue_time_of_the_45_day_warning=core.mark.issue_time,
        )


def _add_refused(document: Document) -> None:
    """Add each error that needs no signature, helper or running core, and the inputs that fail two checks.

    Of two checks that fail, the first one names the error.
    """
    def refuse(name: str, error: str, body: bytes, **change: Any) -> None:
        """Add one body that is refused in the given state, which leaves the mark as it was."""
        core = replace(CORE, **change)
        document.refuse_call(
            name, error, lambda: accept(body, core), inputs={"core": core.shown()}, bytes=body,
            response_size=SIGNATURE_SIZE + len(body), mark_after=core.mark.shown(),
        )

    good, name_11 = pack(), file_name(11)
    ahead = TIME + 3_600 + AHEAD_MAX + 1
    older = Mark(KEY, 12, TIME - 1)
    for name, error, body in (
        ("label with /v2", "manifest_label", pack(label=encoded_label("update-manifest/v2"))),
        ("the 18 characters of the label, then 0x01", "manifest_label", pack(label=LABEL.encode() + b"\1")),
        ("format version 0", "manifest_version", pack(version=0)),
        ("format version 2", "manifest_version", pack(version=2)),
        ("build number 0", "manifest_build", pack(0)),
        ("build number 4,294,967,296", "manifest_build", pack(U32_MAX + 1)),
        ("build number 4,294,967,306 with the name of build 10", "manifest_build",
         pack(U32_MAX + 11, name=file_name(10))),
        ("security flag 0x02", "manifest_flag", pack(flag=2)),
        ("name count 10", "manifest_name_length", pack(name_count=10)),
        ("name count 21", "manifest_name_length", pack(name_count=21)),
        ("name count 0xFFFFFFFF, refused before the name is read", "manifest_name_length", pack(name_count=U32_MAX)),
        ("name of 12 bytes with the count 11", "manifest_file_size", pack(name_count=11)),
        ("name of 12 bytes with the count 13", "manifest_truncated", pack(name_count=13, file_size=4_194_303)),
        ("file size 0", "manifest_file_size", pack(file_size=0)),
        ("file size 1,073,741,825", "manifest_file_size", pack(file_size=FILE_SIZE_MAX + 1)),
        ("file size 4,294,967,396", "manifest_file_size", pack(file_size=U32_MAX + 101)),
        ("shortest body cut by one byte", "manifest_size", pack(1)[:-1]),
        ("longest body with one byte added", "manifest_size", pack(U32_MAX) + b"\0"),
        ("build 10 cut by one byte", "manifest_truncated", good[:-1]),
        ("build 10 with one byte added", "manifest_trailing", good + b"\0"),
        ("name of build 11 for build 10", "manifest_name", pack(name=name_11)),
        ("name with one more byte at its end", "manifest_name", pack(name=file_name(10) + b"x")),
        ("name with a zero byte at its end", "manifest_name", pack(name=file_name(10) + b"\0")),
        ("name with a leading zero", "manifest_name", pack(name=b"Kexat-010.pkg")),
        ("name in lower case", "manifest_name", pack(name=b"kexat-10.pkg")),
        ("name with 0xFF as its first byte", "manifest_name", pack(name=b"\xff" + file_name(10)[1:])),
        ("issue time 86,401 seconds ahead", "manifest_time_ahead", pack(issue_time=ahead)),
        ("issue time 2^64 - 1", "manifest_time_ahead", pack(issue_time=U64_MAX)),
        ("issue time 4,294,967,296 seconds after an accepted one", "manifest_time_ahead",
         pack(issue_time=TIME + U32_MAX + 1)),
        ("fields 1 and 2", "manifest_label", pack(label=encoded_label("update-manifest/v2"), version=2)),
        ("fields 2 and 3", "manifest_version", pack(0, version=2)),
        ("fields 3 and 5", "manifest_build", pack(0, flag=2)),
        ("field 5 and the count of field 6", "manifest_flag", pack(flag=2, name_count=10)),
        ("the count of field 6 and field 7", "manifest_name_length", pack(name_count=10, file_size=0)),
        ("file size 0, cut by one byte", "manifest_file_size", pack(file_size=0)[:-1]),
        ("file size 0, one byte added", "manifest_file_size", pack(file_size=0) + b"\0"),
        ("name of build 11, cut by one byte", "manifest_truncated", pack(name=name_11)[:-1]),
        ("name of build 11, one byte added", "manifest_trailing", pack(name=name_11) + b"\0"),
        ("name of build 11 and issue time 86,401 seconds ahead", "manifest_name", pack(name=name_11, issue_time=ahead)),
    ):
        refuse(name, error, body)
    for name, error, body, change in (
        # Issue time 0 is not ahead of any clock, so only the clock itself can give this error.
        ("clock before 1970, issue time 0", "manifest_time_ahead", pack(issue_time=0), {"clock": (-1, 0)}),
        ("clock that cannot be read, issue time 0", "manifest_time_ahead", pack(issue_time=0), {"clock": None}),
        ("clock to which 86,400 seconds cannot be added, issue time 0", "manifest_time_ahead", pack(issue_time=0),
         {"clock": (U64_MAX - AHEAD_MAX + 1, 0)}),
        ("issue time 86,401 seconds after a whole second, clock 0.9 seconds past it", "manifest_time_ahead",
         pack(issue_time=TIME + AHEAD_MAX + 1), {"clock": (TIME, 9 * NANOSECONDS // 10)}),
        ("build number below the running build", "manifest_below_running", good, {"running_build": 11}),
        ("build number below the mark, later issue time", "manifest_older_build", good, {"stored_mark": older}),
        ("issue time below the mark, higher build number", "manifest_older_time", good,
         {"stored_mark": Mark(KEY, 9, TIME + 1)}),
        ("issue time below the mark, same build number", "manifest_older_time", good,
         {"stored_mark": Mark(KEY, 10, TIME + 1)}),
        ("first install: build number below the running build", "manifest_below_running", good,
         {"running_build": 11, "stored_mark": None}),
        ("first install: issue time below the build time", "manifest_older_time",
         pack(issue_time=CORE.build_time - 1), {"stored_mark": None}),
        ("a stored mark of another key: issue time below the build time", "manifest_older_time",
         pack(issue_time=CORE.build_time - 1), {"stored_mark": Mark(OTHER_KEY, 1, 0)}),
        ("issue time 86,401 seconds ahead and build number below the running build", "manifest_time_ahead",
         pack(issue_time=ahead), {"running_build": 11}),
        ("build number below the running build and below the mark", "manifest_below_running", good,
         {"running_build": 11, "stored_mark": older}),
        ("build number and issue time below the mark", "manifest_older_build", good,
         {"stored_mark": Mark(KEY, 12, TIME + 1)}),
    ):
        refuse(name, error, body, **change)
    for size in (0, SIGNATURE_SIZE - 1, SIGNATURE_SIZE, RESPONSE_MIN - 1, RESPONSE_MAX + 1):
        document.refuse_call(
            f"a response of {size} bytes, whatever they are", "manifest_size", lambda: check_response_size(size),
            inputs={"response": bytes(size).hex(), "core": CORE.shown()},
            mark_after=CORE.mark.shown(),
        )
    _add_cuts(document, good)


def _add_cuts(document: Document, good: bytes) -> None:
    """Add, for steps 3 and 4 alone, the empty body and the body cut one byte before the end of each field."""
    document.refuse_call("steps 3 and 4 alone: the empty body", "manifest_truncated", lambda: read_body(b""), bytes=b"")
    end = 0
    for field, width in (
        ("the label", 19), ("the format version", 1), ("the build number", 8), ("the issue time", 8),
        ("the security flag", 1), ("the count of the file name", 4), ("the file name", 12), ("the file size", 8),
        ("the file hash", HASH_SIZE),
    ):
        end += width
        cut = good[: end - 1]
        document.refuse_call(
            f"steps 3 and 4 alone: cut inside {field}", "manifest_truncated", lambda: read_body(cut), bytes=cut
        )
    if end != len(good):
        raise AssertionError("the widths of the fields do not add up to the body")


def _add_not_made(document: Document) -> None:
    """Name each vector that needs a signature, the helper job, the running core, the release tool or a decision."""
    signature = "It needs Ed25519, which the Python standard library does not have (ADR 0042, amendment of 2026-12-30)."
    for name in (
        "the 64 signature bytes of every accepted response",
        "every refusal with manifest_signature",
        "a wrong label together with an invalid signature",
        "the signing step refuses a private key that does not belong to the compiled-in key",
    ):
        document.not_made(name, signature)
    document.not_made(
        "every refusal with manifest_helper", "The helper job reads the manifest in 0.2. In 0.1 the core reads it."
    )
    core = "It is a test of the running core and has no bytes to compare."
    document.not_made(
        "a stored mark that is missing although an earlier start had written it, and one that cannot be read",
        "In both cases no update counts as available. How the core tells the first one from a first install, and what"
        " it does with a manifest then, is open (PRD OQ-189). A stored_mark of null stands for a first install only.",
    )
    document.not_made("the newest accepted manifest stays as it is after every refusal", core)
    document.not_made("a write of the mark that fails (manifest_mark), before and after its rename", core)
    document.not_made("kexat update refuses while the core holds no accepted manifest of the mark", core)
    document.not_made(
        "the signing step refuses each body that fails step 1, 3, 4 or 5 (a), and an issue time 86,401 seconds ahead of"
        " its own clock",
        "It is a test of the release tool. The bodies are the refusals of this file that have bytes and any"
        " error other than manifest_time_ahead, manifest_below_running, manifest_older_build and manifest_older_time.",
    )


def documents() -> list[Document]:
    """Return the vector files of this module."""
    document = Document(
        "update-manifest-body",
        ["ADR 0041, amendment of 2026-12-25 (the bytes of the update manifest). It names the label"
         " update-manifest/v1",
         "ADR 0041, amendment of 2026-12-23 (time check, the mark belongs to the key)"],
        ERRORS,
        text_form=False,
    )
    _add_accepted(document)
    _add_refused(document)
    _add_not_made(document)
    return [document]
