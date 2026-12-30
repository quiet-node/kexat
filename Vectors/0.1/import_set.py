"""Vectors of the import set hash (ADR 0059, amendments of 2026-12-23, 2026-12-27 and 2026-12-28)."""

import re
from dataclasses import dataclass
from ipaddress import IPv6Address
from typing import Any

from codec import (
    U64, Bytes, Document, Enum, Field, Identifier, Layout, Optional, Reader, Refused, Struct, Text, described,
    encoded_label, made_up, sha256,
)
from totp import SEED_RECORD, SeedRecord

API_KEY, LOGIN = 1, 3
ROWS_MAX = 2_000
CHANGED = "The bytes of a set of the rows that the inputs describe."
CAP = 65_536

_LABEL = "[a-z0-9_](?:[a-z0-9_-]{0,61}[a-z0-9_])?"
_NAME = re.compile(rf"(?:{_LABEL}\.)*(?!(?:[0-9]+|0x[0-9a-f]*)\Z){_LABEL}")
_OCTET = "(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])"
_IPV4 = re.compile(rf"{_OCTET}(?:\.{_OCTET}){{3}}")
_IPV6 = re.compile(r"\[([0-9a-f:]+)\]")


def _shortest_ipv6(address: IPv6Address) -> str:
    """Return the text that the IPv6 serialiser of the URL Standard writes, without brackets."""
    groups = [int.from_bytes(address.packed[at : at + 2], "big") for at in range(0, 16, 2)]
    text = [f"{group:x}" for group in groups]
    # The longest run of zero groups comes first, and of two equally long ones the earlier.
    runs = [(size, -at) for at in range(8) for size in range(2, 9 - at) if not any(groups[at : at + size])]
    if not runs:
        return ":".join(text)
    size, at = max(runs)
    return f"{':'.join(text[:-at])}::{':'.join(text[size - at:])}"


def check_stored_host(host: str) -> None:
    """Refuse a host that is not in one of the three stored forms (amendment on website names, point 3)."""
    if _NAME.fullmatch(host) or _IPV4.fullmatch(host):
        return
    if found := _IPV6.fullmatch(host):
        try:
            if _shortest_ipv6(IPv6Address(found[1])) == found[1]:
                return
        except ValueError:
            pass
    raise Refused("host_form")


_PORT = U64(1, 65_535)
_HOST = Struct((("host", Text(1, 253, check_stored_host)), ("port", _PORT)))


def _check_exported_host(host: str) -> None:
    """Refuse a byte outside ASCII. The host stands as the file gives it, capitals included."""
    if not host.isascii():
        raise Refused("host_form")


_EXPORTED_HOST = Struct((("host", Text(1, 253, _check_exported_host)), ("port", _PORT)))
_TEXT = Text(1, CAP)


def _check_presence(row: dict[str, Any]) -> None:
    """Refuse a row that holds a field that its kind does not allow, or lacks one that it needs."""
    login_only = [row[name] is not None for name in ("username", "password", "seed_record")]
    if row["kind"] == LOGIN:
        legal = all(row[name] is None for name in ("api_key", "header", "exported"))
    else:
        needed = all(row[name] is not None for name in ("host", "api_key", "header"))
        legal = needed and not any(login_only) and (row["exported"] is None) == (row["export_item_id"] is not None)
    if not legal:
        raise Refused("row_presence")


ROW = Struct((
    ("kind", Enum(frozenset({API_KEY, LOGIN}))),
    ("export_item_id", Optional(_TEXT)),
    ("name", _TEXT),
    ("host", Optional(_HOST)),
    ("username", Optional(_TEXT)),
    ("password", Optional(Bytes(1, CAP))),
    ("seed_record", Optional(SeedRecord(25, 79))),
    ("api_key", Optional(Bytes(8, CAP))),
    ("header", Optional(Struct((("name", Text(1, 64)), ("prefix", Text(0, 32)))))),
    ("exported", Optional(Struct((("host", Optional(_EXPORTED_HOST)), ("username", Optional(_TEXT)))))),
    ("expected_version_id", Optional(Identifier())),
), _check_presence)


