"""The encoding rules of ADR 0016 (amendment of 2026-12-13), HKDF-SHA256 and the form of a vector file.

A layout is described once, as a label and named fields. The description gives two independent directions: `build`
checks the values and writes the bytes, `read` parses bytes strictly and checks the same values. A refusal vector is
proved on both sides where both sides can express it (rule 16).

Values use the types of JSON: an integer, a boolean, a text, None for an absent value, a list, an object, and
lower-case hexadecimal text for raw bytes.
"""

import hashlib
import hmac
import json
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any, Protocol

from plain_text import plain_text

U8_MAX = 2**8 - 1
U32_MAX = 2**32 - 1
U64_MAX = 2**64 - 1
HASH_SIZE = 32

# The closed set of checks that this module refuses with. A document adds the checks of its own layouts.
CHECKS = {
    "truncated": "The bytes end before the field does.",
    "trailing_bytes": "Bytes are left over after the last field.",
    "wrong_label": "The bytes do not begin with the encoded label.",
    "not_unsigned_integer": "The value is not an integer of 0 or more.",
    "over_width": "The value does not fit the width of its field.",
    "out_of_range": "The integer is outside the range of its field.",
    "bad_boolean": "The boolean byte is neither 0x00 nor 0x01.",
    "bad_enumeration": "The value is not in the table of its field.",
    "bad_presence_byte": "The presence byte is neither 0x00 nor 0x01.",
    "over_length_cap": "The length is over the cap of its field.",
    "under_length_minimum": "The length is under the minimum of its field.",
    "over_count_cap": "The count of elements is over the cap of the list.",
    "not_utf8": "The bytes of a text are not valid UTF-8.",
    "duplicate": "An element of the list is repeated.",
    "wrong_order": "The elements of the list are not in the recorded order.",
    "nonzero_padding": "A byte after the text of a constant-width field is not zero.",
    "zero_value": "A present value of a constant-width field is zero, which is the empty case.",
    "zero_identifier": "The identifier is 16 zero bytes, which the core never issues.",
}


class Refused(Exception):
    """A value or a byte string that a layout refuses. `check` names the check that refused it."""

    def __init__(self, check: str) -> None:
        super().__init__(check)
        self.check = check


class Reader:
    """A cursor over untrusted bytes that never reads past their end."""

    def __init__(self, data: bytes) -> None:
        self._data = data
        self._at = 0

    def take(self, size: int) -> bytes:
        """Return the next `size` bytes, or refuse when fewer are left."""
        if size > len(self._data) - self._at:
            raise Refused("truncated")
        start, self._at = self._at, self._at + size
        return self._data[start : self._at]

    def end(self) -> None:
        """Refuse when bytes are left over."""
        if self._at != len(self._data):
            raise Refused("trailing_bytes")


class Field(Protocol):
    """One field of a layout."""

    def check(self, value: Any) -> None:
        """Refuse a value that the field does not admit."""

    def pack(self, value: Any) -> bytes:
        """Return the bytes of a value without checking it, so that a refused value can be shown as bytes."""

    def read(self, reader: Reader) -> Any:
        """Read one value and refuse every form that `check` or the encoding rules refuse."""


def _check_unsigned(value: Any, maximum: int) -> None:
    """Refuse what is not an unsigned integer of at most `maximum`."""
    if type(value) is not int or value < 0:
        raise Refused("not_unsigned_integer")
    if value > maximum:
        raise Refused("over_width")


@dataclass(frozen=True)
class U64:
    """An unsigned integer of 8 bytes, big-endian (rules 5 and 6)."""

    minimum: int = 0
    maximum: int = U64_MAX

    def check(self, value: Any) -> None:
        """Refuse a value outside the width or the range."""
        _check_unsigned(value, U64_MAX)
        if not self.minimum <= value <= self.maximum:
            raise Refused("out_of_range")

    def pack(self, value: int) -> bytes:
        """Return the 8 bytes."""
        return value.to_bytes(8, "big")

    def read(self, reader: Reader) -> int:
        """Read 8 bytes."""
        value = int.from_bytes(reader.take(8), "big")
        self.check(value)
        return value


