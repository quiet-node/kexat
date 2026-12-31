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


class OpensNothing(StandIn):
    """A library that opens nothing that it sealed."""

    def open(self, key: bytes, nonce: bytes, aad: bytes, sealed: bytes) -> bytes | None:
        """Return nothing."""
        return None


class OpensToAnother(StandIn):
    """A library that opens a sealed form to another plaintext."""

    def open(self, key: bytes, nonce: bytes, aad: bytes, sealed: bytes) -> bytes | None:
        """Return one byte more."""
        plaintext = super().open(key, nonce, aad, sealed)
        return None if plaintext is None else plaintext + b"x"


class IgnoresAad(StandIn):
    """A library that does not cover the associated data."""

    def _tag(self, key: bytes, nonce: bytes, aad: bytes, body: bytes) -> bytes:
        """Return a tag that leaves the associated data out."""
        return super()._tag(key, nonce, b"", body)


def vector(plaintext: object = "616263", stored_size: int = 44, **changed: object) -> dict:
    """Return a vector with every input of a seal."""
    inputs = {"key": "20" * 32, "nonce": "c8" * 24, "associated_data": "aa" * 65, "plaintext": plaintext}
    return {"name": "a seal", "inputs": inputs | changed, "stored_size": stored_size}


def parts(**changed: object) -> dict:
    """Return a vector that shows the parts of a stored form."""
    shown = {"nonce": "c8" * 24, "ciphertext": "010203", "tag": "f0" * 16}
    return {"name": "parts", "bytes": "02" + "".join(shown.values())} | shown | changed


def without(one: dict, field: str) -> dict:
    """Return the fields without one of them."""
    return {name: value for name, value in one.items() if name != field}


def read(*vectors: object) -> list:
    """Return what the program reads from a file with these vectors."""
    return program.read_vectors("seal.json", json.dumps({"vectors": vectors}).encode())


def documents(**changed: list[dict]) -> dict[str, str]:
    """Return the text of each vector file with the least number of vectors, or with the given ones."""
    return {
        name: json.dumps({"vectors": changed.get(name.split("-")[0], [vector()] * seals + [parts()] * forms)})
        for name, (seals, forms) in program.SEAL_FILES.items()
    }


