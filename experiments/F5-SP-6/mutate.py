#!/usr/bin/env python3
"""Throwaway spike code for F5/SP-6: makes one damaged copy of an age file.

Usage: mutate.py OPERATION INPUT OUTPUT. Exits 2 when the input does not have the expected shape.
"""

import re
import sys

NONCE = 16
CHUNK = 64 * 1024 + 16


def flip(data, index):
    """Change one bit of a binary part."""
    return data[:index] + bytes([data[index] ^ 1]) + data[index + 1 :]


def other_letter(data, index):
    """Change one Base64 character of the header into another valid one."""
    return data[:index] + (b"B" if data[index : index + 1] == b"A" else b"A") + data[index + 1 :]


def main():
    operation, source, target = sys.argv[1:]
    with open(source, "rb") as file:
        data = file.read()
    stanza = re.search(rb"^-> mlkem768x25519 (\S+)\n(\S)", data, re.MULTILINE)
    end = re.search(rb"^--- (\S{43})\n", data, re.MULTILINE)
    if not stanza or not end or stanza.start() > end.start():
        sys.exit(2)
    nonce = end.end()
    payload = nonce + NONCE
    last = payload + (len(data) - payload - 1) // CHUNK * CHUNK
    if last < payload + 2 * CHUNK:
        sys.exit(2)
    second, third = payload + CHUNK, payload + 2 * CHUNK

    damaged = {
        "tampered-stanza-argument": lambda: other_letter(data, stanza.start(1)),
        "tampered-stanza-body": lambda: other_letter(data, stanza.start(2)),
        "tampered-stanza-added": lambda: data[: end.start()] + b"-> kxspike\n\n" + data[end.start() :],
        "tampered-header-mac": lambda: other_letter(data, end.start(1)),
        "tampered-nonce": lambda: flip(data, nonce),
        "tampered-first-chunk": lambda: flip(data, payload + 100),
        "tampered-chunks-swapped": lambda: data[:payload] + data[second:third] + data[payload:second] + data[third:],
        "tampered-last-byte": lambda: flip(data, len(data) - 1),
        "tampered-byte-appended": lambda: data + b"\x00",
        "truncated-in-header": lambda: data[: end.start() // 2],
        "truncated-after-header": lambda: data[:nonce],
        "truncated-in-chunk": lambda: data[: last - 1000],
        "truncated-last-chunk": lambda: data[:last],
        "truncated-one-byte": lambda: data[:-1],
    }[operation]()
    with open(target, "wb") as file:
        file.write(damaged)


if __name__ == "__main__":
    main()
