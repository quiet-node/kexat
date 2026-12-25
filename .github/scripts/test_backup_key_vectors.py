"""Checks experiments/F5-SP-6/vectors.tsv, the committed vectors of the backup key (PRD PD-138
and PD-142).

Each vector of that file holds a synthetic recovery key, the seed of its age identity, the SHA-256 of
the identity text and the age recipient, with tabs between them. The tests compute the seed and the
SHA-256 again from the recovery key with the Python standard library and compare them.
Only the form of the recipient is checked: its prefix, alphabet, length and checksum, not its value.
The value stays UNVERIFIED until a run of the spike F5/SP-6 confirms it.

This code is a cross-check of public test values only. It is not constant-time and must never be
given a real recovery key: it takes the five synthetic keys below and no other.

Run: PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s .github/scripts -p 'test_*.py'
"""
import hashlib
import hmac
import re
import tempfile
import unittest
from pathlib import Path

VECTORS = Path(__file__).resolve().parents[2] / "experiments" / "F5-SP-6" / "vectors.tsv"

# THROWAWAY public recovery keys of the spike F5/SP-6. Never use one of them for a backup.
SYNTHETIC_KEYS = (
    "00000000000000000000000000",
    "00000000000000000000000001",
    "0123456789ABCDEFGHJKMNPQRS",
    "ZZZZZZZZZZZZZZZZZZZZZZZZZZ",
    "TVWXYZ0123456789ABCDEFGHJK",
)

# ADR 0016, amendment of 2026-12-24: the info ends with a zero byte. One after the salt would give the
# same output, since HMAC fills a short key with zero bytes, so no vector can tell the two apart.
SALT = b"recovery-salt/v1"
INFO = b"backup-age-identity/v1\x00"

CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"


def recovery_key_bytes(recovery_key):
    """The 26 symbols as one number, the first symbol most significant, in 17 big-endian bytes."""
    number = 0
    for symbol in recovery_key:
        number = number * 32 + CROCKFORD.index(symbol)
    return number.to_bytes(17, "big")


def hkdf_sha256(key, salt, info):
    """HKDF with SHA-256 and one 32-byte output block (RFC 5869)."""
    extracted = hmac.digest(salt, key, "sha256")
    return hmac.digest(extracted, info + b"\x01", "sha256")


