#!/usr/bin/env python3
"""Check the two seals of release 0.1 with libsodium: the committed sealed bytes against the committed inputs.

Usage: seal_known_answers.py LIBRARY ROOT

The vectors of the value seal and of the K_val wrap stop at the inputs of AEAD_XCHACHA20_POLY1305, because nobody writes
a cipher for a test (ADR 0042, amendment of 2026-12-30, item 4). This program hands them to libsodium, which shares no
code with the `chacha20poly1305` crate, and compares the result with ROOT/Vectors/known-answers/seals.json. When the two
differ or the file is missing, it prints the computed file and ends with status 1.

LIBRARY is the full path of a libsodium shared object whose package the job has checked (ADR 0054, amendments of
2026-12-31).
The library has to give the example of the draft before it seals an input, and to pass the tests of Wycheproof. A pass
shows one implementation, checked with published vectors: it is no comparison with the Rust code of the seal. Python
standard library only, and log_text.py beside this file.
"""

import ctypes
import hashlib
import json
import os
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from log_text import quoted  # noqa: E402

KEY_SIZE, NONCE_SIZE, TAG_SIZE = 32, 24, 16
FORMAT_BYTE = b"\2"
LISTED_MAX = 1024
PLAINTEXT_MAX = 1_048_576


def shape(beside: str, inputs: str = "") -> tuple[frozenset[str], frozenset[str]]:
    """Return the shape of a vector: its fields beside "inputs", and the fields in "inputs"."""
    return frozenset(beside.split()), frozenset(inputs.split())


# A vector file has these fields and no other. Every vector has one of the shapes below, and a name; it can have a note.
# Any other vector is a mistake, so a seal input or a stored form with a wrong field does not drop out unseen. The
# vectors of the last group are not compared with anything here. A new field or shape comes here in an earlier pull
# request, because the job runs this script as the base branch has it.
FILE_FIELDS = {"note", "sources", "vectors", "refusals", "checks", "not_made"}
SEAL = ("inputs of a seal", {shape("stored_size", "key nonce associated_data plaintext")})
STORED_PARTS = (
    "stored forms with their parts",
    {shape("bytes nonce ciphertext tag"), shape("bytes", "format_version nonce ciphertext tag")},
)
OTHERS = {
    shape("bytes"),
    shape("bytes", "format_byte vault_id item_id version_id"),
    shape("bytes", "format_version vault_id key_epoch"),
    shape("bytes row_type sealed_size", "payload_version item_type name"),
}

VECTORS = Path("Vectors/0.1")
# Each file with the least number of vectors of each kind that it has to hold. A new vector needs no change here. The
# canary has the layout of the value seal, whose file shows the parts.
SEAL_FILES = {"value-seal.json": (3, 2), "kval-wrap.json": (1, 1), "canary-item.json": (1, 0)}
KNOWN_ANSWERS = Path("Vectors/known-answers/seals.json")
# The file libsodium.so.23.3.0 of the package that ADR 0054 admits. The hash of the package is in the harness workflow.
# Another package changes both, and an amendment of ADR 0054 comes first. The job runs this script as the base branch
# has it, so the script has to know the new hash before the workflow fetches the new package.
LIBRARY_SHA256 = "fe00408090ea084504d7cb0130af56a22554fe299034b864551b65a64ca8a7b5"
WYCHEPROOF = Path("Vectors/known-answers/wycheproof/xchacha20_poly1305_test.json")
WYCHEPROOF_SHA256 = "a79de072571b90eb40c3a63ce0c7f75dcb4b62323c8870228e1f61dcc61d63a9"
# How many of its 315 tests run and how many are left out.
WYCHEPROOF_COUNTS = (306, 9)