@dataclass(frozen=True)
class Enum:
    """A closed enumeration or a format version, 1 byte (rule 6)."""

    values: frozenset[int]

    def check(self, value: Any) -> None:
        """Refuse a value outside the table."""
        _check_unsigned(value, U8_MAX)
        if value not in self.values:
            raise Refused("bad_enumeration")

    def pack(self, value: int) -> bytes:
        """Return the byte."""
        return bytes([value])

    def read(self, reader: Reader) -> int:
        """Read 1 byte."""
        value = reader.take(1)[0]
        self.check(value)
        return value


@dataclass(frozen=True)
class Bool:
    """A boolean, 1 byte (rule 6)."""

    def check(self, value: Any) -> None:
        """Refuse what is not a boolean."""
        if type(value) is not bool:
            raise Refused("bad_boolean")

    def pack(self, value: int) -> bytes:
        """Return the byte."""
        return bytes([value])

    def read(self, reader: Reader) -> bool:
        """Read 1 byte, 0x00 or 0x01."""
        value = reader.take(1)[0]
        if value > 1:
            raise Refused("bad_boolean")
        return value == 1


@dataclass(frozen=True)
class Raw:
    """Raw bytes of a fixed width, with no prefix (rule 8): an identifier, a hash, a nonce."""

    size: int

    def check(self, value: str) -> None:
        """Refuse another width."""
        size = len(bytes.fromhex(value))
        if size != self.size:
            raise Refused("truncated" if size < self.size else "over_width")

    def pack(self, value: str) -> bytes:
        """Return the bytes."""
        return bytes.fromhex(value)

    def read(self, reader: Reader) -> str:
        """Read the bytes."""
        return reader.take(self.size).hex()


def check_identifier(value: str) -> None:
    """Refuse an identifier of 16 zero bytes (rule 8, note of 2026-12-30)."""
    if not any(bytes.fromhex(value)):
        raise Refused("zero_identifier")


@dataclass(frozen=True)
class Identifier(Raw):
    """A vault, item, version or place id: 16 raw bytes that are not all zero."""

    size: int = 16

    def check(self, value: str) -> None:
        """Refuse another width and the value that is never issued."""
        super().check(value)
        check_identifier(value)

    def read(self, reader: Reader) -> str:
        """Read the bytes and refuse the value that is never issued."""
        value = super().read(reader)
        check_identifier(value)
        return value


def _check_length(size: int, minimum: int, maximum: int) -> None:
    """Refuse a length outside its bounds."""
    if size > maximum:
        raise Refused("over_length_cap")
    if size < minimum:
        raise Refused("under_length_minimum")


def prefixed(data: bytes) -> bytes:
    """Return the bytes after their length as a u32 (rule 7)."""
    return len(data).to_bytes(4, "big") + data


@dataclass(frozen=True)
class Bytes:
    """A byte string of variable length after its u32 length (rules 7 and 8)."""

    minimum: int
    maximum: int

    def check(self, value: str) -> None:
        """Refuse a length outside the bounds."""
        _check_length(len(bytes.fromhex(value)), self.minimum, self.maximum)

    def pack(self, value: str) -> bytes:
        """Return the prefix and the bytes."""
        return prefixed(bytes.fromhex(value))

    def read(self, reader: Reader) -> str:
        """Read the prefix, refuse a length outside the bounds, then read the bytes."""
        size = int.from_bytes(reader.take(4), "big")
        _check_length(size, self.minimum, self.maximum)
        return reader.take(size).hex()


@dataclass(frozen=True)
class Text:
    """A text as its stored UTF-8 bytes after their u32 length (rules 7 and 11)."""

    minimum: int
    maximum: int
    rule: Callable[[str], None] = lambda text: None

    def check(self, value: str) -> None:
        """Refuse a length outside the bounds and what the rule of the field refuses."""
        _check_length(len(encode_utf8(value)), self.minimum, self.maximum)
        self.rule(value)

    def pack(self, value: str) -> bytes:
        """Return the prefix and the UTF-8 bytes."""
        return prefixed(encode_utf8(value))

    def read(self, reader: Reader) -> str:
        """Read the prefix and the text."""
        size = int.from_bytes(reader.take(4), "big")
        _check_length(size, self.minimum, self.maximum)
        value = decode_utf8(reader.take(size))
        self.rule(value)
        return value