@dataclass(frozen=True)
class Sequence:
    """A u32 count, then the elements in the order in which they are sent. A repeated element is no error here."""

    element: Field

    def _check_count(self, count: int) -> None:
        """Refuse a count outside the bounds."""
        if count > ROWS_MAX:
            raise Refused("over_count_cap")
        if count < 1:
            raise Refused("under_count_minimum")

    def check(self, value: list[Any]) -> None:
        """Check the count and every element."""
        self._check_count(len(value))
        for element in value:
            self.element.check(element)

    def pack(self, value: list[Any]) -> bytes:
        """Return the count and the elements."""
        return len(value).to_bytes(4, "big") + b"".join(map(self.element.pack, value))

    def read(self, reader: Reader) -> list[Any]:
        """Read the count, refuse it when it is out of bounds, then read the elements."""
        count = int.from_bytes(reader.take(4), "big")
        self._check_count(count)
        return [self.element.read(reader) for _ in range(count)]


IMPORT_SET = Layout("import-set/v1", Struct((("rows", Sequence(ROW)),)))


def _seed_record(size: int) -> str:
    """Return the bytes of a seed record with a made-up seed of `size` bytes, a size that is refused included."""
    return SEED_RECORD.pack({
        "record_version": 1, "algorithm": 1, "digits": 6, "period": 30, "seed": made_up(0x41, size).hex(),
    }).hex()


def _host(host: str, port: int = 443) -> dict[str, Any]:
    """Return a host with its port."""
    return {"host": host, "port": port}


def _row(kind: int, name: str, **present: Any) -> dict[str, Any]:
    """Return a row in which every field that is not named is absent."""
    row = {field: None for field, _ in ROW.fields} | {"kind": kind, "name": name}
    if not present.keys() <= row.keys():
        raise ValueError("unknown field")
    return row | present


BARE_LOGIN = _row(LOGIN, "Example shop")
FULL_LOGIN = _row(
    LOGIN, "Example mail", export_item_id="item-0001", host=_host("mail.example"), username="made.up@example",
    password=b"made-up password".hex(), seed_record=_seed_record(20),
)
_KEY_PARTS = {
    "host": _host("api.example"), "api_key": b"made-up-api-key-0001".hex(),
    "header": {"name": "Authorization", "prefix": "Bearer "},
}
FULL_KEY = _row(API_KEY, "Example API", export_item_id="item-0002", **_KEY_PARTS)
KEY_WITHOUT_ID = _row(
    API_KEY, "Example API", **_KEY_PARTS, exported={"host": _host("console.example"), "username": "made.up@example"}
)
VERSION_ID = made_up(0xC0, 16).hex()
LONGEST_HOST = ".".join(["a" * 63, "b" * 63, "c" * 63, "d" * 61])


def _fingerprint_values(row: dict[str, Any]) -> dict[str, Any]:
    """Return the values that enter the fingerprint of a row with no export item id, its host in lower case."""
    source = row if row["kind"] == LOGIN else row["exported"]
    host = source["host"]
    # Only ASCII capitals are lowered. bytes.lower() changes nothing else.
    lowered = host and _host(host["host"].encode().lower().decode(), host["port"])
    return {"kind": row["kind"], "host": lowered, "username": source["username"]}


def _bytes(size: int) -> str:
    """Return a size in words."""
    return "1 byte" if size == 1 else f"{size} bytes"


def _shown(data: bytes) -> bytes | dict[str, Any]:
    """Return the bytes of a set, or their description where they are too long to list."""
    return data if len(data) <= 4096 else described(CHANGED, data)


