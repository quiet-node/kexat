"""The recovery key form and the key schedule of release 0.1 (ADR 0016, amendments of 2026-12-22 and 2026-12-24)."""

from codec import (
    HASH_SIZE, Document, Refused, check_identifier, encode_utf8, encoded_label, hkdf_sha256, made_up,
)

ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
SYMBOL_COUNT = 26
SYMBOL_BITS = 5
RK_SIZE = 17
MK_SIZE = 32
VAULT_ID_SIZE = 16
TYPED_CAP = 64

# Both letter cases of ASCII only: str.upper would also turn some other characters into symbols.
_SYMBOL_VALUES = {symbol: value for value, symbol in enumerate(ALPHABET)} | {"O": 0, "I": 1, "L": 1}
_SYMBOL_VALUES |= {symbol.lower(): value for symbol, value in _SYMBOL_VALUES.items()}

RECOVERY_SALT = encoded_label("recovery-salt/v1")

# The output name, the label in the info, and whether the key comes from RK or from MK (Decision 2).
SCHEDULE = (
    ("backup_identity_seed", "backup-age-identity/v1", "RK"),
    ("k_auth", "backup-auth/v1", "RK"),
    ("k_bk", "backup-kval-wrap/v1", "RK"),
    ("k_db", "sqlcipher-key/v1", "MK"),
    ("k_val", "item-payload/v1", "MK"),
    ("k_anchor", "anchor-mac/v1", "MK"),
)


def decode_recovery_key(typed: str) -> bytes:
    """Return RK as 17 bytes, big-endian, from its typed form, by the five steps of the amendment of 2026-12-24."""
    if len(encode_utf8(typed)) > TYPED_CAP:
        raise Refused("typed_length")
    symbols = typed.replace("-", "")
    if any(symbol not in _SYMBOL_VALUES for symbol in symbols):
        raise Refused("symbol")
    if len(symbols) != SYMBOL_COUNT:
        raise Refused("symbol_count")
    number = 0
    for symbol in symbols:
        number = number << SYMBOL_BITS | _SYMBOL_VALUES[symbol]
    return number.to_bytes(RK_SIZE, "big")


def print_recovery_key(rk: bytes) -> str:
    """Return the 26 upper-case symbols of RK, without hyphens."""
    number = int.from_bytes(rk, "big")
    if len(rk) != RK_SIZE or number >> SYMBOL_COUNT * SYMBOL_BITS:
        raise ValueError("RK is 17 bytes whose top 6 bits are zero")
    shifts = range((SYMBOL_COUNT - 1) * SYMBOL_BITS, -1, -SYMBOL_BITS)
    return "".join(ALPHABET[number >> shift & 31] for shift in shifts)


def derive(rk: bytes, mk: bytes, vault_id: bytes) -> dict[str, bytes]:
    """Return the six keys of Decision 2. Only the keys from MK take the vault id, as their salt."""
    check_identifier(vault_id.hex())
    sources = {"RK": (rk, RECOVERY_SALT), "MK": (mk, vault_id)}
    return {name: hkdf_sha256(*sources[source], encoded_label(label)) for name, label, source in SCHEDULE}