def encode_utf8(text: str) -> bytes:
    """Return the UTF-8 bytes, or refuse a text that has none: one with a surrogate."""
    try:
        return text.encode()
    except UnicodeEncodeError:
        raise Refused("not_utf8") from None


def decode_utf8(data: bytes) -> str:
    """Return the text, or refuse bytes that are not valid UTF-8."""
    try:
        return data.decode()
    except UnicodeDecodeError:
        raise Refused("not_utf8") from None


@dataclass(frozen=True)
class PaddedText:
    """A text in a constant width: u32 length, UTF-8 bytes, zero bytes up to `width` (rule 17). Empty is length 0."""

    width: int
    maximum: int

    def check(self, value: str) -> None:
        """Refuse a text over the cap."""
        _check_length(len(encode_utf8(value)), 0, self.maximum)

    def pack(self, value: str) -> bytes:
        """Return exactly `width` bytes for every text that the width holds."""
        return prefixed(encode_utf8(value)).ljust(self.width, b"\0")

    def read(self, reader: Reader) -> str:
        """Read `width` bytes and refuse a byte other than zero after the text."""
        inner = Reader(reader.take(self.width))
        size = int.from_bytes(inner.take(4), "big")
        _check_length(size, 0, self.maximum)
        value = decode_utf8(inner.take(size))
        if any(inner.take(self.width - 4 - size)):
            raise Refused("nonzero_padding")
        return value


@dataclass(frozen=True)
class ZeroWhenEmpty:
    """A constant-shape field of `size` bytes whose empty case, None, is all zeros (rule 17)."""

    field: Field
    size: int

    def check(self, value: Any) -> None:
        """Refuse a present value that would be written as the empty case."""
        if value is not None:
            self.field.check(value)
            if not any(self.field.pack(value)):
                raise Refused("zero_value")

    def pack(self, value: Any) -> bytes:
        """Return zeros, or the bytes of the value."""
        return bytes(self.size) if value is None else self.field.pack(value)

    def read(self, reader: Reader) -> Any:
        """Read the constant width; all zeros is the empty case."""
        data = reader.take(self.size)
        return self.field.read(Reader(data)) if any(data) else None


@dataclass(frozen=True)
class Optional:
    """A presence byte, then the field when it is present (rule 9). None is the absent value."""

    field: Field

    def check(self, value: Any) -> None:
        """Check a present value."""
        if value is not None:
            self.field.check(value)

    def pack(self, value: Any) -> bytes:
        """Return 0x00, or 0x01 and the field."""
        return b"\0" if value is None else b"\1" + self.field.pack(value)

    def read(self, reader: Reader) -> Any:
        """Read the presence byte and the field after 0x01."""
        presence = reader.take(1)[0]
        if presence > 1:
            raise Refused("bad_presence_byte")
        return self.field.read(reader) if presence else None


@dataclass(frozen=True)
class List:
    """A u32 count, then the elements in ascending order of `key` (rule 10). A repeated key is refused."""

    element: Field
    maximum: int
    key: Callable[[Any], Any]

    def _check_count(self, count: int) -> None:
        """Refuse a count over the cap."""
        if count > self.maximum:
            raise Refused("over_count_cap")

    def _check_order(self, values: list[Any]) -> None:
        """Refuse a repeated key, then an order that does not ascend."""
        keys = [self.key(value) for value in values]
        if len(set(keys)) != len(keys):
            raise Refused("duplicate")
        if keys != sorted(keys):
            raise Refused("wrong_order")

    def check(self, value: list[Any]) -> None:
        """Check the count, every element and the order."""
        self._check_count(len(value))
        for element in value:
            self.element.check(element)
        self._check_order(value)

    def pack(self, value: list[Any]) -> bytes:
        """Return the count and the elements in the given order."""
        return len(value).to_bytes(4, "big") + b"".join(map(self.element.pack, value))

    def read(self, reader: Reader) -> list[Any]:
        """Read the count, refuse it when it is over the cap, then read the elements."""
        count = int.from_bytes(reader.take(4), "big")
        self._check_count(count)
        values = [self.element.read(reader) for _ in range(count)]
        self._check_order(values)
        return values


