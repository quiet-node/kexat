"""Tests of seal_known_answers.py with a stand-in library. They load no libsodium and hold no cipher."""

import contextlib
import hashlib
import hmac
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import seal_known_answers as program  # noqa: E402


class StandIn:
    """A library that hides nothing: the plaintext and a MAC over every input. It gives the value of the draft."""

    version = "stand-in"

    def _tag(self, key: bytes, nonce: bytes, aad: bytes, body: bytes) -> bytes:
        """Return a tag that changes with every byte and every length."""
        parts = b"".join(len(part).to_bytes(8, "big") + part for part in (nonce, aad, body))
        return hmac.digest(key, parts, "sha256")[: program.TAG_SIZE]

    def seal(self, key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> bytes:
        """Return the plaintext and its tag, or for the inputs of the draft its published value."""
        if key == program.DRAFT_KEY:
            return program.DRAFT_SEALED
        return plaintext + self._tag(key, nonce, aad, plaintext)

    def open(self, key: bytes, nonce: bytes, aad: bytes, sealed: bytes) -> bytes | None:
        """Return the plaintext when the tag is right."""
        body, tag = sealed[: -program.TAG_SIZE], sealed[-program.TAG_SIZE :]
        return body if hmac.compare_digest(tag, self._tag(key, nonce, aad, body)) else None


class WrongDraft(StandIn):
    """A library with another construction."""

    def seal(self, key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> bytes:
        """Return something else for the draft too."""
        return plaintext + self._tag(key, nonce, aad, plaintext)


class IgnoresAad(StandIn):
    """A library that does not cover the associated data."""

    def _tag(self, key: bytes, nonce: bytes, aad: bytes, body: bytes) -> bytes:
        """Return a tag that leaves the associated data out."""
        return super()._tag(key, nonce, b"", body)


def vector(plaintext: object = "616263", stored_size: int = 44, **changed: object) -> dict:
    """Return a vector with every input of a seal."""
    inputs = {"key": "20" * 32, "nonce": "c8" * 24, "associated_data": "aa" * 65, "plaintext": plaintext}
    return {"name": "a seal", "inputs": inputs | changed, "stored_size": stored_size}


def run(library: object, *vectors: dict) -> dict:
    """Return the answers for one file with these vectors."""
    with mock.patch.object(program, "SEAL_FILES", {"seal.json": 1}):
        return program.answers(library, {"seal.json": {"vectors": [{"name": "no seal"}, *vectors]}})


def problems(library: object, root: Path) -> tuple[list[str], str]:
    """Return the problems and what was printed."""
    with contextlib.redirect_stdout(io.StringIO()) as printed:
        return program.problems(library, root), printed.getvalue()


def wycheproof_test() -> dict:
    """Return a valid test in the form of Wycheproof, sealed by the stand-in."""
    key, nonce, aad, plaintext = b"\x20" * 32, b"\xc8" * 24, b"\xaa" * 5, b"abc"
    sealed = StandIn().seal(key, nonce, aad, plaintext)
    return {
        "tcId": 1, "flags": ["Ktv"], "key": key.hex(), "iv": nonce.hex(), "aad": aad.hex(), "msg": plaintext.hex(),
        "ct": sealed[:-16].hex(), "tag": sealed[-16:].hex(), "result": "valid",
    }


def wycheproof_file(*tests: dict) -> bytes:
    """Return a file in the form of Wycheproof."""
    return json.dumps({"testGroups": [{"tests": list(tests)}]}).encode()


class SealKnownAnswersTest(unittest.TestCase):
    """What the program accepts, and every reason for which it fails."""

    def test_stored_form(self) -> None:
        """The stored form is the format byte, the nonce, the ciphertext and the tag."""
        (found,) = run(StandIn(), vector())["files"]["seal.json"]
        stored = bytes.fromhex(found["stored"])
        self.assertEqual(stored[:28], b"\2" + b"\xc8" * 24 + b"abc")
        self.assertEqual(len(stored), 44)
        # Each byte of the key, the associated data and the stored form after its first byte, a cut and a byte more.
        self.assertEqual(found["refused_changes"], 32 + 65 + 43 + 2)

    def test_long_plaintext(self) -> None:
        """A long plaintext is given by its size and hash, and its stored form is shown the same way."""
        data = bytes(5000)
        shown = {"rule": "zeros", "size": 5000, "sha256": hashlib.sha256(data).hexdigest()}
        (found,) = run(StandIn(), vector(shown, 5041))["files"]["seal.json"]
        self.assertEqual((found["size"], len(found["sha256"])), (5041, 64))
        self.assertNotIn("stored", found)
        # The key, the associated data, the nonce, two bytes of the ciphertext, the tag, a cut and a byte more.
        self.assertEqual(found["refused_changes"], 32 + 65 + 24 + 2 + 16 + 2)

    def test_failures(self) -> None:
        """A library or a vector file that is not what the program expects is a failure."""
        other_bytes = {"rule": "ones", "size": 5000, "sha256": hashlib.sha256(b"\1" * 5000).hexdigest()}
        for name, library, vectors in (
            ("associated data not covered", IgnoresAad(), [vector()]),
            ("no input of a seal", StandIn(), []),
            ("another stored size", StandIn(), [vector(stored_size=45)]),
            ("a short nonce", StandIn(), [vector(nonce="c8" * 12)]),
            ("a short key", StandIn(), [vector(key="20" * 16)]),
            ("a long plaintext of other bytes", StandIn(), [vector(other_bytes, 5041)]),
        ):
            with self.subTest(name), self.assertRaises(program.Failure):
                run(library, *vectors)

    def test_number_of_seal_inputs(self) -> None:
        """Each layout needs its number of seal inputs. None, one less and one that lost a part are failures."""
        self.assertEqual(program.SEAL_FILES, {"value-seal.json": 3, "kval-wrap.json": 1, "canary-item.json": 1})
        lost = vector()
        del lost["inputs"]["nonce"]
        for name, least in program.SEAL_FILES.items():
            for vectors in ([], [vector()] * (least - 1), [vector()] * (least - 1) + [lost]):
                with self.subTest(name, vectors=len(vectors)), self.assertRaisesRegex(program.Failure, "fewer than"):
                    program.answers(StandIn(), {name: {"vectors": vectors}})
            for more in (0, 1):
                found = program.answers(StandIn(), {name: {"vectors": [vector()] * (least + more)}})
                self.assertEqual(len(found["files"][name]), least + more)

    def test_wycheproof(self) -> None:
        """A valid test opens and seals, a changed tag does not, and only a marked nonce size is left out."""
        good = wycheproof_test()
        changed = good | {"tag": "00" * 16, "result": "invalid", "flags": ["ModifiedTag"]}
        size = good | {"iv": "c8" * 12, "result": "invalid", "flags": ["InvalidNonceSize"]}
        self.assertEqual(program.check_wycheproof(StandIn(), wycheproof_file(good, changed, size)), (2, [size["tcId"]]))
        for name, test in (
            ("a wrong tag that counts as valid", good | {"tag": "00" * 16}),
            ("a right tag that counts as invalid", good | {"result": "invalid"}),
            ("another plaintext", good | {"msg": "616264"}),
            ("a nonce size that is not marked", size | {"flags": []}),
            ("a nonce size that counts as valid", size | {"result": "valid"}),
            ("a short key", good | {"key": "20" * 16}),
            ("another result", good | {"result": "acceptable"}),
        ):
            with self.subTest(name), self.assertRaises(program.Failure):
                program.check_wycheproof(StandIn(), wycheproof_file(test))

    def test_committed_files(self) -> None:
        """The check passes on the computed file only, and a file that is missing or changed is a problem."""
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            tests = wycheproof_file(wycheproof_test())
            for path in (root / program.VECTORS, (root / program.WYCHEPROOF).parent):
                path.mkdir(parents=True)
            for name, least in program.SEAL_FILES.items():
                document = json.dumps({"vectors": [vector()] * least})
                (root / program.VECTORS / name).write_text(document, encoding="utf-8")
            with (
                mock.patch.object(program, "WYCHEPROOF_SHA256", hashlib.sha256(tests).hexdigest()),
                mock.patch.object(program, "WYCHEPROOF_COUNTS", (1, 0)),
            ):
                found, printed = problems(StandIn(), root)
                self.assertEqual([text.split()[2] for text in found], ["missing", "missing."])
                (root / program.WYCHEPROOF).write_bytes(tests)
                (root / program.KNOWN_ANSWERS).write_text(printed, encoding="utf-8")
                self.assertEqual(problems(StandIn(), root)[0], [])
                (root / program.WYCHEPROOF).write_bytes(tests + b" ")
                (root / program.KNOWN_ANSWERS).write_text(printed.replace("616263", "616264", 1), encoding="utf-8")
                found, printed_again = problems(StandIn(), root)
                self.assertEqual(len(found), 2)
                self.assertEqual(printed_again, printed)
                with self.assertRaises(program.Failure):
                    problems(WrongDraft(), root)

    def test_wycheproof_counts(self) -> None:
        """A file with another number of tests that run or that are left out is a problem."""
        good = wycheproof_test()
        size = good | {"iv": "", "result": "invalid", "flags": ["InvalidNonceSize"]}
        data = wycheproof_file(good, good, size)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, program.WYCHEPROOF)
            path.parent.mkdir(parents=True)
            path.write_bytes(data)
            with mock.patch.object(program, "WYCHEPROOF_SHA256", hashlib.sha256(data).hexdigest()):
                with mock.patch.object(program, "WYCHEPROOF_COUNTS", (2, 1)):
                    shown = program.check_wycheproof_file(StandIn(), Path(folder))
                self.assertIn("Wycheproof: 2 tests passed. ", shown)
                self.assertTrue(shown.endswith(f": {size['tcId']}"), shown)
                for counts in ((3, 1), (1, 1), (2, 0), (2, 2)):
                    with (
                        self.subTest(counts),
                        mock.patch.object(program, "WYCHEPROOF_COUNTS", counts),
                        self.assertRaises(program.Failure),
                    ):
                        program.check_wycheproof_file(StandIn(), Path(folder))

    def test_library_file(self) -> None:
        """Only the file of the admitted package, given by its full path, is loaded. Nothing is loaded by name."""
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(program.ctypes, "CDLL") as load:
            real, link = Path(folder, "libsodium.so.23.3.0"), Path(folder, "libsodium.so.23")
            real.write_bytes(b"admitted")
            link.symlink_to(real)
            installed = Path(folder, "installed", real.name)
            installed.parent.mkdir()
            installed.write_bytes(b"installed")
            pin = mock.patch.object(program, "LIBRARY_SHA256", hashlib.sha256(b"admitted").hexdigest())
            pin.start()
            self.addCleanup(pin.stop)
            self.assertEqual(program.library_file(str(real)), real)
            missing = str(Path(folder, "missing"))
            for path in ("libsodium.so.23", "./libsodium.so.23.3.0", str(link), missing, folder, str(installed)):
                with self.subTest(path), contextlib.redirect_stdout(io.StringIO()) as printed:
                    self.assertEqual(program.main([path, folder]), 1)
                    self.assertIn("::error::the ", printed.getvalue())
            load.assert_not_called()

    def test_usage(self) -> None:
        """A call without the folder ends with status 2."""
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(program.main(["library"]), 2)


if __name__ == "__main__":
    unittest.main()