def _add_sets(document: Document) -> None:
    """Add the sets of the record's lists, each with its digest."""
    def add(name: str, *rows: dict[str, Any], given: dict[str, Any] | None = None, **shown: Any) -> bytes:
        """Add one set, with what else the case is given, and return its digest."""
        values = {"rows": list(rows)}
        data = IMPORT_SET.build(values)
        if IMPORT_SET.read(data) != values:
            raise AssertionError(f"{name}: the bytes do not parse back")
        digest = sha256(data)
        document.record(name, inputs=values | (given or {}), bytes=data, **shown, digest=digest)
        return digest

    versioned = {"expected_version_id": VERSION_ID}
    add("a login and an API key with every field that their kinds allow", FULL_LOGIN | versioned, FULL_KEY | versioned)
    add("a login with no optional field and an API key with only its export item id absent",
        BARE_LOGIN, KEY_WITHOUT_ID | versioned)
    add("a login with no optional field and an API key with neither an export item id nor an expected version id",
        BARE_LOGIN, KEY_WITHOUT_ID)
    order = add("two rows", FULL_LOGIN, KEY_WITHOUT_ID)
    if order == add("the same two rows in the other order", KEY_WITHOUT_ID, FULL_LOGIN):
        raise AssertionError("the order of the rows does not change the digest")
    # The chunks are no part of the input, so a set sent in two chunks is the joined list.
    add("the same two rows sent in two chunks of one row", FULL_LOGIN, KEY_WITHOUT_ID,
        given={"rows_of_each_chunk": [1, 1]})
    for kind, row in (("login", FULL_LOGIN), ("API key", FULL_KEY)):
        add(f"{kind} with an expected version id", row | versioned)
        add(f"{kind} without an expected version id", row)
    add("API key without an export item id and with an expected version id", KEY_WITHOUT_ID | versioned)
    # A decomposed accent and a capital outside ASCII: neither is changed on the way into the set or the fingerprint.
    foreign = KEY_WITHOUT_ID | {
        "name": "Cafe\u0301 \u00c9", "exported": {"host": _host("console.example"), "username": "\u00c9ve@example"},
    }
    add("name and exported username with letters outside ASCII", foreign,
        fingerprint_values=_fingerprint_values(foreign))
    for name, exported in (
        ("a host that names a port", {"host": _host("console.example", 8443), "username": "made.up@example"}),
        ("a host that names no port", {"host": _host("console.example"), "username": "made.up@example"}),
        ("no host", {"host": None, "username": "made.up@example"}),
        ("a host and no username", {"host": _host("console.example"), "username": None}),
        ("neither a host nor a username", {"host": None, "username": None}),
    ):
        add(f"API key without an export item id, the file gives {name}", KEY_WITHOUT_ID | {"exported": exported})
    for host in (
        "a", LONGEST_HOST, "a_b.example", "_dmarc.example", "a_.example", "_.example", "1.example", "example.1a",
        "example.0xg", "0x1f.example", "xn--strae-oqa.de", "192.0.2.7", "255.255.255.255", "[1:0:0:2::3]",
        "[1::2:3:0:0:4]", "[2001:db8::7]", "[::]", "[::1]", "[::ffff:c000:207]",
    ):
        add(f"login with the host {host}", FULL_LOGIN | {"host": _host(host)})
    for port in (1, 65_535):
        add(f"port {port} of the host", _with(FULL_LOGIN, ("host", "port"), port))
        add(f"port {port} of the exported host", _with(KEY_WITHOUT_ID, ("exported", "host", "port"), port))
    # A password and an API key value are bytes and need not be UTF-8.
    add("login with a password that is not UTF-8", FULL_LOGIN | {"password": "ff00c328"})
    add("API key with a value that is not UTF-8", FULL_KEY | {"api_key": "ff00c32841424344"})
    add("login whose username is missing in the file", FULL_LOGIN | {"username": None},
        given={"username_in_the_file": None})
    add("login whose username is empty in the file", FULL_LOGIN | {"username": None},
        given={"username_in_the_file": ""})
    login = FULL_LOGIN | {"export_item_id": None, "host": _host("github.example")}
    add("login without an export item id, the file has GitHub.example as its host", login,
        given={"host_in_the_file": "GitHub.example"}, fingerprint_values=_fingerprint_values(login))
    # The host of an export is no stored host: every byte of ASCII is taken as it stands.
    loose = {"host": _host(" a/b\tc\0\x7f:8443"), "username": None}
    add("API key without an export item id, the file has a host with a space and control bytes",
        KEY_WITHOUT_ID | {"exported": loose})
    key = KEY_WITHOUT_ID | {"exported": {"host": _host("GitHub.example"), "username": "made.up@example"}}
    add("API key without an export item id, the file has GitHub.example as its host", key,
        fingerprint_values=_fingerprint_values(key))


def _with(row: dict[str, Any], path: tuple[str, ...], value: Any) -> dict[str, Any]:
    """Return the row with the value at the path replaced."""
    first, *rest = path
    return row | {first: _with(row[first], tuple(rest), value) if rest else value}


def _filled(field: str, size: int) -> str:
    """Return a text of `size` bytes, or for a byte field its hexadecimal form."""
    return ("78" if field in ("password", "api_key") else "x") * size


