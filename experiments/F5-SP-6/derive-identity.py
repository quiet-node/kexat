#!/usr/bin/env python3
"""Throwaway spike code for F5/SP-6: a candidate for the published emergency derivation script (SA 5.4).

Reads the recovery key as one line on standard input and writes the age identity to standard output, for example:

    python3 derive-identity.py --labels raw --emit identity | age -d -i - backup.age

It uses the Python standard library only and writes no file.
"""

import argparse
import hashlib
import hmac
import sys

CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
SALT = b"recovery-salt/v1"
INFO = {
    # ADR 0016 as accepted: the label is its ASCII bytes.
    "raw": b"backup-age-identity/v1",
    # ADR 0016 amendment of 2026-12-13 (Proposed), rule 3: the label ends with one zero byte.
    "terminated": b"backup-age-identity/v1\x00",
}


def recovery_key_bytes(text):
    """Decode 26 Crockford symbols into 17 big-endian bytes, the top 6 bits zero (SEC 5.5)."""
    text = text.replace("O", "0").replace("I", "1").replace("L", "1")
    if len(text) != 26 or any(symbol not in CROCKFORD for symbol in text):
        sys.exit("derive-identity: the recovery key is not 26 valid symbols")
    number = 0
    for symbol in text:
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
    parser.add_argument("--labels", choices=sorted(INFO), required=True)
    parser.add_argument("--emit", choices=("identity", "check"), required=True)
    arguments = parser.parse_args()
    if sys.stdout.isatty():
        sys.exit("derive-identity: refusing to show a key on a terminal; pipe the output into age")
    key = recovery_key_bytes(sys.stdin.readline(64).rstrip("\n"))
    seed = hkdf_sha256(key, SALT, INFO[arguments.labels])
    if arguments.emit == "identity":
        print(bech32("AGE-SECRET-KEY-PQ-", seed))
    else:
        # For the spike's comparisons only: the seed, and the seed under a prefix that the Go reference can encode too.
        print(seed.hex())
        print(bech32("AGE-PLUGIN-KXSPIKE-", seed))


if __name__ == "__main__":
    main()