# draft-irtf-cfrg-xchacha-03, appendix A.1.
DRAFT_KEY = bytes(range(0x80, 0xA0))
DRAFT_NONCE = bytes(range(0x40, 0x58))
DRAFT_AAD = bytes.fromhex("50515253c0c1c2c3c4c5c6c7")
DRAFT_PLAINTEXT = (
    b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, "
    b"sunscreen would be it."
)
DRAFT_SEALED = bytes.fromhex(
    "bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb731c7f1b0b4aa6440bf3a82f4eda7e39"
    "ae64c6708c54c216cb96b72e1213b4522f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff9"
    "21f9664c97637da9768812f615c68b13b52e"
    "c0875924c1c7987947deafd8780acf49"
)


class Failure(Exception):
    """A check of this program that did not hold. The program ends with status 1."""


def library_file(path: str) -> Path:
    """Return the path when it is the full path of the library of the admitted package.

    The runner image can have a libsodium of its own with the same file name and version text. The loader looks for one
    there when it gets a name only, and an installed copy has a full path too, so the content decides.
    """
    file = Path(path)
    if not file.is_absolute():
        raise Failure("the library is not given by its full path")
    if file.is_symlink() or not file.is_file():
        raise Failure("the unpacked library is missing or is not a regular file")
    if hashlib.sha256(file.read_bytes()).hexdigest() != LIBRARY_SHA256:
        raise Failure("the library is not the file of the admitted package")
    return file


