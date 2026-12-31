"""The TOTP seed record, the base32 text, the `otpauth` address and the codes (ADR 0045, amendments of 2026-12-22)."""

import base64
import hmac
import re

from codec import (
    U64, U64_MAX, Bytes, Document, Enum, Layout, Reader, Refused, Struct, decode_utf8, described, encode_utf8,
    made_up, prefixed, refusal_of,
)

HASHES = {1: "sha1", 2: "sha256", 3: "sha512"}
ALGORITHM_NAMES = {b"sha1": 1, b"sha256": 2, b"sha512": 3}
DIGIT_COUNTS = frozenset({6, 7, 8})
PERIODS = frozenset({30, 60})
SEED_MIN = 10
SEED_MAX = 64
RECORD_HEAD = 15

BASE32_CAP = 256
ADDRESS_CAP = 4096
LISTED_MAX = 1024
_BASE32_VALUES = {symbol: value for value, symbol in enumerate(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567")}
# A final group of 1, 3 or 6 symbols holds no whole number of bytes (RFC 4648 section 6).
_IMPOSSIBLE_GROUPS = frozenset({1, 3, 6})
_PERCENT = re.compile(rb"%([0-9A-Fa-f]{2})?")


def _check_period(record: dict[str, object]) -> None:
    """Refuse a period outside the accepted set."""
    if record["period"] not in PERIODS:
        raise Refused("period")


SEED_RECORD = Layout(
    None,
    Struct(
        (
            ("record_version", Enum(frozenset({1}))),
            ("algorithm", Enum(frozenset(HASHES))),
            ("digits", Enum(DIGIT_COUNTS)),
            ("period", U64()),
            ("seed", Bytes(SEED_MIN, SEED_MAX)),
        ),
        _check_period,
    ),
    minimum=RECORD_HEAD,
)


class SeedRecord(Bytes):
    """A byte string that holds a whole TOTP seed record."""

    def check(self, value: str) -> None:
        """Refuse a length outside the bounds and bytes that are no seed record."""
        super().check(value)
        if refusal_of(lambda: SEED_RECORD.read(bytes.fromhex(value))):
            raise Refused("seed_record_form")

    def read(self, reader: Reader) -> str:
        """Read the prefix and the record."""
        value = super().read(reader)
        self.check(value)
        return value


def hotp(algorithm: int, seed: bytes, counter: int, digits: int) -> str:
    """Return the HOTP value of RFC 4226 section 5.3, with the offset from the last byte of the HMAC output."""
    output = hmac.digest(seed, counter.to_bytes(8, "big"), HASHES[algorithm])
    offset = output[-1] & 0x0F
    truncated = int.from_bytes(output[offset : offset + 4], "big") & 0x7FFFFFFF
    return str(truncated % 10**digits).zfill(digits)


def totp(algorithm: int, seed: bytes, period: int, digits: int, time: int) -> str:
    """Return the TOTP value of RFC 6238 section 4 with T0 = 0."""
    return hotp(algorithm, seed, time // period, digits)


def decode_base32(text: bytes) -> bytes:
    """Return the seed of a base32 text by item 6 of the seed record amendment."""
    if len(text) > BASE32_CAP:
        raise Refused("base32_length")
    padded = text.replace(b" ", b"").upper()
    symbols = padded.rstrip(b"=")
    if any(symbol not in _BASE32_VALUES for symbol in symbols):
        raise Refused("base32_character")
    if len(symbols) % 8 in _IMPOSSIBLE_GROUPS:
        raise Refused("base32_group")
    if len(padded) - len(symbols) not in (0, -len(symbols) % 8):
        raise Refused("base32_padding")
    number = 0
    for symbol in symbols:
        number = number << 5 | _BASE32_VALUES[symbol]
    size, unused = divmod(len(symbols) * 5, 8)
    if number & (1 << unused) - 1:
        raise Refused("base32_unused_bits")
    if not SEED_MIN <= size <= SEED_MAX:
        raise Refused("seed_length")
    return (number >> unused).to_bytes(size, "big")


def _percent_decode(text: bytes) -> bytes:
    """Decode percent-encoding exactly once and refuse an incomplete one or a result that is not UTF-8."""

    def replace(match: re.Match[bytes]) -> bytes:
        """Return the byte of one percent sign with its two digits."""
        if match[1] is None:
            raise Refused("percent_encoding")
        return bytes.fromhex(match[1].decode())

    decoded = _PERCENT.sub(replace, text)
    decode_utf8(decoded)
    return decoded


def _parameters(query: bytes) -> dict[bytes, bytes]:
    """Return the decoded parameters by lower-case name and refuse a name that is present twice."""
    parameters: dict[bytes, bytes] = {}
    for piece in filter(None, query.split(b"&")):
        raw_name, _, raw_value = piece.partition(b"=")
        name, value = _percent_decode(raw_name).lower(), _percent_decode(raw_value)
        if name in parameters:
            raise Refused("repeated_name")
        parameters[name] = value
    return parameters


def _choice(value: bytes, choices: dict[bytes, int], check: str) -> int:
    """Return the number of a parameter value from its closed table."""
    if value not in choices:
        raise Refused(check)
    return choices[value]


def read_address(address: str) -> dict[str, object]:
    """Return the values of the seed record from an `otpauth` address, by the note of 2026-12-27."""
    data = encode_utf8(address)
    if len(data) > ADDRESS_CAP:
        raise Refused("address_length")
    if b"#" in data:
        raise Refused("fragment")
    path, _, query = data.partition(b"?")
    if not path.lower().startswith(b"otpauth://totp/"):
        raise Refused("address_form")
    if not query:
        raise Refused("no_parameters")
    parameters = _parameters(query)
    if b"secret" not in parameters:
        raise Refused("no_secret")
    return {
        "record_version": 1,
        "algorithm": _choice(parameters.get(b"algorithm", b"SHA1").lower(), ALGORITHM_NAMES, "algorithm"),
        "digits": _choice(parameters.get(b"digits", b"6"), {b"6": 6, b"7": 7, b"8": 8}, "digits"),
        "period": _choice(parameters.get(b"period", b"30"), {b"30": 30, b"60": 60}, "period"),
        "seed": decode_base32(parameters[b"secret"]).hex(),
    }


def _record_values(algorithm: int = 1, digits: int = 6, period: int = 30, seed: bytes = made_up(0x41, 20)) -> dict:
    """Return the values of a made-up seed record."""
    return {"record_version": 1, "algorithm": algorithm, "digits": digits, "period": period, "seed": seed.hex()}


def _seed_record() -> Document:
    """Return the vectors of the stored seed record."""
    document = Document(
        "totp-seed-record",
        ["ADR 0045, amendment of 2026-12-22 (byte layout of the TOTP seed record), items 1 to 3"],
        {"period": "The period is neither 30 nor 60 seconds."},
    )
    for name, values in (
        ("HMAC-SHA-1, 6 digits, 30 seconds", _record_values()),
        ("HMAC-SHA-256", _record_values(algorithm=2)),
        ("HMAC-SHA-512", _record_values(algorithm=3)),
        ("7 digits", _record_values(digits=7)),
        ("8 digits", _record_values(digits=8)),
        ("60 seconds", _record_values(period=60)),
        ("a seed of 10 bytes", _record_values(seed=made_up(0x41, SEED_MIN))),
        ("a seed of 64 bytes", _record_values(seed=made_up(0x41, SEED_MAX))),
    ):
        data = document.vector(name, SEED_RECORD, values)
        if len(data) != RECORD_HEAD + len(values["seed"]) // 2:
            raise AssertionError("the seed record has another size than the record states")
    for name, check, values in (
        ("record version 0", "bad_enumeration", _record_values() | {"record_version": 0}),
        ("record version 2", "bad_enumeration", _record_values() | {"record_version": 2}),
        ("algorithm 0", "bad_enumeration", _record_values(algorithm=0)),
        ("algorithm 4", "bad_enumeration", _record_values(algorithm=4)),
        ("5 digits", "bad_enumeration", _record_values(digits=5)),
        ("9 digits", "bad_enumeration", _record_values(digits=9)),
        ("period 0", "period", _record_values(period=0)),
        ("period 31", "period", _record_values(period=31)),
        ("period 2^64 - 1", "period", _record_values(period=U64_MAX)),
        ("a seed of 9 bytes", "under_length_minimum", _record_values(seed=made_up(0x41, SEED_MIN - 1))),
        ("a seed of 65 bytes", "over_length_cap", _record_values(seed=made_up(0x41, SEED_MAX + 1))),
    ):
        document.refuse_values(name, check, SEED_RECORD, values)
    good = SEED_RECORD.build(_record_values())
    seed = made_up(0x41, 20)
    fixed = good[: RECORD_HEAD - 4]
    for name, check, data in (
        ("a length one more than the bytes present", "truncated", fixed + (21).to_bytes(4, "big") + seed),
        ("a length one less than the bytes present", "trailing_bytes", fixed + (19).to_bytes(4, "big") + seed),
        ("an empty input", "truncated", b""),
        ("a record of 14 bytes", "truncated", good[: RECORD_HEAD - 1]),
        ("14 bytes with record version 2, too short before any field is read", "truncated", b"\2" + good[1:14]),
        ("a seed length over the cap with no seed byte after it", "over_length_cap", fixed + prefixed(bytes(65))[:4]),
    ):
        document.refuse_bytes(name, check, SEED_RECORD, data)
    return document


def _base32() -> Document:
    """Return the vectors of the base32 text of a seed."""
    document = Document(
        "totp-base32",
        ["ADR 0045, amendment of 2026-12-22 (byte layout of the TOTP seed record), item 6", "RFC 4648, section 6"],
        {
            "base32_length": "The text is longer than 256 bytes.",
            "base32_character": "A character is outside the base32 alphabet.",
            "base32_padding": "The padding is neither absent nor exactly that of RFC 4648.",
            "base32_group": "The final group has 1, 3 or 6 symbols.",
            "base32_unused_bits": "The unused bits of the final group are not all zero.",
            "seed_length": "The seed is shorter than 10 or longer than 64 bytes.",
        },
    )
    seed = made_up(0x41, 11)
    plain = _symbols(seed)
    spaced = " ".join(plain[at : at + 4] for at in range(0, len(plain), 4))
    greatest = made_up(0x41, SEED_MAX)
    for name, text, result in (
        ("plain form, 18 symbols", plain, seed),
        ("lower case", plain.lower(), seed),
        ("mixed case", plain[:9].lower() + plain[9:], seed),
        ("spaces between groups", spaced, seed),
        ("spaces at both ends", f"  {plain} ", seed),
        ("exact padding", plain + "=" * 6, seed),
        ("exact padding with spaces in it", plain + " ===" * 2, seed),
        ("16 symbols", _symbols(made_up(0x41, SEED_MIN)), made_up(0x41, SEED_MIN)),
        ("103 symbols", _symbols(greatest), greatest),
        ("256 bytes, 103 symbols and 153 spaces", _symbols(greatest) + " " * 153, greatest),
    ):
        if decode_base32(text.encode()) != result:
            raise AssertionError(f"{name}: the text decodes to another seed")
        document.record(name, inputs={"text": text}, bytes=text.encode(), output=result)
    for name, check, text in (
        ("a hyphen", "base32_character", plain[:4] + "-" + plain[4:]),
        ("a tab", "base32_character", plain[:4] + "\t" + plain[4:]),
        ("a line feed at the end", "base32_character", plain + "\n"),
        ("the digit 0", "base32_character", "0" + plain[1:]),
        ("the digit 1", "base32_character", "1" + plain[1:]),
        ("the digit 8", "base32_character", "8" + plain[1:]),
        ("a letter outside ASCII", "base32_character", "\u00c4" + plain[1:]),
        ("the dotless i, whose upper case is I", "base32_character", "\u0131" + plain[1:]),
        ("a no-break space", "base32_character", plain[:4] + "\u00a0" + plain[4:]),
        ("padding too short", "base32_padding", plain + "=" * 5),
        ("padding too long", "base32_padding", plain + "=" * 7),
        ("padding where none belongs", "base32_padding", _symbols(made_up(0x41, SEED_MIN)) + "=" * 8),
        ("padding in the middle", "base32_character", plain[:8] + "=" + plain[8:]),
        ("a final group of 1 symbol", "base32_group", "A" * 17),
        ("a final group of 3 symbols", "base32_group", "A" * 19),
        ("a final group of 6 symbols", "base32_group", "A" * 22),
        ("an unused bit that is not zero", "base32_unused_bits", "A" * 17 + "B"),
        ("a result of 9 bytes", "seed_length", _symbols(made_up(0x41, SEED_MIN - 1))),
        ("a result of 65 bytes", "seed_length", _symbols(made_up(0x41, SEED_MAX + 1))),
        ("an empty text", "seed_length", ""),
        ("spaces only", "seed_length", " " * 16),
        ("257 bytes, 103 symbols and 154 spaces", "base32_length", _symbols(greatest) + " " * 154),
        ("257 bytes in 256 characters", "base32_length", _symbols(greatest) + " " * 152 + "\u00e9"),
    ):
        document.refuse_call(
            name, check, lambda: decode_base32(text.encode()), inputs={"text": text}, bytes=text.encode()
        )
    return document


def _symbols(seed: bytes) -> str:
    """Return the base32 text of a seed without padding."""
    return base64.b32encode(seed).decode().rstrip("=")


def _shown(address: str) -> bytes | dict[str, object]:
    """Return the bytes of an address, or for a long one, whose text stands beside them, their size and hash."""
    data = address.encode()
    return data if len(data) <= LISTED_MAX else described("The UTF-8 bytes of the address.", data)


def _address() -> Document:
    """Return the vectors of the `otpauth` address."""
    document = Document(
        "totp-otpauth",
        ["ADR 0045, amendment of 2026-12-22 (byte layout of the TOTP seed record), item 6 with its note of 2026-12-27"],
        {
            "address_length": "The address is longer than 4,096 bytes.",
            "address_form": "The address does not begin with otpauth://totp/.",
            "fragment": "The address holds a #.",
            "no_parameters": "The address has no parameters.",
            "percent_encoding": "A percent sign is not followed by two hexadecimal digits.",
            "repeated_name": "A parameter name is present twice.",
            "no_secret": "The parameter secret is missing.",
            "algorithm": "The algorithm is not SHA1, SHA256 or SHA512.",
            "digits": "The digit count is not 6, 7 or 8.",
            "period": "The period is not 30 or 60.",
            "base32_length": "The secret is longer than 256 bytes after percent-decoding.",
            "base32_character": "A character of the secret is outside the base32 alphabet.",
        },
    )
    head = "otpauth://totp/Example:made-up@example.com?"
    secret = "secret=" + _symbols(made_up(0x41, 20))
    good = head + secret
    greatest = _symbols(made_up(0x41, SEED_MAX))
    filler = "&note="
    full = good + filler + "x" * (ADDRESS_CAP - len(good) - len(filler))
    for name, address in (
        ("Digits=8", good + "&Digits=8"),
        ("every parameter", good + "&algorithm=SHA512&digits=7&period=60&issuer=Example"),
        ("capitals in the scheme and the type, and sha1", "OTPAUTH://ToTp/x?" + secret + "&algorithm=sha1"),
        ("a trailing &", good + "&"),
        ("two & in a row", head + "&&" + secret),
        ("a piece without = and an unknown name", good + "&flag&issuer=Example"),
        ("an empty label", "otpauth://totp/?" + secret),
        ("no algorithm, digits and period", good),
        ("a second ? in a value", good + "&note=a?b"),
        ("a second = in a value", good + "&note=a=b"),
        ("an address of 4,096 bytes", full),
        ("103 symbols and 153 spaces as %20", head + "secret=" + greatest + "%20" * 153),
        ("exact padding as %3D", head + "secret=" + _symbols(made_up(0x41, 11)) + "%3D" * 6),
        ("%26 in the value of an unknown name", good + "&issuer=A%26digits=8"),
        ("a name in percent-encoding", head + "%73ecret=" + _symbols(made_up(0x41, 20))),
        ("a label that is no valid percent-encoding", "otpauth://totp/100%?" + secret),
    ):
        document.vector(name, SEED_RECORD, read_address(address), address=address, address_bytes=_shown(address))
    for name, check, address in (
        ("secret and Secret", "repeated_name", good + "&S" + secret[1:]),
        ("secret and %73ecret", "repeated_name", good + "&%73" + secret[1:]),
        ("secret twice", "repeated_name", good + "&" + secret),
        ("algorithm twice", "repeated_name", good + "&algorithm=SHA1&algorithm=SHA1"),
        ("digits twice", "repeated_name", good + "&digits=6&digits=6"),
        ("period twice", "repeated_name", good + "&period=30&period=30"),
        ("an unknown name twice", "repeated_name", good + "&issuer=A&issuer=A"),
        ("an unknown name twice in another letter case", "repeated_name", good + "&issuer=A&Issuer=B"),
        ("a + in the secret", "base32_character", good + "+"),
        ("an address of 4,097 bytes", "address_length", full + "x"),
        ("an address of 4,097 bytes in 4,096 characters", "address_length", full[:-1] + "\u00e9"),
        ("another scheme", "address_form", "https://totp/x?" + secret),
        ("hotp", "address_form", "otpauth://hotp/x?" + secret + "&counter=1"),
        ("another type", "address_form", "otpauth://totpx/x?" + secret),
        ("no slash after totp", "address_form", "otpauth://totp?" + secret),
        ("a fragment", "fragment", good + "&note=a#x"),
        ("a # in the label", "fragment", "otpauth://totp/a#b?" + secret),
        ("no ?", "no_parameters", "otpauth://totp/x"),
        ("nothing after ?", "no_parameters", "otpauth://totp/x?"),
        ("no secret", "no_secret", head + "digits=6"),
        ("an unknown algorithm", "algorithm", good + "&algorithm=MD5"),
        ("an empty algorithm", "algorithm", good + "&algorithm="),
        ("digits of 5", "digits", good + "&digits=5"),
        ("digits of 06", "digits", good + "&digits=06"),
        ("empty digits", "digits", good + "&digits="),
        ("digits without =", "digits", good + "&digits"),
        ("period of 29", "period", good + "&period=29"),
        ("period of 030", "period", good + "&period=030"),
        ("empty period", "period", good + "&period="),
        ("a percent sign with one digit", "percent_encoding", good + "&note=%4"),
        ("a percent sign with one digit and another character", "percent_encoding", good + "&note=%4g"),
        ("a percent sign with no digit", "percent_encoding", good + "&note=%"),
        ("a value that is not valid UTF-8", "not_utf8", good + "&note=%C3%28"),
        ("%2541 in place of a symbol", "base32_character", head + "secret=%2541" + _symbols(made_up(0x41, 20))[1:]),
        ("103 symbols and 154 spaces", "base32_length", head + "secret=" + greatest + "%20" * 154),
    ):
        document.refuse_call(
            name, check, lambda: read_address(address), inputs={"address": address}, bytes=_shown(address)
        )
    document.refuse_call(
        "a surrogate, which has no UTF-8 bytes", "not_utf8", lambda: read_address("\ud800"),
        inputs={"code_point": "U+D800"},
    )
    return document


RFC_SEED = b"12345678901234567890"

# RFC 4226 appendix D: the HOTP values of the counters 0 to 9.
RFC_4226_VALUES = (
    "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583", "399871", "520489",
)

# RFC 6238 appendix B: the time, then the values for SHA1, SHA256 and SHA512.
RFC_6238_VALUES = (
    (59, "94287082", "46119246", "90693936"),
    (1111111109, "07081804", "68084774", "25091201"),
    (1111111111, "14050471", "67062674", "99943326"),
    (1234567890, "89005924", "91819424", "93441116"),
    (2000000000, "69279037", "90698825", "38618901"),
    (20000000000, "65353130", "77737706", "47863826"),
)

# RFC 2202 section 3: key, data, HMAC-SHA-1.
RFC_2202_CASES = (
    (b"\x0b" * 20, b"Hi There", "b617318655057264e28bc0b6fb378c8ef146be00"),
    (b"Jefe", b"what do ya want for nothing?", "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"),
    (b"\xaa" * 20, b"\xdd" * 50, "125d7342b9ac11cd91a39af48aa17b4f63f175d3"),
    (bytes(range(1, 26)), b"\xcd" * 50, "4c9007f4026250c6bc8414f9bf50c86c2d7235da"),
    (b"\x0c" * 20, b"Test With Truncation", "4c1a03424b55e07fe7f27be1d58bb9324a9a5a04"),
    (
        b"\xaa" * 80, b"Test Using Larger Than Block-Size Key - Hash Key First",
        "aa4ae5e15272d00e95705637ce8a3b55ed402112",
    ),
    (
        b"\xaa" * 80, b"Test Using Larger Than Block-Size Key and Larger Than One Block-Size Data",
        "e8e99d0f45237d786d6bbaa7965c7808bbff1a91",
    ),
)


def _published_codes(document: Document) -> None:
    """Add the values of the three RFCs after comparing this program with them."""
    for number, (key, data, output) in enumerate(RFC_2202_CASES, 1):
        if hmac.digest(key, data, "sha1").hex() != output:
            raise AssertionError(f"RFC 2202, HMAC-SHA-1 case {number}: another value")
        document.record(f"RFC 2202, HMAC-SHA-1 case {number}", key=key, bytes=data, output=output)
    for counter, value in enumerate(RFC_4226_VALUES):
        if hotp(1, RFC_SEED, counter, 6) != value:
            raise AssertionError(f"RFC 4226, counter {counter}: another value")
        document.record(
            f"RFC 4226 appendix D, counter {counter}", key=RFC_SEED, bytes=counter.to_bytes(8, "big"), code=value
        )
    for time, *values in RFC_6238_VALUES:
        for algorithm, value in enumerate(values, 1):
            # The published values match the seed repeated to the length of the hash, not the 20 bytes of the text.
            size = hmac.new(b"", digestmod=HASHES[algorithm]).digest_size
            seed = (RFC_SEED * 4)[:size]
            name = f"RFC 6238 appendix B, time {time}, {HASHES[algorithm]}"
            _add_code(document, name, _record_values(algorithm, 8, 30, seed), time, value)


def _add_code(document: Document, name: str, values: dict, time: int, expected: str | None = None) -> None:
    """Add the code of a seed record at a time, with the HMAC message, and compare it with a published one."""
    seed = bytes.fromhex(values["seed"])
    code = totp(values["algorithm"], seed, values["period"], values["digits"], time)
    if expected not in (None, code):
        raise AssertionError(f"{name}: another value")
    inputs = {key: value for key, value in values.items() if key != "record_version"} | {"time": time}
    document.record(name, inputs=inputs, bytes=(time // values["period"]).to_bytes(8, "big"), code=code)


def _codes() -> Document:
    """Return the published values and further codes of this program."""
    document = Document(
        "totp-codes",
        [
            "ADR 0045, amendment of 2026-12-22 (TOTP for 0.1), items 2, 4 and 9, and its corrections of the same date",
            "ADR 0045, amendment of 2026-12-22 (byte layout of the TOTP seed record), item 5",
            "ADR 0045, amendment of 2026-12-30 (the clock range of a TOTP code)",
            "RFC 2202 section 3, RFC 4226 appendix D and RFC 6238 appendix B. The values of RFC 6238 for SHA-256 and"
            " SHA-512 use the seed repeated to 32 and 64 bytes (erratum 2866), not the 20 bytes that its text names.",
            "Implementation of the other codes: this program, over hmac and hashlib of CPython, first run with 3.14.4.",
        ],
    )
    _published_codes(document)
    for algorithm, hash_name in HASHES.items():
        for digits in sorted(DIGIT_COUNTS):
            for period in sorted(PERIODS):
                name = f"{hash_name}, {digits} digits, {period} seconds"
                _add_code(document, name, _record_values(algorithm, digits, period), 1_798_588_825)
        for size in (SEED_MIN, SEED_MAX):
            name = f"{hash_name}, a seed of {size} bytes"
            _add_code(document, name, _record_values(algorithm, seed=made_up(0x41, size)), 1_798_588_825)
    for period, times in ((30, (29, 30, 59, 60)), (60, (59, 60))):
        for time in times:
            _add_code(document, f"step boundary, {period} seconds, time {time}", _record_values(period=period), time)
    for name, time in (("after 2038", 2**31), ("a counter over 32 bits", 30 * 2**32)):
        _add_code(document, name, _record_values(), time)
    for name, time in (("the first second of the clock", 0), ("the last second of the clock, 2^64 - 1", U64_MAX)):
        for period in sorted(PERIODS):
            _add_code(document, f"{name}, {period} seconds", _record_values(period=period), time)
    document.not_made(
        "clock_error for a reading one second before 1970 and for a reading that failed",
        "They are tests of the core with a test clock, not vectors (ADR 0045, amendment of 2026-12-30).",
    )
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_seed_record(), _base32(), _address(), _codes()]