def bech32(prefix, data):
    """Bech32 text of data (BIP 173), with no length limit, as age uses it."""
    bits = len(data) * 8
    groups = -(-bits // 5)
    number = int.from_bytes(data, "big") << (groups * 5 - bits)
    values = [number >> (5 * i) & 31 for i in reversed(range(groups))]
    checksum = 1
    expanded = [ord(c) >> 5 for c in prefix] + [0] + [ord(c) & 31 for c in prefix]
    for value in expanded + values + [0] * 6:
        top = checksum >> 25
        checksum = (checksum & 0x1FFFFFF) << 5 ^ value
        for i, generator in enumerate((0x3B6A57B2, 0x26508E6D, 0x1EA119FA, 0x3D4233DD, 0x2A1462B3)):
            if top >> i & 1:
                checksum ^= generator
    checksum ^= 1
    values += [checksum >> (5 * i) & 31 for i in reversed(range(6))]
    return prefix + "1" + "".join(BECH32[value] for value in values)


# The form of an mlkem768x25519 recipient: 1216 key bytes are 1946 symbols, and 6 more are the checksum.
RECIPIENT = re.compile(f"age1pq1[{BECH32}]{{1952}}")


def is_well_formed_recipient(text):
    """Whether text is the Bech32 text of 1216 bytes with the prefix and the checksum of a recipient."""
    if not RECIPIENT.fullmatch(text):
        return False
    number = 0
    for symbol in text[len("age1pq1") : -6]:
        number = number * 32 + BECH32.index(symbol)
    return bech32("age1pq", (number >> 2).to_bytes(1216, "big")) == text


def computed_columns(recovery_key):
    """The first three columns of the line for one of the synthetic keys: key, seed, SHA-256."""
    if recovery_key not in SYNTHETIC_KEYS:
        raise ValueError("not one of the synthetic recovery keys")
    seed = hkdf_sha256(recovery_key_bytes(recovery_key), SALT, INFO)
    identity = bech32("age-secret-key-pq-", seed).upper()
    digest = hashlib.sha256(identity.encode()).hexdigest()
    return [recovery_key, seed.hex(), digest]


def problems(path):
    """The faults that these tests can see in a vectors file, as a list. A file without one holds one
    line for each synthetic key, in the order of SYNTHETIC_KEYS, and comment lines that start with #."""
    try:
        text = path.read_bytes().decode("ascii")
    except OSError:
        return ["the file cannot be read"]
    except UnicodeDecodeError:
        return ["the file is not ASCII text"]
    if not text.endswith("\n"):
        return ["the last line has no line feed"]
    lines = [line for line in text[:-1].split("\n") if not line.startswith("#")]
    found = [f"{len(lines)} vectors, not {len(SYNTHETIC_KEYS)}"] if len(lines) != len(SYNTHETIC_KEYS) else []
    for number, (line, key) in enumerate(zip(lines, SYNTHETIC_KEYS), 1):
        *columns, recipient = line.split("\t")
        if columns != computed_columns(key):
            found.append(f"vector {number} differs from the one computed for synthetic key {number}")
        if not is_well_formed_recipient(recipient):
            found.append(f"vector {number} has no well-formed recipient")
    return found


class KnownAnswers(unittest.TestCase):
    """HKDF and Bech32 give published answers, so a fault in them is not taken for a wrong vector. The
    published Bech32 data fills its last symbol, and the decoding of the recovery key has no such answer."""

    def test_hkdf_rfc_5869_case_1(self):
        output = hkdf_sha256(b"\x0b" * 22, bytes(range(13)), bytes(range(0xF0, 0xFA)))
        self.assertEqual(output.hex(), "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf")

    def test_bech32_bip_173(self):
        self.assertEqual(bech32("a", b""), "a12uel5l")
        # The data symbols of this one stand for the numbers 0 to 31, in order.
        data = bytes.fromhex("00443214c74254b635cf84653a56d7c675be77df")
        self.assertEqual(bech32("abcdef", data), "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw")


class CommittedVectors(unittest.TestCase):
    def test_committed_file_passes(self):
        self.assertEqual(problems(VECTORS), [])


class RefusedFiles(unittest.TestCase):
    """Refused: a file that is missing, is not ASCII or has no line feed at the end, a number of vectors
    other than five, a key that is not the synthetic key of its line, a wrong seed or SHA-256, another
    layout, and a malformed recipient.
    Not refused: a well-formed recipient of another key, and comment lines in any number and place, with
    any ASCII text, control characters included.
    The lines that the cases start from all have the recipient of 1216 zero bytes."""

    def check(self, lines, ending="\n"):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "vectors.tsv"
            path.write_text("\n".join(lines) + ending, encoding="utf-8")
            return problems(path)

    def setUp(self):
        recipient = bech32("age1pq", bytes(1216))
        self.right = ["\t".join([*computed_columns(key), recipient]) for key in SYNTHETIC_KEYS]

    def test_right_lines_and_comments_pass(self):
        self.assertEqual(self.check(["# comment", *self.right]), [])

    def test_missing_file(self):
        self.assertEqual(problems(VECTORS.with_name("no-such-vectors.tsv")), ["the file cannot be read"])

    def test_each_missing_line(self):
        for i in range(len(self.right)):
            with self.subTest(line=i):
                self.assertTrue(self.check(self.right[:i] + self.right[i + 1 :]))

    def test_no_vector(self):
        self.assertTrue(self.check(["# comment"]))
        self.assertTrue(self.check([], ending=""))

    def test_extra_line(self):
        for extra in (self.right[0], "", " # comment", "0" * 25 + "2\tseed\tdigest\trecipient"):
            with self.subTest(extra=extra[:26]):
                self.assertTrue(self.check([*self.right, extra]))

    def test_key_outside_the_five_or_out_of_order(self):
        for lines in (
            ["0" * 25 + "2" + self.right[0][26:], *self.right[1:]],
            [self.right[1], self.right[0], *self.right[2:]],
            [self.right[0], self.right[0], *self.right[2:]],
        ):
            with self.subTest(first=lines[0][:26]):
                self.assertTrue(self.check(lines))
        with self.assertRaises(ValueError):
            computed_columns("0" * 25 + "2")

    def test_wrong_value_in_each_line_and_column(self):
        for i, line in enumerate(self.right):
            fields = line.split("\t")
            for column, value in enumerate(fields):
                for case, bad in {
                    "first symbol": ("0" if value[0] != "0" else "2") + value[1:],
                    "last symbol": value[:-1] + ("0" if value[-1] != "0" else "2"),
                    "other case": value.swapcase(),
                    "space before": " " + value,
                    "space after": value + " ",
                    "longer": value + value[-1],
                }.items():
                    if bad == value:  # A recovery key of digits only has no other case.
                        continue
                    changed = "\t".join([*fields[:column], bad, *fields[column + 1 :]])
                    with self.subTest(line=i, column=column, case=case):
                        self.assertTrue(self.check([*self.right[:i], changed, *self.right[i + 1 :]]))

    def test_malformed_recipient_in_each_line(self):
        for i, line in enumerate(self.right):
            columns = line.rsplit("\t", 1)[0]
            for case, bad in {
                "short": line[:-1],
                "long": line + "q",
                "alphabet": line[:-1] + "b",
                "checksum": line[:-7] + "p" + line[-6:],
                "prefix": columns + "\t" + bech32("age1pz", bytes(1216)),
                "none": columns,
            }.items():
                with self.subTest(line=i, case=case):
                    self.assertTrue(self.check([*self.right[:i], bad, *self.right[i + 1 :]]))

    def test_changed_layout(self):
        for change in (
            lambda s: s + "\tmore",
            lambda s: "\tmore\t".join(s.rsplit("\t", 1)),
            lambda s: s + "\r",
            lambda s: s.replace("\t", " "),
        ):
            with self.subTest(change=change("a\tb")):
                self.assertTrue(self.check([change(self.right[0]), *self.right[1:]]))

    def test_no_final_line_feed_and_not_ascii(self):
        self.assertTrue(self.check(self.right, ending=""))
        self.assertTrue(self.check([*self.right, "# comment"], ending=""))
        self.assertTrue(self.check(["# \u00e9", *self.right]))


if __name__ == "__main__":
    unittest.main()