class Sodium:
    """The two calls of libsodium that this program uses."""

    def __init__(self, path: str) -> None:
        """Load the library and start it."""
        self._library = ctypes.CDLL(str(library_file(path)))
        self._library.sodium_version_string.restype = ctypes.c_char_p
        if self._library.sodium_init() < 0:
            raise Failure("libsodium does not start")
        size, text = ctypes.c_ulonglong, ctypes.c_char_p
        self._seal = self._library.crypto_aead_xchacha20poly1305_ietf_encrypt
        self._seal.argtypes = [text, ctypes.POINTER(size), text, size, text, size, text, text, text]
        self._open = self._library.crypto_aead_xchacha20poly1305_ietf_decrypt
        self._open.argtypes = [text, ctypes.POINTER(size), text, text, size, text, size, text, text]

    @property
    def version(self) -> str:
        """Return the version that the library states."""
        return self._library.sodium_version_string().decode()

    def seal(self, key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> bytes:
        """Return the ciphertext and then the tag."""
        output = ctypes.create_string_buffer(len(plaintext) + TAG_SIZE)
        written = ctypes.c_ulonglong()
        if self._seal(output, written, plaintext, len(plaintext), aad, len(aad), None, nonce, key) != 0:
            raise Failure("libsodium does not seal")
        return output.raw[: written.value]

    def open(self, key: bytes, nonce: bytes, aad: bytes, sealed: bytes) -> bytes | None:
        """Return the plaintext, or None when the tag does not verify."""
        output = ctypes.create_string_buffer(max(len(sealed), 1))
        written = ctypes.c_ulonglong()
        if self._open(output, written, None, sealed, len(sealed), aad, len(aad), nonce, key) != 0:
            return None
        return output.raw[: written.value]


def check_draft(library: Any) -> None:
    """Stop unless the library gives the published value of the construction."""
    if library.seal(DRAFT_KEY, DRAFT_NONCE, DRAFT_AAD, DRAFT_PLAINTEXT) != DRAFT_SEALED:
        raise Failure("the library does not give the value of appendix A.1 of the draft")


def check_wycheproof(library: Any, data: bytes) -> tuple[int, list[int]]:
    """Stop unless the library passes every test with a nonce of 24 bytes. Return how many ran and which did not.

    The two functions of the library take 24 bytes of nonce and no length, so a test with another nonce cannot run. A
    seal of Kexat always has a nonce of 24 bytes. Only a test that Wycheproof marks as an invalid nonce size may be
    left out.
    """
    ran, left_out = 0, []
    for group in json.loads(data)["testGroups"]:
        for test in group["tests"]:
            key, nonce, aad, plaintext, body, tag = (
                bytes.fromhex(test[part]) for part in ("key", "iv", "aad", "msg", "ct", "tag")
            )
            if len(nonce) != NONCE_SIZE:
                if test["result"] != "invalid" or "InvalidNonceSize" not in test["flags"]:
                    raise Failure(f"Wycheproof test {test['tcId']}: a nonce of another size without that mark")
                left_out.append(test["tcId"])
                continue
            if (len(key), len(tag), test["result"] in ("valid", "invalid")) != (KEY_SIZE, TAG_SIZE, True):
                raise Failure(f"Wycheproof test {test['tcId']}: not a test of this construction")
            valid = test["result"] == "valid"
            if library.open(key, nonce, aad, body + tag) != (plaintext if valid else None):
                raise Failure(f"Wycheproof test {test['tcId']}: the library does not open it as expected")
            if (library.seal(key, nonce, aad, plaintext) == body + tag) != valid:
                raise Failure(f"Wycheproof test {test['tcId']}: the library does not seal it as expected")
            ran += 1
    return ran, left_out


def without_twins(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    """Return the fields of a JSON object. A second field of the same name would replace the first one unseen."""
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("a field stands twice in one object")
    return fields


def read_vectors(name: str, data: bytes) -> list[tuple[Any, dict[str, Any]]]:
    """Return the shape and the fields of each vector of a file, the inputs among the fields."""
    try:
        document = json.loads(data.decode("utf-8"), object_pairs_hook=without_twins)
        vectors = document["vectors"]
    except (ValueError, KeyError, TypeError, RecursionError) as error:
        raise Failure(f"{name} is no JSON object with vectors: {type(error).__name__}: {error}") from error
    if other := sorted(document.keys() - FILE_FIELDS):
        raise Failure(f"{name}: a vector file has no field {other}")
    if not isinstance(vectors, list):
        raise Failure(f"{name}: the vectors are no list")
    found = []
    for number, vector in enumerate(vectors, 1):
        if not isinstance(vector, dict) or not isinstance(vector.get("name"), str):
            raise Failure(f"{name}, vector {number}: it has no name")
        inputs = vector.get("inputs", {})
        if not isinstance(inputs, dict):
            raise Failure(f"{name}, {vector['name']}: the inputs are no object")
        form = frozenset(vector.keys() - {"name", "note", "inputs"}), frozenset(inputs)
        if form not in SEAL[1] | STORED_PARTS[1] | OTHERS:
            shown = [sorted(part) for part in form]
            raise Failure(f"{name}, {vector['name']}: a vector of no known shape. Beside and in its inputs: {shown}")
        found.append((form, inputs | vector))
    return found


def vectors_of(kind: tuple[str, set[Any]], least: int, name: str, vectors: list[tuple[Any, dict]]) -> list[dict]:
    """Return the fields of each vector of one kind. Too few of them are a mistake."""
    text, shapes = kind
    found = [fields for form, fields in vectors if form in shapes]
    if len(found) < least:
        raise Failure(f"{name} holds {len(found)} {text}, fewer than {least}")
    return found


def octets(fields: dict[str, Any], part: str, size: int | None = None) -> bytes:
    """Return the bytes of one field, which are given in small hexadecimal digits, and check how many they are."""
    shown = fields[part]
    try:
        data = bytes.fromhex(shown)
    except (TypeError, ValueError):
        data = None
    if data is None or data.hex() != shown:
        raise Failure(f"{fields['name']}: {part} is not in small hexadecimal digits")
    if size is not None and len(data) != size:
        raise Failure(f"{fields['name']}: {part} has {len(data)} bytes, not {size}")
    return data


def plaintext_of(fields: dict[str, Any]) -> bytes:
    """Return the plaintext of a vector. A long one is zero bytes, given by a rule, its size and its SHA-256."""
    shown = fields["plaintext"]
    if not isinstance(shown, dict):
        return octets(fields, "plaintext")
    if shown.keys() != {"rule", "size", "sha256"}:
        raise Failure(f"{fields['name']}: a long plaintext has a rule, a size and a sha256 and no other field")
    size = shown["size"]
    if type(size) is not int or not 0 <= size <= PLAINTEXT_MAX:
        raise Failure(f"{fields['name']}: the size of a long plaintext is no number from 0 to {PLAINTEXT_MAX}")
    if shown["rule"] != f"{size:,} bytes 0x00.":
        raise Failure(f"{fields['name']}: the rule of a long plaintext does not say that it is zero bytes of its size")
    data = bytes(size)
    if shown["sha256"] != hashlib.sha256(data).hexdigest():
        raise Failure(f"{fields['name']}: a long plaintext is not made of zero bytes")
    return data


def stored_form(nonce: bytes, sealed: bytes) -> bytes:
    """Return the stored form of a nonce and of the ciphertext with its tag."""
    return FORMAT_BYTE + nonce + sealed


def check_order(name: str, vectors: list[tuple[Any, dict[str, Any]]]) -> None:
    """Stop unless each vector that shows the parts of a stored form has them as this program joins them."""
    for fields in vectors_of(STORED_PARTS, SEAL_FILES[name][1], name, vectors):
        nonce, tag = octets(fields, "nonce", NONCE_SIZE), octets(fields, "tag", TAG_SIZE)
        stored, version = octets(fields, "bytes"), fields.get("format_version", FORMAT_BYTE[0])
        if type(version) is not int or version != FORMAT_BYTE[0] or stored[:1] != FORMAT_BYTE:
            raise Failure(f"{name}, {fields['name']}: the format byte is not {FORMAT_BYTE[0]}")
        if stored_form(nonce, octets(fields, "ciphertext") + tag) != stored:
            raise Failure(f"{name}, {fields['name']}: the parts have another order than in the stored form")


def flipped(data: bytes, at: int) -> bytes:
    """Return the bytes with one bit changed."""
    return data[:at] + bytes([data[at] ^ 1]) + data[at + 1 :]


def check_refusals(
    opens: Callable[[bytes, bytes, bytes], bytes | None], key: bytes, aad: bytes, stored: bytes
) -> int:
    """Stop when a changed input opens, and return how many were tried.

    One bit is changed in each byte of the key, the associated data, the nonce, the ciphertext and the tag. In a long
    stored form, only the first and the last byte of the ciphertext are changed. The format byte is no input of the
    library: the code that reads the stored form checks it.
    """
    start, end = len(FORMAT_BYTE) + NONCE_SIZE, len(stored) - TAG_SIZE
    ciphertext = range(start, end) if len(stored) <= LISTED_MAX else (start, end - 1)
    places = (*range(len(FORMAT_BYTE), start), *ciphertext, *range(end, len(stored)))
    tried = [(flipped(key, at), aad, stored) for at in range(len(key))]
    tried += [(key, flipped(aad, at), stored) for at in range(len(aad))]
    tried += [(key, aad, flipped(stored, at)) for at in places]
    tried += [(key, aad, stored[:-1]), (key, aad, stored + b"\0")]
    for changed in tried:
        if opens(*changed) is not None:
            raise Failure("a changed input opens")
    return len(tried)


def answer(library: Any, fields: dict[str, Any]) -> dict[str, Any]:
    """Return the stored bytes of one vector: the format byte, the nonce, the ciphertext and the tag."""
    key, nonce = octets(fields, "key", KEY_SIZE), octets(fields, "nonce", NONCE_SIZE)
    aad, plaintext = octets(fields, "associated_data"), plaintext_of(fields)

    def opens(with_key: bytes, with_aad: bytes, form: bytes) -> bytes | None:
        """Open a stored form whose format byte has been checked."""
        body = form[len(FORMAT_BYTE) :]
        return library.open(with_key, body[:NONCE_SIZE], with_aad, body[NONCE_SIZE:])

    stored = stored_form(nonce, library.seal(key, nonce, aad, plaintext))
    if len(stored) != fields["stored_size"]:
        raise Failure(f"{fields['name']}: the stored form does not have its stated size")
    if opens(key, aad, stored) != plaintext:
        raise Failure(f"{fields['name']}: the stored form does not open to its plaintext")
    found = {"name": fields["name"], "refused_changes": check_refusals(opens, key, aad, stored)}
    if len(stored) > LISTED_MAX:
        return found | {"size": len(stored), "sha256": hashlib.sha256(stored).hexdigest()}
    return found | {"stored": stored.hex()}


def answers(library: Any, files: dict[str, list[tuple[Any, dict[str, Any]]]]) -> dict[str, Any]:
    """Return the content of the file of known answers for these vector files."""
    return {
        "note": "Every key is made up for the test. None is or was a real key.",
        "library": f"libsodium {library.version}",
        "refused_changes":
            "How many changed inputs the library refused: one changed bit in each byte of the key, the associated data,"
            " the nonce, the ciphertext and the tag, a stored form without its last byte and one with a byte more. In a"
            f" stored form of more than {LISTED_MAX} bytes, only the first and the last byte of the ciphertext are"
            " changed.",
        "files": {
            name: [answer(library, fields) for fields in vectors_of(SEAL, SEAL_FILES[name][0], name, vectors)]
            for name, vectors in files.items()
        },
    }


def check_sealed_bytes(library: Any, root: Path) -> str:
    """Compare the committed sealed bytes with those of the library. Print the computed file when they differ."""
    files = {}
    for name in SEAL_FILES:
        path = root / VECTORS / name
        if not path.is_file():
            raise Failure(f"{VECTORS / name} is missing")
        files[name] = read_vectors(name, path.read_bytes())
        check_order(name, files[name])
    # A vector has its name from a pull request, and the runner reads "##[" as a command anywhere in a printed line.
    computed = json.dumps(answers(library, files), indent=1).replace("##[", "##\\u005b") + "\n"
    committed = root / KNOWN_ANSWERS
    if not committed.is_file():
        print(computed, end="")
        raise Failure(f"{KNOWN_ANSWERS} is missing. The library gives the file printed above")
    if committed.read_bytes() != computed.encode("utf-8"):
        print(computed, end="")
        raise Failure(f"{KNOWN_ANSWERS} is not what the library gives, which is printed above")
    return f"{KNOWN_ANSWERS} is what libsodium {library.version} gives for the committed inputs"


def check_wycheproof_file(library: Any, root: Path) -> str:
    """Run the pinned file of Wycheproof."""
    path = root / WYCHEPROOF
    if not path.is_file():
        raise Failure(f"{WYCHEPROOF} is missing")
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != WYCHEPROOF_SHA256:
        raise Failure(f"{WYCHEPROOF} is not the pinned file")
    ran, left_out = check_wycheproof(library, data)
    counts = (ran, len(left_out))
    if counts != WYCHEPROOF_COUNTS:
        raise Failure(f"Wycheproof: (tests that ran, tests left out) is {counts}, not {WYCHEPROOF_COUNTS}")
    names = ", ".join(map(str, left_out))
    return f"Wycheproof: {ran} tests passed. Left out, because their nonce does not have {NONCE_SIZE} bytes: {names}"


def problems(library: Any, root: Path) -> list[str]:
    """Run both checks, print what holds and return what does not. A library that fails the draft runs neither."""
    check_draft(library)
    found = []
    for part in (check_wycheproof_file, check_sealed_bytes):
        try:
            print(part(library, root))
        except Failure as failure:
            found.append(str(failure))
    return found


def main(arguments: list[str]) -> int:
    """Run the check and name what failed."""
    if len(arguments) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        found = problems(Sodium(arguments[0]), Path(arguments[1]))
    except Failure as failure:
        found = [str(failure)]
    for problem in found:
        print(f"::error::{quoted(problem)}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
