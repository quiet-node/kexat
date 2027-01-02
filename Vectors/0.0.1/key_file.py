"""Build the key file of Kexat 0.0.1 under a master password from the ADR text and write or check its test vectors.

Usage: python3 -B key_file.py write | check

`write` runs Argon2id with `openssl kdf` and makes key-file.txt again. `check` takes the Argon2id outputs from that
file, makes everything else again, runs every refusal and compares each byte with the file. Where OpenSSL 3.2 or later
is installed, it also runs Argon2id again. It exits 1 when a byte differs. Python standard library only. The points and
steps named here are those of ADR 0008, amendment of 2027-01-01 "the key file under a master password".
"""

import re
import shutil
import struct
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from typing import Any

FOLDER = Path(__file__).resolve().parent
sys.path.insert(0, str(FOLDER.parent / "0.1"))

from codec import Refused, check_identifier, encoded_label, hkdf_sha256, refusal_of
from plain_text import plain_text

FILE = FOLDER / "key-file.txt"

MAGIC = b"KEXATKEY"
VERSION = 2
HEAD_SIZE = len(MAGIC) + 1
FILE_SIZE = 113
# Fields 3 to 7 of the layout (point 1): the offset of the first byte and the one after the last.
FIELDS = {"vault id": (9, 25), "salt": (25, 41), "nonce": (41, 65), "encrypted MK": (65, 97), "tag": (97, 113)}
SEALED_AT = 65

# The output of `openssl version` of the program that made the Argon2id outputs.
OPENSSL_VERSION = "OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)"
RFC_9106_TAG = bytes.fromhex("0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659")

PASSWORD_A = b"made-up pass 15"
PASSWORD_B = b" made-up password of the longest allowed length, 128 characters: " + b"0123456789" * 6 + b"12~"


@dataclass(frozen=True)
class Argon2id:
    """One run of Argon2id version 0x13 with an output of 32 bytes. The defaults are the parameters of point 2."""

    password: bytes
    salt: bytes
    memory_kib: int = 65_536
    passes: int = 3
    lanes: int = 4
    secret: bytes = b""
    associated_data: bytes = b""

    def inputs(self) -> dict[str, Any]:
        """Return the inputs as they stand in a vector of Argon2id alone."""
        return {
            "password": self.password.hex(), "salt": self.salt.hex(), "argon2_version": 0x13,
            "memory_kib": self.memory_kib, "passes": self.passes, "lanes": self.lanes,
            "argon2_secret": self.secret.hex(), "argon2_associated_data": self.associated_data.hex(),
        }

    def command(self) -> str:
        """Return the command that computes the output, with every byte string in hexadecimal."""
        options = [
            f"hexpass:{self.password.hex()}", f"hexsalt:{self.salt.hex()}", "version:19",
            f"memcost:{self.memory_kib}", f"iter:{self.passes}", f"lanes:{self.lanes}",
        ]
        if self.secret:
            options.append(f"hexsecret:{self.secret.hex()}")
        if self.associated_data:
            options.append(f"hexad:{self.associated_data.hex()}")
        return " ".join(["openssl kdf -keylen 32", *(f"-kdfopt {option}" for option in options), "ARGON2ID"])


# Returns the Argon2id output of a command: from OpenSSL, or as key-file.txt holds it.
Source = Callable[[str], bytes]
# The vectors and the refusals in the form that plain_text takes. `note` is the command of `p`.
Entries = list[dict[str, Any]]


def chacha_rounds(key: bytes, last_row: bytes) -> tuple[list[int], list[int]]:
    """Return the state before and after the 20 rounds (RFC 8439 section 2.3; the draft, section 2.2)."""
    start = list(struct.unpack("<16I", b"expand 32-byte k" + key + last_row))
    state = start.copy()
    columns = (0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15)
    diagonals = (0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14)
    for _ in range(10):
        for a, b, c, d in columns + diagonals:
            for target, other, changed, shift in ((a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)):
                state[target] = (state[target] + state[other]) & 0xFFFFFFFF
                mixed = state[changed] ^ state[target]
                state[changed] = (mixed << shift | mixed >> 32 - shift) & 0xFFFFFFFF
    return start, state


def hchacha20(key: bytes, nonce: bytes) -> bytes:
    """Return the subkey: the first and the last row after the rounds (the draft, section 2.2)."""
    _, state = chacha_rounds(key, nonce)
    return struct.pack("<8I", *state[:4], *state[12:])


