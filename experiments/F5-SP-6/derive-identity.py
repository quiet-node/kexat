#!/usr/bin/env python3
"""Throwaway spike code for F5/SP-6: a candidate for the published emergency derivation script (SA 5.4).

Reads the recovery key as one line on standard input and writes the age identity to standard output, for example:

    python3 -I -S derive-identity.py --emit identity | age -d -i - backup.age

It uses the Python standard library only and writes no file. The option -I keeps a planted module, such as an hmac.py beside this script, away from the key, and -S keeps out startup files in the site folders of Python. The published script refuses to run without both (PRD PD-143); this candidate does not check them, and run.sh always gives them.
"""

import argparse
import hashlib
import hmac
import sys

CROCKFORD = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"
READ_AS = bytes.maketrans(b"OIL", b"011")
TYPED_CAP = 64
BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
SALT = b"recovery-salt/v1"
# ADR 0016 amendment of 2026-12-24: the label and then one zero byte.
INFO = b"backup-age-identity/v1\x00"


def recovery_key_bytes(typed):
    """Decode a typed recovery key into 17 big-endian bytes, the top 6 bits zero (SEC 5.5).

    The accepted forms are those of the ADR 0016 amendment of 2026-12-24: at most 64 bytes, ASCII hyphens dropped, letters in either case, O read as 0, I and L as 1, then exactly 26 symbols.
    """
    if len(typed) > TYPED_CAP:
        sys.exit("derive-identity: the recovery key is longer than 64 bytes")
    # The methods of bytes change ASCII letters only, so no other letter can turn into a valid symbol.
    symbols = typed.replace(b"-", b"").upper().translate(READ_AS)
    if len(symbols) != 26 or any(symbol not in CROCKFORD for symbol in symbols):
        sys.exit("derive-identity: the recovery key is not 26 valid symbols")
    number = 0
    for symbol in symbols:
        number = number * 32 + CROCKFORD.index(symbol)
    return number.to_bytes(17, "big")


def hkdf_sha256(key, salt, info):
    """HKDF-SHA256 (RFC 5869) for a 32-byte output, which is exactly one expand block."""
    extracted = hmac.new(salt, key, hashlib.sha256).digest()
    return hmac.new(extracted, info + b"\x01", hashlib.sha256).digest()


def bech32(prefix, data):
    """Encode bytes as upper-case Bech32 (BIP 173, without its length limit, as age does)."""
    number = int.from_bytes(data, "big")
    padding = -len(data) * 8 % 5
    count = (len(data) * 8 + padding) // 5
    number <<= padding
    values = [number >> 5 * (count - 1 - index) & 31 for index in range(count)]
    lower = prefix.lower().encode("ascii")
    expanded = [byte >> 5 for byte in lower] + [0] + [byte & 31 for byte in lower]
    checksum = 1
    for value in expanded + values + [0] * 6:
        top = checksum >> 25
        checksum = (checksum & 0x1FFFFFF) << 5 ^ value
        for bit, generator in enumerate((0x3B6A57B2, 0x26508E6D, 0x1EA119FA, 0x3D4233DD, 0x2A1462B3)):
            if top >> bit & 1:
                checksum ^= generator
    checksum ^= 1
    values += [checksum >> 5 * (5 - index) & 31 for index in range(6)]
    return (prefix.lower() + "1" + "".join(BECH32[value] for value in values)).upper()


def main():
    parser = argparse.ArgumentParser(description="Derive the backup identity from a recovery key.")
    parser.add_argument("--emit", choices=("identity", "check"), required=True)
    arguments = parser.parse_args()
    if sys.stdout.isatty():
        sys.exit("derive-identity: refusing to show a key on a terminal; pipe the output into age")
    # One byte over the cap is enough to see that a line is too long.
    key = recovery_key_bytes(sys.stdin.buffer.readline(TYPED_CAP + 1).rstrip(b"\n"))
    seed = hkdf_sha256(key, SALT, INFO)
    if arguments.emit == "identity":
        print(bech32("AGE-SECRET-KEY-PQ-", seed))
    else:
        # For the spike's comparisons only: the seed, and the seed under a prefix that the Go reference can encode too.
        print(seed.hex())
        print(bech32("AGE-PLUGIN-KXSPIKE-", seed))


if __name__ == "__main__":
    main()