def run(library: object, *vectors: dict) -> dict:
    """Return the answers for one file with these vectors."""
    with mock.patch.object(program, "SEAL_FILES", {"seal.json": (1, 0)}):
        return program.answers(library, {"seal.json": read({"name": "no seal", "bytes": "02"}, *vectors)})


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
        shown = {"rule": "5,000 bytes 0x00.", "size": 5000, "sha256": hashlib.sha256(data).hexdigest()}
        (found,) = run(StandIn(), vector(shown, 5041))["files"]["seal.json"]
        self.assertEqual((found["size"], len(found["sha256"])), (5041, 64))
        self.assertNotIn("stored", found)
        # The key, the associated data, the nonce, two bytes of the ciphertext, the tag, a cut and a byte more.
        self.assertEqual(found["refused_changes"], 32 + 65 + 24 + 2 + 16 + 2)

    def test_failures(self) -> None:
        """A library or a vector file that is not what the program expects is a failure."""
        other_bytes = {"rule": "5,000 bytes 0x00.", "size": 5000, "sha256": hashlib.sha256(b"\1" * 5000).hexdigest()}
        no_number = other_bytes | {"size": [1] * 5000}
        too_long = other_bytes | {"size": program.PLAINTEXT_MAX + 1}
        for name, library, vectors, message in (
            ("associated data not covered", IgnoresAad(), [vector()], "a changed input opens"),
            ("no input of a seal", StandIn(), [], "holds 0 inputs of a seal, fewer than 1"),
            ("another stored size", StandIn(), [vector(stored_size=45)], "does not have its stated size"),
            ("nothing opens", OpensNothing(), [vector()], "does not open to its plaintext"),
            ("another plaintext opens", OpensToAnother(), [vector()], "does not open to its plaintext"),
            ("a short nonce", StandIn(), [vector(stored_size=32, nonce="c8" * 12)], "nonce has 12 bytes, not 24"),
            ("a short key", StandIn(), [vector(key="20" * 16)], "key has 16 bytes, not 32"),
            ("a long plaintext of other bytes", StandIn(), [vector(other_bytes, 5041)], "not made of zero bytes"),
            ("a list as the size", StandIn(), [vector(no_number, 5041)], "is no number from 0"),
            ("a true as the size", StandIn(), [vector(other_bytes | {"size": True}, 42)], "is no number from 0"),
            ("a rule: other bytes", StandIn(), [vector(other_bytes | {"rule": "5,000 bytes 0x01."}, 41)], "the rule"),
            ("a rule: other size", StandIn(), [vector(other_bytes | {"rule": "500 bytes 0x00."}, 41)], "the rule"),
            ("a rule that is no text", StandIn(), [vector(other_bytes | {"rule": None}, 41)], "the rule"),
            ("a size under zero", StandIn(), [vector(other_bytes | {"size": -1}, 42)], "is no number from 0"),
            ("a field more", StandIn(), [vector(other_bytes | {"text": ""}, 41)], "no other field"),
            ("a field less", StandIn(), [vector(without(other_bytes, "rule"), 41)], "no other field"),
            ("a size over the limit", StandIn(), [vector(too_long, 5041)], "is no number from 0"),
        ):
            with self.subTest(name), self.assertRaisesRegex(program.Failure, message):
                run(library, *vectors)

    def test_number_of_vectors(self) -> None:
        """Each file needs its number of vectors of both kinds. One less is a failure, and one more is not."""
        least = {"value-seal.json": (3, 2), "kval-wrap.json": (1, 1), "canary-item.json": (1, 0)}
        self.assertEqual(program.SEAL_FILES, least)
        for name, counts in least.items():
            for kind, count, one in zip((program.SEAL, program.STORED_PARTS), counts, (vector(), parts()), strict=True):
                for number in range(count + 2):
                    with self.subTest(name, kind=kind[0], number=number):
                        vectors = read({"name": "another kind", "bytes": ""}, *[one] * number)
                        if number < count:
                            with self.assertRaisesRegex(program.Failure, "fewer than"):
                                program.vectors_of(kind, count, name, vectors)
                        else:
                            self.assertEqual(len(program.vectors_of(kind, count, name, vectors)), number)

    def test_a_vector_of_another_shape(self) -> None:
        """A vector with a field less, more, misspelled or at a second place is a mistake."""
        seal, form = vector(), parts()
        renamed = {"name": "x", "size": 44, "inputs": {f"{name}_": value for name, value in seal["inputs"].items()}}
        cases = [renamed, without(seal, "inputs"), {"name": "x"}, seal | {"refused_by": "x"}]
        cases += [seal | {"inputs": without(seal["inputs"], field)} for field in seal["inputs"]]
        cases += [seal | {field: value} for field, value in seal["inputs"].items()]
        cases += [seal | {"inputs": seal["inputs"] | {"stored_size": 44}}, without(seal, "stored_size")]
        cases += [without(form, field) for field in ("bytes", "nonce", "ciphertext", "tag")]
        for one in cases:
            with self.subTest(one=one), self.assertRaisesRegex(program.Failure, "^seal.json, .*: a vector of no known"):
                read(seal, form, one)
        self.assertEqual(len(read(seal | {"note": "x"}, form | {"note": "x"})), 2)

    def test_a_file_that_is_no_list_of_vectors(self) -> None:
        """Each mistake in the form of a file gives an error that names the file, and the vector when there is one."""
        good = json.dumps(vector())
        for text, message in (
            ("", "is no JSON object with vectors"),
            ("[]", "is no JSON object with vectors"),
            ("{}", "is no JSON object with vectors"),
            ("[" * 100_000, "is no JSON object with vectors"),
            ('{"vectors": [], "vectors": []}', "a field stands twice"),
            ('{"vectors": [' + good.replace("{", '{"key": "", ') + "]}", "a field stands twice"),
            ('{"vectors": {}}', "the vectors are no list"),
            (f'{{"vectors": [{good}], "more_vectors": [{good}]}}', "a vector file has no field .'more_vectors'."),
            (f'{{"vectors": [{good}, 1]}}', "vector 2: it has no name"),
            (f'{{"vectors": [{good}, {{"bytes": ""}}]}}', "vector 2: it has no name"),
            ('{"vectors": [{"name": 1, "bytes": ""}]}', "vector 1: it has no name"),
            ('{"vectors": [{"name": "x", "bytes": "", "inputs": []}]}', "x: the inputs are no object"),
        ):
            with self.subTest(text[:60]), self.assertRaisesRegex(program.Failure, f"^seal.json.*{message}"):
                program.read_vectors("seal.json", text.encode())
        with self.assertRaisesRegex(program.Failure, "^seal.json is no JSON object with vectors"):
            program.read_vectors("seal.json", b"\xff")

    def test_hexadecimal_fields(self) -> None:
        """Bytes are given in one way only: small hexadecimal digits without spaces."""
        for wrong in ("2", "zz" * 32, "AA" * 32, "20 " * 32, 5, None, ["20"]):
            for field in ("key", "nonce", "associated_data", "plaintext"):
                with self.subTest(field, wrong=wrong), self.assertRaisesRegex(program.Failure, f"seal: {field} is"):
                    run(StandIn(), vector(**{field: wrong}))
            for field in ("nonce", "ciphertext", "tag", "bytes"):
                with self.subTest(field, wrong=wrong), self.assertRaisesRegex(program.Failure, f"parts: {field} is"):
                    program.check_order("kval-wrap.json", read(parts(**{field: wrong})))

    def test_order_of_the_parts(self) -> None:
        """The parts of a stored form have their sizes and the order of the sealed bytes, as inputs or as outputs."""
        good = parts()
        inputs = {"format_version": 2} | {part: good[part] for part in ("nonce", "ciphertext", "tag")}
        as_inputs = {"name": "parts", "bytes": good["bytes"], "inputs": inputs}
        for one in (good, as_inputs):
            program.check_order("kval-wrap.json", read(one))
        with self.assertRaisesRegex(program.Failure, "holds 0 stored forms with their parts, fewer than 1"):
            program.check_order("kval-wrap.json", read(vector()))
        for order in (("ciphertext", "nonce", "tag"), ("nonce", "tag", "ciphertext")):
            wrong = "02" + "".join(good[part] for part in order)
            for one in (good, as_inputs):
                one = one | {"bytes": wrong}
                with self.subTest(order, one=one), self.assertRaisesRegex(program.Failure, "another order"):
                    program.check_order("kval-wrap.json", read(good, one))
        stated = [as_inputs | {"inputs": inputs | {"format_version": other}} for other in (1, 3, True, 2.0, "2", None)]
        stored = [one | {"bytes": "01" + good["bytes"][2:]} for one in (good, as_inputs)]
        for one in (*stated, *stored):
            with self.subTest(one=one), self.assertRaisesRegex(program.Failure, "the format byte is not 2"):
                program.check_order("kval-wrap.json", read(good, one))
        nonce, body, tag = good["nonce"], good["ciphertext"], good["tag"]
        for moved, message in (
            ({"nonce": nonce + body[:2], "ciphertext": body[2:]}, "nonce has 25 bytes, not 24"),
            ({"nonce": nonce[:-2], "ciphertext": nonce[-2:] + body}, "nonce has 23 bytes, not 24"),
            ({"ciphertext": body[:-2], "tag": body[-2:] + tag}, "tag has 17 bytes, not 16"),
            ({"ciphertext": body + tag[:2], "tag": tag[2:]}, "tag has 15 bytes, not 16"),
        ):
            with self.subTest(message), self.assertRaisesRegex(program.Failure, message):
                program.check_order("kval-wrap.json", read(good, good | moved))

    def test_wycheproof(self) -> None:
        """A valid test opens and seals, a changed tag does not, and only a marked nonce size is left out."""
        good = wycheproof_test()
        changed = good | {"tag": "00" * 16, "result": "invalid", "flags": ["ModifiedTag"]}
        size = good | {"iv": "c8" * 12, "result": "invalid", "flags": ["InvalidNonceSize"]}
        self.assertEqual(program.check_wycheproof(StandIn(), wycheproof_file(good, changed, size)), (2, [size["tcId"]]))
        size_unmarked = "a nonce of another size without that mark"
        unknown = "not a test of this construction"
        for name, test, message in (
            ("a wrong tag that counts as valid", good | {"tag": "00" * 16}, "does not open it as expected"),
            ("a right tag that counts as invalid", good | {"result": "invalid"}, "does not open it as expected"),
            ("another plaintext", good | {"msg": "616264"}, "does not open it as expected"),
            ("a nonce size that is not marked", size | {"flags": []}, size_unmarked),
            ("a nonce size that counts as valid", size | {"result": "valid"}, size_unmarked),
            ("a short key", changed | {"key": "20" * 16}, unknown),
            ("a short tag", changed | {"tag": "00" * 15}, unknown),
            ("another result", changed | {"result": "acceptable"}, unknown),
        ):
            with self.subTest(name), self.assertRaisesRegex(program.Failure, message):
                program.check_wycheproof(StandIn(), wycheproof_file(test))

    def test_wycheproof_seals(self) -> None:
        """The library has to seal a valid test to its bytes, and must not seal an invalid one to them."""
        good = wycheproof_test()
        with self.subTest("a valid test"), mock.patch.object(StandIn, "seal", lambda *inputs: b"\0" * 19):
            with self.assertRaisesRegex(program.Failure, "does not seal it as expected"):
                program.check_wycheproof(StandIn(), wycheproof_file(good))
        with self.subTest("an invalid test"), self.assertRaisesRegex(program.Failure, "does not seal it as expected"):
            program.check_wycheproof(OpensNothing(), wycheproof_file(good | {"result": "invalid"}))

    def test_committed_files(self) -> None:
        """The check passes on the computed file only, and a file that is missing or changed is a problem."""
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            tests = wycheproof_file(wycheproof_test())
            for path in (root / program.VECTORS, (root / program.WYCHEPROOF).parent):
                path.mkdir(parents=True)
            for name, document in documents().items():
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

    def test_the_exit_code(self) -> None:
        """The program ends with status 0 when everything matches, and with status 1 and an error for each problem."""
        tests, name = wycheproof_file(wycheproof_test()), "::stop-commands::x\n::notice::y ##[error]"
        good = documents()
        more = documents(kval=[vector(), vector(), parts()])
        order = documents(value=[*[vector()] * 3, parts(), parts(bytes="02" + "00" * 43)])
        odd = [{**vector(), "name": name}, parts()]
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for path in (root / program.VECTORS, (root / program.WYCHEPROOF).parent):
                path.mkdir(parents=True)

            def result(vectors: dict[str, str], known: str | None, wycheproof: bytes = tests) -> tuple[int, list[str]]:
                """Return the status and the printed lines for these files."""
                for file, text in vectors.items():
                    (root / program.VECTORS / file).write_text(text, encoding="utf-8")
                (root / program.WYCHEPROOF).write_bytes(wycheproof)
                (root / program.KNOWN_ANSWERS).unlink(missing_ok=True)
                if known is not None:
                    (root / program.KNOWN_ANSWERS).write_bytes(known.encode())
                with contextlib.redirect_stdout(io.StringIO()) as printed:
                    return program.main(["library", folder]), printed.getvalue().splitlines()

            def computed(vectors: dict[str, str]) -> str:
                """Return the file that the program prints for these vectors."""
                lines = result(vectors, None)[1]
                return "\n".join(lines[lines.index("{") : lines.index("}") + 1]) + "\n"

            with (
                mock.patch.object(program, "Sodium", lambda path: StandIn()),
                mock.patch.object(program, "WYCHEPROOF_SHA256", hashlib.sha256(tests).hexdigest()),
                mock.patch.object(program, "WYCHEPROOF_COUNTS", (1, 0)),
            ):
                known = computed(good)
                status, lines = result(good, known)
                self.assertEqual((status, [line for line in lines if "::" in line]), (0, []))
                for case, arguments in (
                    ("a changed byte", (good, known.replace("616263", "616264", 1))),
                    ("a seal without committed bytes", (more, known)),
                    ("committed bytes without a seal", (good, computed(more))),
                    ("no committed bytes", (good, None)),
                    ("line ends of another system", (good, known.replace("\n", "\r\n"))),
                    ("a vector file that is no JSON", (good | {"kval-wrap.json": "{"}, known)),
                    ("another order of the parts", (order, known)),
                    ("another file of Wycheproof", (good, known, tests + b" ")),
                ):
                    with self.subTest(case):
                        status, lines = result(*arguments)
                        self.assertEqual((status, sum(line.startswith("::error::") for line in lines)), (1, 1))
                for case, changed in (("in the file", {}), ("in an error", {"stored_size": 1})):
                    with self.subTest(f"a name that holds commands, {case}"):
                        status, lines = result(documents(kval=[odd[0] | changed, odd[1]]), known)
                        self.assertEqual(status, 1)
                        self.assertEqual([line[:9] for line in lines if line.lstrip().startswith("::")], ["::error::"])
                        self.assertFalse([line for line in lines if "##[" in line])
                        self.assertTrue([line for line in lines if "stop-commands" in line])
                self.assertEqual(result(documents(kval=odd), computed(documents(kval=odd)))[0], 0)
                (root / program.VECTORS / "kval-wrap.json").unlink()
                status, lines = result({}, known)
                self.assertEqual(status, 1)
                self.assertIn('::error::"Vectors/0.1/kval-wrap.json is missing"', lines)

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
            by_name, unpacked = "not given by its full path", "missing or is not a regular file"
            # The folder of the file is the current one, so each name leads to the admitted file.
            with contextlib.chdir(folder):
                for path, message in (
                    (real.name, by_name),
                    (f"./{real.name}", by_name),
                    (link.name, by_name),
                    (str(link), unpacked),
                    (str(Path(folder, "missing")), unpacked),
                    (folder, unpacked),
                    (str(installed), "not the file of the admitted package"),
                ):
                    with self.subTest(path), contextlib.redirect_stdout(io.StringIO()) as printed:
                        self.assertEqual(program.main([path, folder]), 1)
                        self.assertRegex(printed.getvalue(), f'::error::"the .*{message}')
            load.assert_not_called()

    def test_usage(self) -> None:
        """A call without the folder ends with status 2."""
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(program.main(["library"]), 2)


if __name__ == "__main__":
    unittest.main()