def chacha20(key: bytes, counter: int, nonce: bytes, data: bytes) -> bytes:
    """Return the data XORed with the key stream from block `counter` on (RFC 8439 section 2.4)."""
    output = b""
    for at in range(0, len(data), 64):
        start, state = chacha_rounds(key, struct.pack("<I", counter + at // 64) + nonce)
        stream = struct.pack("<16I", *((x + y) & 0xFFFFFFFF for x, y in zip(start, state)))
        output += bytes(x ^ y for x, y in zip(data[at : at + 64], stream))
    return output


def poly1305(key: bytes, message: bytes) -> bytes:
    """Return the tag of the message under a one-time key (RFC 8439 section 2.5)."""
    r = int.from_bytes(key[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
    total = 0
    for at in range(0, len(message), 16):
        total = (total + int.from_bytes(message[at : at + 16] + b"\1", "little")) * r % (2**130 - 5)
    return ((total + int.from_bytes(key[16:], "little")) % 2**128).to_bytes(16, "little")


def padded(data: bytes) -> bytes:
    """Return the data with zero bytes up to a multiple of 16 (RFC 8439 section 2.8)."""
    return data + bytes(-len(data) % 16)


def inner_key_and_nonce(key: bytes, nonce: bytes) -> tuple[bytes, bytes]:
    """Return the subkey and the 12-byte nonce of the inner RFC 8439 step (the draft, section 2.3)."""
    return hchacha20(key, nonce[:16]), bytes(4) + nonce[16:]


def xchacha20(key: bytes, nonce: bytes, data: bytes) -> bytes:
    """Encrypt or decrypt as AEAD_XCHACHA20_POLY1305 does, from block 1 on."""
    subkey, inner_nonce = inner_key_and_nonce(key, nonce)
    return chacha20(subkey, 1, inner_nonce, data)


def xchacha20_poly1305_tag(key: bytes, nonce: bytes, associated_data: bytes, ciphertext: bytes) -> bytes:
    """Return the tag of AEAD_XCHACHA20_POLY1305 (the draft, section 2; RFC 8439 section 2.8)."""
    subkey, inner_nonce = inner_key_and_nonce(key, nonce)
    lengths = struct.pack("<QQ", len(associated_data), len(ciphertext))
    return poly1305(chacha20(subkey, 0, inner_nonce, bytes(32)), padded(associated_data) + padded(ciphertext) + lengths)


def wrapping_key(p: bytes, vault_id: bytes) -> bytes:
    """Return K_file (point 2)."""
    return hkdf_sha256(p, vault_id, encoded_label("key-file-wrap/v1"))


def associated_data(file: bytes) -> bytes:
    """Return the 77 bytes of associated data of a file (point 3)."""
    return encoded_label("key-file/v1") + file[:SEALED_AT]


def encode(p: bytes, vault_id: bytes, salt: bytes, nonce: bytes, mk: bytes) -> bytes:
    """Return the file (points 1 to 3)."""
    k_file = wrapping_key(p, vault_id)
    head = MAGIC + bytes([VERSION]) + vault_id + salt + nonce
    ciphertext = xchacha20(k_file, nonce, mk)
    return head + ciphertext + xchacha20_poly1305_tag(k_file, nonce, associated_data(head), ciphertext)


def field(file: bytes, name: str) -> bytes:
    """Return one of the fields 3 to 7 of a file."""
    start, end = FIELDS[name]
    return file[start:end]


def check_before_argon2id(file: bytes) -> None:
    """Refuse a file by steps 3 to 7 of point 6, in their order."""
    if len(file) < HEAD_SIZE:
        raise Refused("too_short")
    if not file.startswith(MAGIC):
        raise Refused("magic")
    if file[len(MAGIC)] != VERSION:
        raise Refused("version")
    if len(file) != FILE_SIZE:
        raise Refused("length")
    check_identifier(field(file, "vault id").hex())


def decode(file: bytes, p: bytes) -> bytes:
    """Return MK from a file and the Argon2id output for it, or refuse by steps 3 to 9 of point 6."""
    check_before_argon2id(file)
    k_file = wrapping_key(p, field(file, "vault id"))
    nonce, ciphertext = field(file, "nonce"), field(file, "encrypted MK")
    if xchacha20_poly1305_tag(k_file, nonce, associated_data(file), ciphertext) != field(file, "tag"):
        raise Refused("key_not_opened")
    return xchacha20(k_file, nonce, ciphertext)


def record(entries: Entries, name: str, **parts: Any) -> None:
    """Add an entry with a new name and with bytes as hexadecimal text."""
    if any(entry["name"] == name for entry in entries):
        raise AssertionError(f"{name}: name used twice")
    shown = {key: value.hex() if isinstance(value, bytes) else value for key, value in parts.items()}
    entries.append({"name": name} | shown)


def refuse(entries: Entries, name: str, check: str, action: Callable[[], object], **parts: Any) -> None:
    """Add a refusal, and prove that exactly the named check refuses the action."""
    got = refusal_of(action)
    if got != check:
        raise AssertionError(f"{name}: expected {check}, got {got}")
    record(entries, name, refused_by=check, **parts)


def record_argon2id(entries: Entries, name: str, run: Argon2id, source: Source) -> bytes:
    """Add a vector of Argon2id alone and return its output."""
    p = source(run.command())
    record(entries, name, inputs=run.inputs(), p=p, note=run.command())
    return p


def record_file(
    entries: Entries, name: str, source: Source, password: bytes, vault_id: bytes, salt: bytes, nonce: bytes,
    mk: bytes,
) -> bytes:
    """Add the vector of a whole file, prove that it opens, and return the file."""
    run = Argon2id(password, salt)
    p = source(run.command())
    file = encode(p, vault_id, salt, nonce, mk)
    if (len(file), len(associated_data(file)), decode(file, p)) != (FILE_SIZE, 77, mk):
        raise AssertionError(f"{name}: a wrong size, or the file does not open")
    record(
        entries, name,
        inputs={"password": password.hex(), "vault_id": vault_id.hex(), "salt": salt.hex(), "nonce": nonce.hex(),
                "mk": mk.hex()},
        bytes=file, p=p, k_file=wrapping_key(p, vault_id), associated_data=associated_data(file), note=run.command(),
    )
    return file


def refuse_before_argon2id(entries: Entries, good: bytes) -> None:
    """Add the files that steps 3 to 7 of point 6 refuse, made from a file that opens."""
    wrong_magic, zero_id = b"KEXATKEX", bytes(16)
    version_1 = MAGIC + b"\1" + good[9:25] + b"a made-up vault key in the open."
    if len(version_1) != 57:
        raise AssertionError("the file of format version 1 does not have 57 bytes")
    for name, check, data in (
        ("0 bytes", "too_short", b""),
        ("8 bytes", "too_short", good[:8]),
        ("9 bytes", "length", good[:9]),
        ("112 bytes", "length", good[:-1]),
        ("114 bytes", "length", good + b"\n"),
        ("a wrong magic", "magic", wrong_magic + good[8:]),
        ("format version 0", "version", MAGIC + b"\0" + good[9:]),
        ("format version 1", "version", MAGIC + b"\1" + good[9:]),
        ("format version 3", "version", MAGIC + b"\3" + good[9:]),
        ("a whole file of format version 1, 57 bytes", "version", version_1),
        ("a vault id of zero bytes", "zero_identifier", good[:9] + zero_id + good[25:]),
        ("8 bytes and a wrong magic", "too_short", wrong_magic),
        ("a wrong magic and format version 1", "magic", wrong_magic + b"\1" + good[9:]),
        ("a wrong magic and 112 bytes", "magic", wrong_magic + good[8:-1]),
        ("a wrong magic and a vault id of zero bytes", "magic", wrong_magic + good[8:9] + zero_id + good[25:]),
        ("format version 3 and 112 bytes", "version", MAGIC + b"\3" + good[9:-1]),
        ("format version 3 and a vault id of zero bytes", "version", MAGIC + b"\3" + zero_id + good[25:]),
        ("112 bytes and a vault id of zero bytes", "length", good[:9] + zero_id + good[25:-1]),
        ("114 bytes and a vault id of zero bytes", "length", good[:9] + zero_id + good[25:] + b"\n"),
    ):
        refuse(entries, name, check, lambda: check_before_argon2id(data), bytes=data)


def refuse_key(entries: Entries, name: str, source: Source, password: bytes, file: bytes) -> None:
    """Add a password and a file that get to the tag and fail there."""
    run = Argon2id(password, field(file, "salt"))
    p = source(run.command())
    refuse(
        entries, name, "key_not_opened", lambda: decode(file, p), inputs={"password": password.hex()}, bytes=file, p=p,
        note=run.command(),
    )


def changed_bit(file: bytes, at: int, bit: int) -> bytes:
    """Return the file with one bit of the byte at offset `at` changed."""
    return file[:at] + bytes([file[at] ^ bit]) + file[at + 1 :]


def make(source: Source) -> str:
    """Return the vector file, every vector and refusal proved, with the Argon2id outputs from `source`."""
    entries: Entries = []
    rfc_run = Argon2id(b"\1" * 32, b"\2" * 16, memory_kib=32, secret=b"\3" * 8, associated_data=b"\4" * 12)
    if record_argon2id(entries, "Argon2id: RFC 9106 section 5.3", rfc_run, source) != RFC_9106_TAG:
        raise AssertionError("the output is not the tag of RFC 9106 section 5.3")
    record_argon2id(
        entries, "Argon2id: the parameters of the key file", Argon2id(b"a made-up password", b"a made-up salt C"),
        source,
    )
    if (len(PASSWORD_A), len(PASSWORD_B)) != (15, 128):
        raise AssertionError("a password does not have the shortest or the longest allowed length")
    file_a = record_file(
        entries, "file A: a password of 15 characters", source, PASSWORD_A, b"made-up vault id", b"a made-up salt A",
        b"a made-up nonce of vec A", b"a made-up vault key for vector A",
    )
    file_b = record_file(
        entries, "file B: a password of 128 characters, 0x20 first and 0x7E last", source, PASSWORD_B,
        b"made-up id no. 2", b"a made-up salt B", b"a made-up nonce of vec B", b"a made-up vault key for vector B",
    )
    refuse_before_argon2id(entries, file_a)
    for name, password, file in (
        ("file A, the last character of the password differs", b"made-up pass 16", file_a),
        ("file A, one letter of the password in upper case", b"Made-up pass 15", file_a),
        ("file A, one character more at the end of the password, a space", PASSWORD_A + b" ", file_a),
        ("file B, one character less at the end of the password", PASSWORD_B[:-1], file_b),
        ("file B, without the space at the start of the password", PASSWORD_B[1:], file_b),
    ):
        refuse_key(entries, name, source, password, file)
    for name, (start, end) in FIELDS.items():
        for place, at, bit in (("first", start, 0x80), ("last", end - 1, 0x01)):
            refuse_key(
                entries, f"file A, the {place} bit of the {name} changed", source, PASSWORD_A,
                changed_bit(file_a, at, bit),
            )
    head, rows = plain_text("key-file", entries).split("\n", 1)
    commands = {entry["note"]: entry["p"] for entry in entries if "note" in entry}
    comments = [f"# {OPENSSL_VERSION}", *(f"# {p} = {command}" for command, p in commands.items())]
    return "\n".join([head, *comments, rows])


def installed_openssl() -> str | None:
    """Return the output of `openssl version`, or None when no such program is there."""
    if shutil.which("openssl") is None:
        return None
    return subprocess.run(["openssl", "version"], capture_output=True, text=True, check=True, timeout=10).stdout.strip()


def has_argon2id(version: str | None) -> bool:
    """Return whether this is OpenSSL 3.2 or later, which has Argon2id."""
    numbers = re.match(r"OpenSSL (\d+)\.(\d+)", version or "")
    return numbers is not None and (int(numbers[1]), int(numbers[2])) >= (3, 2)


def run_openssl(command: str) -> bytes:
    """Run a command that `Argon2id.command` made and return its 32 bytes."""
    done = subprocess.run(command.split(), capture_output=True, text=True, check=True, timeout=60)
    return bytes.fromhex(done.stdout.replace(":", ""))


def write() -> int:
    """Write the file and return the exit code."""
    version = installed_openssl()
    if version != OPENSSL_VERSION:
        print(f"Nothing written. The file names {OPENSSL_VERSION}, and this is {version}.", file=sys.stderr)
        return 1
    FILE.write_bytes(make(run_openssl).encode())
    return 0


def check() -> int:
    """Compare the file with what this program makes, say what was checked, and return the exit code.

    The file is data: of a command in it only the output counts. What runs is the command that this program
    made, and none runs for a file that differs.
    """
    stored = FILE.read_bytes().decode()
    recorded = {command: bytes.fromhex(p) for p, command in re.findall(r"^# ([0-9a-f]{64}) = (.+)$", stored, re.M)}
    made: dict[str, bytes] = {}

    def from_file(command: str) -> bytes:
        """Return the output that the file has for a command of this program."""
        made[command] = recorded.get(command, bytes(32))
        return made[command]

    if make(from_file) != stored:
        print("key-file.txt: differs. No Argon2id output was made again.")
        return 1
    print("Everything that follows from the Argon2id outputs matches.")
    version = installed_openssl()
    if not has_argon2id(version):
        print(f"SKIPPED: {len(made)} Argon2id outputs not made again. That needs OpenSSL 3.2 or later.")
        return 0
    problems = [f"{command}: another output" for command, p in made.items() if run_openssl(command) != p]
    print("\n".join(problems) or f"{len(made)} Argon2id outputs made again with {version}.")
    return 1 if problems else 0


def main(arguments: list[str]) -> int:
    """Run one command and return the exit code."""
    commands = {"write": write, "check": check}
    if len(arguments) != 1 or arguments[0] not in commands:
        print(__doc__, file=sys.stderr)
        return 2
    return commands[arguments[0]]()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