def _add_limits(document: Document) -> None:
    """Add each length at both ends of its range and one byte outside it. Long inputs are described, not listed."""
    for title, row, path, minimum, maximum in (
        ("export item id", FULL_LOGIN, ("export_item_id",), 1, CAP),
        ("name", FULL_LOGIN, ("name",), 1, CAP),
        ("username", FULL_LOGIN, ("username",), 1, CAP),
        ("password", FULL_LOGIN, ("password",), 1, CAP),
        ("API key value", FULL_KEY, ("api_key",), 8, CAP),
        ("header name", FULL_KEY, ("header", "name"), 1, 64),
        ("header prefix", FULL_KEY, ("header", "prefix"), 0, 32),
        ("exported username", KEY_WITHOUT_ID, ("exported", "username"), 1, CAP),
    ):
        def values(size: int) -> dict[str, Any]:
            """Return a set of one row whose field has `size` bytes."""
            return {"rows": [_with(row, path, _filled(path[0], size))]}

        for size in (minimum, maximum):
            data = IMPORT_SET.build(values(size))
            if IMPORT_SET.read(data) != values(size):
                raise AssertionError(f"{title}: the bytes do not parse back")
            document.record(
                f"{title} of {_bytes(size)}", inputs={"row": row, "changed": _filled_by(path, size)},
                bytes=_shown(data), digest=sha256(data),
            )
        for size, check in ((minimum - 1, "under_length_minimum"), (maximum + 1, "over_length_cap")):
            if size >= 0:
                _refuse_both(
                    document, f"{title} of {_bytes(size)}", check, values(size),
                    {"row": row, "changed": _filled_by(path, size)},
                )
    exported_host = ("exported", "host", "host")
    # One label of 253 bytes is no stored host, but the set takes it as the file gives it.
    for host, form in (("x", ""), (LONGEST_HOST, ""), ("x" * 253, " in one label")):
        values = {"rows": [_with(KEY_WITHOUT_ID, exported_host, host)]}
        document.vector(f"exported host of {_bytes(len(host))}{form}", IMPORT_SET, values,
                        digest=sha256(IMPORT_SET.build(values)))
    for host, form, check in (
        ("", "", "under_length_minimum"), (LONGEST_HOST + "d", "", "over_length_cap"),
        ("x" * 254, " in one label", "over_length_cap"),
    ):
        document.refuse_values(f"exported host of {_bytes(len(host))}{form}", check, IMPORT_SET,
                               {"rows": [_with(KEY_WITHOUT_ID, exported_host, host)]})
    text = "\u00e9" * (CAP // 2) + "x"
    _refuse_both(document, "name of 65,537 bytes in 32,769 characters", "over_length_cap",
                 {"rows": [FULL_LOGIN | {"name": text}]},
                 {"row": FULL_LOGIN, "changed": {"field": "name", "repeated_text": "\u00e9", "count": CAP // 2,
                                                 "then": "x"}})
    for size in (10, 64):
        values_of_record = {"rows": [FULL_LOGIN | {"seed_record": _seed_record(size)}]}
        document.vector(
            f"seed record of {size + 15} bytes", IMPORT_SET, values_of_record,
            digest=sha256(IMPORT_SET.build(values_of_record)),
        )
    for size, check in ((9, "under_length_minimum"), (65, "over_length_cap")):
        document.refuse_values(
            f"seed record of {size + 15} bytes", check, IMPORT_SET,
            {"rows": [FULL_LOGIN | {"seed_record": _seed_record(size)}]},
        )


def _filled_by(path: tuple[str, ...], size: int) -> dict[str, Any]:
    """Return the description of a field that holds one repeated byte."""
    return {"field": ".".join(path), "repeated_byte": "78", "count": size}


def _refuse_both(document: Document, name: str, check: str, values: dict[str, Any], shown: dict[str, Any]) -> None:
    """Add a set that the encoder and the decoder refuse, with the inputs that show it."""
    data = IMPORT_SET.pack(values)
    for side, action in (("values", lambda: IMPORT_SET.build(values)), ("bytes", lambda: IMPORT_SET.read(data))):
        document.refuse_call(f"{name}, as {side}", check, action, inputs=shown, bytes=_shown(data))


def _many(count: int) -> dict[str, Any]:
    """Return a set of short logins, each with an export item id of its own and so with its own fingerprint."""
    return {"rows": [
        _row(LOGIN, f"login {number}", export_item_id=f"item {number}") for number in range(1, count + 1)
    ]}


def _add_counts(document: Document) -> None:
    """Add the ends of the row count. The cap is the starting value of a limit that can change."""
    rule = {"rows": "logins with the name login 1 and the export item id item 1, then 2 and so on, and nothing else"}
    data = IMPORT_SET.build(_many(ROWS_MAX))
    if IMPORT_SET.read(data) != _many(ROWS_MAX):
        raise AssertionError("the largest set does not parse back")
    document.record(
        "2,000 rows, the starting value of the limit", inputs=rule | {"count": ROWS_MAX},
        bytes=described(CHANGED, data), digest=sha256(data),
    )
    document.refuse_values("0 rows", "under_count_minimum", IMPORT_SET, _many(0))
    _refuse_both(
        document, "2,001 rows while the limit is 2,000", "over_count_cap", _many(ROWS_MAX + 1),
        rule | {"count": ROWS_MAX + 1},
    )


def _add_refusals(document: Document) -> None:
    """Add the values and bytes that no set may hold."""
    def refuse(name: str, check: str, row: dict[str, Any]) -> None:
        """Add a set of one refused row."""
        document.refuse_values(name, check, IMPORT_SET, {"rows": [row]})

    for kind in (0, 2, 4, 8):
        refuse(f"kind {kind} with the fields of a login", "bad_enumeration", FULL_LOGIN | {"kind": kind})
        refuse(f"kind {kind} with the fields of an API key", "bad_enumeration", FULL_KEY | {"kind": kind})
    for title, row, path in (
        ("host", FULL_LOGIN, ("host", "port")), ("exported host", KEY_WITHOUT_ID, ("exported", "host", "port")),
    ):
        for port in (0, 65_536):
            refuse(f"port {port} of the {title}", "out_of_range", _with(row, path, port))
    for name, check, host in (
        ("host of 0 bytes", "under_length_minimum", ""),
        ("host of 254 bytes", "over_length_cap", LONGEST_HOST + "d"),
        ("host with a capital letter", "host_form", "Example.com"),
        ("host with a letter outside ASCII", "host_form", "ex\u00e4mple.com"),
        ("host with an empty label", "host_form", "a..example"),
        ("host with a period at its end", "host_form", "example.com."),
        ("host with a label that begins with a hyphen", "host_form", "-a.example"),
        ("host with a label that ends with a hyphen", "host_form", "a-.example"),
        ("host with a label of 64 bytes", "host_form", "a" * 64 + ".example"),
        ("host whose last label is a number", "host_form", "example.1"),
        ("host whose last label is a hexadecimal number", "host_form", "example.0x1f"),
        ("host whose last label is 0x", "host_form", "example.0x"),
        ("IPv6 host with a capital letter", "host_form", "[2001:DB8::7]"),
        ("IPv4 host with a number over 255", "host_form", "192.0.2.256"),
        ("IPv4 host with one number", "host_form", "192"),
        ("IPv4 host with three numbers", "host_form", "192.0.2"),
        ("IPv4 host with five numbers", "host_form", "192.0.2.7.1"),
        ("IPv4 host with a digit outside ASCII", "host_form", "192.0.2.\u0661"),
        ("IPv6 host with one zero group left out", "host_form", "[2001:db8::1:1:1:1:1]"),
        ("IPv6 host with an IPv4 part", "host_form", "[::ffff:192.0.2.7]"),
        ("IPv4 host with a leading zero", "host_form", "192.0.2.07"),
        ("IPv6 host with the second of two equal runs of zero groups left out", "host_form", "[1:0:0:2:3::4]"),
        ("IPv6 host with a zone", "host_form", "[fe80::1%en0]"),
        ("IPv6 host without brackets", "host_form", "2001:db8::7"),
        ("IPv6 host that is not in its shortest form", "host_form", "[2001:db8:0:0::7]"),
    ):
        refuse(name, check, _with(FULL_LOGIN, ("host", "host"), host))
    refuse("exported host with a letter outside ASCII", "host_form",
           _with(KEY_WITHOUT_ID, ("exported", "host", "host"), "ex\u00e4mple.com"))
    refuse("25 zero bytes as the seed record", "seed_record_form", FULL_LOGIN | {"seed_record": bytes(25).hex()})
    refuse("a seed record of version 2", "seed_record_form",
           FULL_LOGIN | {"seed_record": "02" + FULL_LOGIN["seed_record"][2:]})
    refuse("expected version id of zero bytes", "zero_identifier",
           FULL_LOGIN | {"expected_version_id": bytes(16).hex()})
    for field, donor in (("api_key", FULL_KEY), ("header", FULL_KEY), ("exported", KEY_WITHOUT_ID)):
        refuse(f"login with the field {field}", "row_presence", FULL_LOGIN | {field: donor[field]})
    for field in ("host", "api_key", "header"):
        refuse(f"API key without the field {field}", "row_presence", FULL_KEY | {field: None})
    for field in ("username", "password", "seed_record"):
        refuse(f"API key with the field {field}", "row_presence", FULL_KEY | {field: FULL_LOGIN[field]})
    refuse("API key with an export item id and the exported host and username", "row_presence",
           FULL_KEY | {"exported": KEY_WITHOUT_ID["exported"]})
    refuse("API key with neither", "row_presence", FULL_KEY | {"export_item_id": None})
    _add_byte_refusals(document)


def _add_byte_refusals(document: Document) -> None:
    """Add bytes that no encoder writes: presence bytes, invalid UTF-8 and a wrong end."""
    versioned = FULL_LOGIN | {"expected_version_id": VERSION_ID}
    for title, row, path in (
        ("export item id", versioned, ("export_item_id",)), ("host", versioned, ("host",)),
        ("username", versioned, ("username",)), ("password", versioned, ("password",)),
        ("seed record", versioned, ("seed_record",)), ("API key value", FULL_KEY, ("api_key",)),
        ("header", FULL_KEY, ("header",)), ("exported host and username", KEY_WITHOUT_ID, ("exported",)),
        ("exported host", KEY_WITHOUT_ID, ("exported", "host")),
        ("exported username", KEY_WITHOUT_ID, ("exported", "username")),
        ("expected version id", versioned, ("expected_version_id",)),
    ):
        present = IMPORT_SET.pack({"rows": [row]})
        absent = IMPORT_SET.pack({"rows": [_with(row, path, None)]})
        # The first byte that differs between the present and the absent form is the presence byte.
        at = next(index for index, pair in enumerate(zip(present, absent)) if pair[0] != pair[1])
        document.refuse_bytes(
            f"presence byte 0x02 of the {title}", "bad_presence_byte", IMPORT_SET,
            present[:at] + b"\2" + present[at + 1:],
        )
    for title, row, path in (
        ("export item id", FULL_LOGIN, ("export_item_id",)), ("name", FULL_LOGIN, ("name",)),
        ("host", FULL_LOGIN, ("host", "host")), ("username", FULL_LOGIN, ("username",)),
        ("header name", FULL_KEY, ("header", "name")), ("header prefix", FULL_KEY, ("header", "prefix")),
        ("exported host", KEY_WITHOUT_ID, ("exported", "host", "host")),
        ("exported username", KEY_WITHOUT_ID, ("exported", "username")),
    ):
        data = IMPORT_SET.build({"rows": [_with(row, path, "invalid")]})
        document.refuse_bytes(
            f"invalid UTF-8 in the {title}", "not_utf8", IMPORT_SET, data.replace(b"invalid", b"\xffnvalid")
        )
    good = IMPORT_SET.build({"rows": [BARE_LOGIN]})
    document.refuse_bytes("cut by one byte", "truncated", IMPORT_SET, good[:-1])
    document.refuse_bytes("one byte added", "trailing_bytes", IMPORT_SET, good + b"\0")
    document.refuse_bytes(
        "label with /v2", "wrong_label", IMPORT_SET, encoded_label("import-set/v2") + good[len(IMPORT_SET.label) + 1:]
    )


def documents() -> list[Document]:
    """Return the vector files of this module."""
    document = Document(
        "import-set-hash",
        ["ADR 0059, amendment of 2026-12-23 (the import set hash), with its note of 2026-12-30. It names the label"
         " import-set/v1",
         "ADR 0059, amendment of 2026-12-28 (website names are never converted), point 3",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30",
         "ADR 0059, amendment of 2026-12-28 (the host bytes of an import row), items 1 and 2",
         "ADR 0059, amendment of 2026-12-27 (an import replaces only what the owner ticks), items 3 and 5",
         "ADR 0045, amendment of 2026-12-22 (byte layout of the TOTP seed record), items 1 to 3"],
        {
            "under_count_minimum": "The set holds no row.",
            "row_presence": "The row holds a field that its kind does not allow, or lacks one that it needs.",
            "host_form": "The host is not in the stored form, or an exported host has a byte outside ASCII.",
            "seed_record_form": "The bytes are not a TOTP seed record.",
        },
        text_form=False,
    )
    _add_sets(document)
    _add_limits(document)
    _add_counts(document)
    _add_refusals(document)
    document.not_made(
        "the bytes of the import fingerprint", "No record gives them a layout. The values that enter it are listed."
    )
    document.not_made(
        "a final message whose digest differs in one byte commits nothing",
        "It is a test of the running core and has no bytes to compare.",
    )
    document.not_made(
        "two rows with one import fingerprint", "The core refuses them by its rows, not by the set hash."
    )
    return [document]