@dataclass(frozen=True)
class Struct:
    """Named fields one after the other (rule 4), with an optional rule over all of them together."""

    fields: tuple[tuple[str, Field], ...]
    rule: Callable[[dict[str, Any]], None] = lambda values: None

    def check(self, value: dict[str, Any]) -> None:
        """Check every field, then the common rule. The names must be exactly those of the layout."""
        if list(value) != [name for name, _ in self.fields]:
            raise ValueError(f"field names of the layout expected, got {list(value)}")
        for name, field in self.fields:
            field.check(value[name])
        self.rule(value)

    def pack(self, value: dict[str, Any]) -> bytes:
        """Return the fields in order."""
        return b"".join(field.pack(value[name]) for name, field in self.fields)

    def read(self, reader: Reader) -> dict[str, Any]:
        """Read the fields in order."""
        value = {name: field.read(reader) for name, field in self.fields}
        self.rule(value)
        return value


def encoded_label(label: str) -> bytes:
    """Return the encoded form of a label: its ASCII bytes and one 0x00 byte (rule 3)."""
    return label.encode("ascii") + b"\0"


@dataclass(frozen=True)
class Layout:
    """A whole byte string: an encoded label, or no label for a stored form, then the fields.

    `minimum` is the fewest bytes that a layout names as a check before any field is read. `shown` describes the fields
    in words in a file that has more than one layout.
    """

    label: str | None
    body: Struct
    minimum: int = 0
    shown: str = ""

    @property
    def _head(self) -> bytes:
        """The bytes before the first field."""
        return b"" if self.label is None else encoded_label(self.label)

    def pack(self, values: dict[str, Any]) -> bytes:
        """Return the bytes without checking the values."""
        return self._head + self.body.pack(values)

    def build(self, values: dict[str, Any]) -> bytes:
        """Return the bytes of checked values."""
        self.body.check(values)
        return self.pack(values)

    def read(self, data: bytes) -> dict[str, Any]:
        """Parse a whole byte string, with no byte left over."""
        if len(data) < self.minimum:
            raise Refused("truncated")
        reader = Reader(data)
        if self._head and reader.take(min(len(self._head), len(data))) != self._head:
            raise Refused("wrong_label")
        values = self.body.read(reader)
        reader.end()
        return values


def hmac_sha256(key: bytes, message: bytes) -> bytes:
    """Return HMAC-SHA256 (RFC 2104)."""
    return hmac.digest(key, message, "sha256")


def hkdf_extract(salt: bytes, ikm: bytes) -> bytes:
    """Return the pseudorandom key of HKDF-Extract (RFC 5869 section 2.2). An absent salt is 32 zero bytes."""
    return hmac_sha256(salt or bytes(HASH_SIZE), ikm)