def _recovery_key() -> Document:
    """Return the vectors of the typed and the printed form of the recovery key."""
    document = Document(
        "recovery-key",
        ["ADR 0016, amendment of 2026-12-22, Decision 2, byte form of RK", "ADR 0016, amendment of 2026-12-24 (seed)"],
        {
            "typed_length": "The typed text is longer than 64 bytes.",
            "symbol": "A character is outside the Crockford alphabet after the substitutions.",
            "symbol_count": "The text does not hold exactly 26 symbols.",
        },
    )
    plain = "0112" + ALPHABET[3:25]
    hyphens = TYPED_CAP - SYMBOL_COUNT
    for name, typed in (
        ("printed form", plain),
        ("O, I and L, lower case and hyphens", "Oil2-3456-789a-bcde-fghj-kmnp-qr"),
        ("o, I and L in the other case", "oIL2" + plain[4:].lower()),
        ("64 bytes, hyphens at both ends", "-" * (hyphens - 1) + plain + "-"),
        ("smallest number", "0" * SYMBOL_COUNT),
        ("greatest number", "Z" * SYMBOL_COUNT),
        ("only the last symbol set", "0" * (SYMBOL_COUNT - 1) + "1"),
        ("only the first symbol set", "1" + "0" * (SYMBOL_COUNT - 1)),
    ):
        rk = decode_recovery_key(typed)
        printed = print_recovery_key(rk)
        if decode_recovery_key(printed) != rk:
            raise AssertionError("the printed form does not decode to the same key")
        document.record(name, inputs={"typed": typed}, bytes=rk, printed=printed)
    for name, check, typed in (
        ("U", "symbol", "U" + plain[1:]),
        ("lower-case u", "symbol", "u" + plain[1:]),
        ("a space between symbols", "symbol", plain[:4] + " " + plain[4:]),
        ("a line feed after the symbols", "symbol", plain + "\n"),
        ("the Kelvin sign, whose lower case is k", "symbol", plain.replace("K", "\u212a")),
        ("the long s, whose upper case is S", "symbol", plain[:-1] + "\u017f"),
        ("an en dash", "symbol", plain[:4] + "\u2013" + plain[4:]),
        ("25 symbols", "symbol_count", plain[1:]),
        ("27 symbols", "symbol_count", plain + "0"),
        ("no symbol", "symbol_count", ""),
        ("65 bytes", "typed_length", "-" * (hyphens + 1) + plain),
        ("66 bytes in 33 characters", "typed_length", "\u00e9" * 33),
    ):
        document.refuse_call(
            name, check, lambda: decode_recovery_key(typed), inputs={"typed": typed}, bytes=typed.encode()
        )
    document.refuse_call(
        "a surrogate, which has no UTF-8 bytes", "not_utf8", lambda: decode_recovery_key("\ud800"),
        inputs={"code_point": "U+D800"},
    )
    return document


def _key_schedule() -> Document:
    """Return the six derivations from two sets of made-up inputs."""
    document = Document(
        "key-schedule",
        ["ADR 0016, amendment of 2026-12-22, Decision 2", "ADR 0016, amendment of 2026-12-24 (backup identity seed)",
         "ADR 0016, amendment of 2026-12-13, rule 8 with its note of 2026-12-30"],
    )
    document.record("salt of the keys from RK", bytes=RECOVERY_SALT)
    for name, label, _ in SCHEDULE:
        document.record(f"info of {name}", bytes=encoded_label(label))
    for name, typed, mk, vault_id in (
        ("first set", "0112" + ALPHABET[3:25], made_up(0x20, MK_SIZE), made_up(0x80, VAULT_ID_SIZE)),
        ("second set", "Z" * SYMBOL_COUNT, made_up(0xC0, MK_SIZE), made_up(0x40, VAULT_ID_SIZE)),
    ):
        rk = decode_recovery_key(typed)
        keys = derive(rk, mk, vault_id)
        for output, label, source in SCHEDULE:
            ikm, salt = (rk, RECOVERY_SALT) if source == "RK" else (mk, vault_id)
            document.record(
                f"{name}: {output}", inputs={"ikm": ikm.hex(), "salt": salt.hex(), "info": encoded_label(label).hex()},
                output=keys[output],
            )
        bare = RECOVERY_SALT.rstrip(b"\0")
        if hkdf_sha256(rk, bare, encoded_label("backup-age-identity/v1")) != keys["backup_identity_seed"]:
            raise AssertionError("the terminator of the salt changes the seed")
    document.record("output length of every key", length=HASH_SIZE)
    zero = bytes(VAULT_ID_SIZE)
    document.refuse_call(
        "a vault id of zero bytes as the salt", "zero_identifier", lambda: derive(rk, mk, zero),
        inputs={"mk": mk.hex(), "vault_id": zero.hex()},
    )
    return document


def documents() -> list[Document]:
    """Return the vector files of this module."""
    return [_recovery_key(), _key_schedule()]
