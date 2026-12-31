"""Calculate ChaCha20-Poly1305 and XChaCha20-Poly1305 from the published texts, as a second way to the vectors here.

Usage: python3 -B chacha.py write | check

`check` compares this calculation with `rfc-8439.json`, `draft-xchacha-03.json` and `hchacha20-through-aead.json`, and
exits 1 when one differs. `write` makes the last file again. Python standard library only. For test vectors alone: the
calculation does not run in constant time and no key of Kexat ever goes into it.
"""

import json
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parent
THROUGH_AEAD = "hchacha20-through-aead.json"
WORD = 0xFFFFFFFF
CONSTANT = b"expand 32-byte k"
ROUNDS = (
    ((0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15)),
    ((0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14)),
)


def words(data: bytes) -> list[int]:
    """Return the little-endian 32-bit words of the bytes."""
    return [int.from_bytes(data[i : i + 4], "little") for i in range(0, len(data), 4)]


def joined(numbers: list[int]) -> bytes:
    """Return the words as little-endian bytes."""
    return b"".join(number.to_bytes(4, "little") for number in numbers)


def rounds(start: list[int]) -> list[int]:
    """Return the state after the 20 rounds of ChaCha (RFC 8439, sections 2.1 to 2.3), without the final addition."""
    state = start[:]
    for _ in range(10):
        for quarters in ROUNDS:
            for a, b, c, d in quarters:
                for to, other, turned, by in ((a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)):
                    state[to] = (state[to] + state[other]) & WORD
                    mixed = state[turned] ^ state[to]
                    state[turned] = (mixed << by | mixed >> 32 - by) & WORD
    return state


def block(key: bytes, counter: int, nonce: bytes) -> bytes:
    """Return one block of keystream (RFC 8439, section 2.3)."""
    start = words(CONSTANT + key + counter.to_bytes(4, "little") + nonce)
    return joined([(a + b) & WORD for a, b in zip(rounds(start), start, strict=True)])


def hchacha20(key: bytes, nonce: bytes) -> bytes:
    """Return the subkey for the first 16 bytes of a nonce (draft-irtf-cfrg-xchacha-03, section 2.2)."""
    state = rounds(words(CONSTANT + key + nonce))
    return joined(state[:4] + state[12:])


def poly1305(key: bytes, message: bytes) -> bytes:
    """Return the tag of a message whose length is a multiple of 16 (RFC 8439, section 2.5)."""
    factor = int.from_bytes(key[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
    total = 0
    for i in range(0, len(message), 16):
        total = (total + int.from_bytes(message[i : i + 16] + b"\x01", "little")) * factor % ((1 << 130) - 5)
    return ((total + int.from_bytes(key[16:], "little")) % (1 << 128)).to_bytes(16, "little")


def seal(key: bytes, nonce: bytes, associated_data: bytes, plaintext: bytes) -> dict[str, bytes]:
    """Return the Poly1305 key, the ciphertext and the tag of ChaCha20-Poly1305 (RFC 8439, section 2.8)."""
    stream = b"".join(block(key, 1 + i // 64, nonce) for i in range(0, len(plaintext), 64))
    ciphertext = bytes(a ^ b for a, b in zip(plaintext, stream))
    one_time = block(key, 0, nonce)[:32]
    message = b"".join(part + bytes(-len(part) % 16) for part in (associated_data, ciphertext))
    lengths = b"".join(len(part).to_bytes(8, "little") for part in (associated_data, ciphertext))
    return {"poly1305_key": one_time, "ciphertext": ciphertext, "tag": poly1305(one_time, message + lengths)}


def xseal(key: bytes, nonce: bytes, associated_data: bytes, plaintext: bytes) -> dict[str, bytes]:
    """Return the same three for XChaCha20-Poly1305 (draft-irtf-cfrg-xchacha-03, section 2.3)."""
    return seal(hchacha20(key, nonce[:16]), bytes(4) + nonce[16:], associated_data, plaintext)


def through_aead(vector: dict[str, str]) -> dict:
    """Return the file that carries the vector of section 2.2.1 through both constructions, with finished nonces."""
    end, plaintext = bytes(range(0x40, 0x48)), bytes(64)
    nonce, inner = bytes.fromhex(vector["nonce"]) + end, bytes(4) + end
    sealed = seal(bytes.fromhex(vector["subkey"]), inner, b"", plaintext)
    return {
        "source": "draft-irtf-cfrg-xchacha-03, section 2.2.1; nonce end, plaintext and results made by chacha.py",
        "xchacha20_poly1305": {"key": vector["key"], "nonce": nonce.hex()},
        "chacha20_poly1305": {"key": vector["subkey"], "nonce": inner.hex()},
        "associated_data": "",
        "plaintext": plaintext.hex(),
        "ciphertext": sealed["ciphertext"].hex(),
        "tag": sealed["tag"].hex(),
    }


def read(name: str) -> dict:
    """Return the content of one file of this folder."""
    return json.loads((FOLDER / name).read_text(encoding="utf-8"))


def differs(calculate, vector: dict[str, str]) -> bool:
    """Say whether a construction gives other bytes than a published example."""
    inputs = [bytes.fromhex(vector[name]) for name in ("key", "nonce", "associated_data", "plaintext")]
    return any(value.hex() != vector[name] for name, value in calculate(*inputs).items())


def problems() -> list[str]:
    """Return one line for each comparison that fails.

    A file that lacks a value, or holds one that is not hexadecimal, stops the program instead.
    """
    found = []
    examples = read("rfc-8439.json")["aead_chacha20_poly1305"]
    if [example["section"] for example in examples] != ["2.8.2", "A.5"]:
        found.append("rfc-8439.json: not the two examples")
    found += [f"RFC 8439, section {example['section']}" for example in examples if differs(seal, example)]
    draft = read("draft-xchacha-03.json")
    vector = draft["hchacha20"]
    if hchacha20(bytes.fromhex(vector["key"]), bytes.fromhex(vector["nonce"])).hex() != vector["subkey"]:
        found.append("draft-irtf-cfrg-xchacha-03, section 2.2.1")
    if differs(xseal, draft["aead_xchacha20_poly1305"]):
        found.append("draft-irtf-cfrg-xchacha-03, appendix A.1")
    stored = read(THROUGH_AEAD)
    if stored != through_aead(vector):
        found.append(f"{THROUGH_AEAD}: not what this program makes")
    outer = [stored["xchacha20_poly1305"][name] for name in ("key", "nonce")]
    made = xseal(*map(bytes.fromhex, (*outer, stored["associated_data"], stored["plaintext"])))
    if (made["ciphertext"].hex(), made["tag"].hex()) != (stored["ciphertext"], stored["tag"]):
        found.append(f"{THROUGH_AEAD}: XChaCha20-Poly1305")
    return found


def main(arguments: list[str]) -> int:
    """Run one command and return the exit code."""
    if arguments == ["write"]:
        text = json.dumps(through_aead(read("draft-xchacha-03.json")["hchacha20"]), indent=2)
        (FOLDER / THROUGH_AEAD).write_text(text + "\n", encoding="utf-8")
        return 0
    if arguments == ["check"]:
        found = problems()
        print("\n".join(found) or "Every vector matches.")
        return 1 if found else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