def hkdf_expand(prk: bytes, info: bytes, length: int) -> bytes:
    """Return `length` bytes of HKDF-Expand (RFC 5869 section 2.3)."""
    if not 0 < length <= 255 * HASH_SIZE:
        raise ValueError("HKDF output length out of range")
    block, output = b"", b""
    for counter in range(1, -(-length // HASH_SIZE) + 1):
        block = hmac_sha256(prk, block + info + bytes([counter]))
        output += block
    return output[:length]


def hkdf_sha256(ikm: bytes, salt: bytes, info: bytes, length: int = HASH_SIZE) -> bytes:
    """Return HKDF-SHA256, Extract and then Expand (RFC 5869)."""
    return hkdf_expand(hkdf_extract(salt, ikm), info, length)


def sha256(data: bytes) -> bytes:
    """Return SHA-256."""
    return hashlib.sha256(data).digest()


def made_up(first: int, size: int) -> bytes:
    """Return a made-up value: bytes that count up from `first`, so that nobody takes it for a real key."""
    return bytes((first + step) % 256 for step in range(size))


def described(rule: str, data: bytes) -> dict[str, Any]:
    """Return the form in which a file shows bytes that are too long to list: how to make them, their size and hash."""
    return {"rule": rule, "size": len(data), "sha256": sha256(data).hex()}


def refusal_of(action: Callable[[], object]) -> str | None:
    """Return the check that refuses the action, or None when nothing refuses it."""
    try:
        action()
    except Refused as refused:
        return refused.check
    return None


class Document:
    """One vector file. Every vector and every refusal is proved when it is added."""

    NOTE = "Every value is made up for the test or copied from a published RFC. None is or was a real key or secret."

    def __init__(
        self, name: str, sources: list[str], checks: dict[str, str] | None = None, text_form: bool = True
    ) -> None:
        """Start the file `name`.json, made from the named sections, with the checks that only it uses."""
        self.name = name
        self._text_form = text_form
        self._sources = sources
        self._checks = CHECKS | (checks or {})
        self._vectors: list[dict[str, Any]] = []
        self._refusals: list[dict[str, Any]] = []
        self._not_made: list[dict[str, str]] = []

    def vector(self, name: str, layout: Layout, values: dict[str, Any], **outputs: Any) -> bytes:
        """Add the bytes of the values, prove that they parse back to the same values, and return them."""
        data = layout.build(values)
        if layout.read(data) != values:
            raise AssertionError(f"{self.name}: {name}: the bytes do not parse back")
        self.record(name, **self._layout(layout), inputs=values, bytes=data, **outputs)
        return data

    def record(self, name: str, **parts: Any) -> None:
        """Add a vector whose parts the caller has computed. Bytes are written in hexadecimal."""
        self._vectors.append(self._entry(self._vectors, name, parts))

    def refuse_values(self, name: str, check: str, layout: Layout, values: dict[str, Any]) -> None:
        """Add values that the encoder refuses, with the bytes that the decoder refuses by the same check."""
        self._prove(name, check, lambda: layout.build(values))
        self.refuse_bytes(name, check, layout, layout.pack(values), inputs=values)

    def refuse_bytes(self, name: str, check: str, layout: Layout, data: bytes, **shown: Any) -> None:
        """Add bytes that the decoder refuses."""
        self.refuse_call(name, check, lambda: layout.read(data), **self._layout(layout), **shown, bytes=data)

    def refuse_encoding(self, name: str, check: str, layout: Layout, values: dict[str, Any]) -> None:
        """Add values that only the encoder refuses, or refuses by another check than the decoder."""
        self.refuse_call(name, check, lambda: layout.build(values), **self._layout(layout), inputs=values)

    def refuse_call(self, name: str, check: str, action: Callable[[], object], **shown: Any) -> None:
        """Add a refusal of any other function, with the inputs that show it."""
        self._prove(name, check, action)
        self._refusals.append(self._entry(self._refusals, name, shown | {"refused_by": check}))

    def not_made(self, name: str, reason: str) -> None:
        """Name a vector that a record lists and that this program cannot make."""
        self._not_made.append({"name": name, "reason": reason})

    def files(self) -> dict[str, bytes]:
        """Return the content of the JSON file and, where there is one, of its plain text form by file name."""
        made = {f"{self.name}.json": self.text().encode()}
        if self._text_form:
            made[f"{self.name}.txt"] = plain_text(self.name, self._vectors + self._refusals).encode()
        return made

    def text(self) -> str:
        """Return the whole file as JSON text."""
        used = {entry["refused_by"] for entry in self._refusals}
        content = {
            "note": self.NOTE,
            "sources": self._sources,
            "vectors": self._vectors,
            "refusals": self._refusals,
            "checks": {check: text for check, text in self._checks.items() if check in used},
            "not_made": self._not_made,
        }
        return json.dumps(content, indent=1) + "\n"

    @staticmethod
    def _layout(layout: Layout) -> dict[str, str]:
        """Return the words that describe a layout, if it has them."""
        return {"layout": layout.shown} if layout.shown else {}

    def _prove(self, name: str, check: str, action: Callable[[], object]) -> None:
        """Fail unless exactly the named check refuses the action."""
        if check not in self._checks:
            raise AssertionError(f"{self.name}: {name}: unknown check {check}")
        got = refusal_of(action)
        if got != check:
            raise AssertionError(f"{self.name}: {name}: expected {check}, got {got}")

    def _entry(self, entries: list[dict[str, Any]], name: str, parts: dict[str, Any]) -> dict[str, Any]:
        """Return an entry with a name that is new in its list and with bytes as hexadecimal text."""
        if any(entry["name"] == name for entry in entries):
            raise AssertionError(f"{self.name}: {name}: name used twice")
        return {"name": name} | {
            key: value.hex() if isinstance(value, bytes) else value for key, value in parts.items()
        }
