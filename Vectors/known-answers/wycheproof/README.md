# Wycheproof tests

Three files of the folder `testvectors_v1` of the project Wycheproof (https://github.com/C2SP/wycheproof), unchanged. ADR 0013 (amendment of 2026-12-30, "Vectors") names the one for XChaCha20-Poly1305 as a source of vectors for the construction of the two seals of release 0.1. The other two are published vectors for HMAC and HKDF. `../README.md` says which test reads them and what is still missing.

- **Commit:** `cb2308fa39a7451e03405ef4796d62dc9924d82d`, fetched on 2026-12-31.
- **Licence:** Apache License 2.0, whose text is in `LICENSE`, unchanged from the same commit. The project has no `NOTICE` file at that commit. The licence covers the files of the project, not this one.

| File | SHA-256 | Tests |
|---|---|---|
| `xchacha20_poly1305_test.json` | `a79de072571b90eb40c3a63ce0c7f75dcb4b62323c8870228e1f61dcc61d63a9` | 315 |
| `hmac_sha256_test.json` | `2d201cfa61d1bf95e6f5d07d96634b4a348b31e8eaa277ad7c8d09677b7a743f` | 174 |
| `hkdf_sha256_test.json` | `bb2b462a38b251cb52a2aede706d6d4b62b26864f4e80c95497507ddb07c5f1e` | 86 |

## XChaCha20-Poly1305

The 315 tests, counted on 2026-12-31:

| Tests | Nonce | Result | Mark in the file |
|---|---|---|---|
| 246 | 24 bytes | valid | `Ktv`, `Pseudorandom` and four kinds of edge case |
| 60 | 24 bytes | invalid | `ModifiedTag` |
| 9 | 0, 8, 11, 12, 13, 14, 16, 20 and 32 bytes, one test each | invalid | `InvalidNonceSize` |

A seal of Kexat always has a nonce of 24 bytes. In the known-answer test, the 9 tests of the last row fail before the cipher, because the package takes the nonce as a type of 24 bytes. The test counts them apart from the 60 that the cipher refuses (ADR 0045, amendment of 2026-12-31). The program that made `seals.json` leaves them out and says so. No other test is left out. In the file, each of the 9 is a test group of its own, and the other 306 are in one group.

## HMAC-SHA-256

66 tests are valid and 108 are invalid with the mark `ModifiedTag`. The keys have 16, 32 or 65 bytes. In half of the tests the tag has 32 bytes and in the other half 16 (`tagSize` of the group): these compare the first 16 bytes of the HMAC only.

## HKDF-SHA-256

83 tests are valid. 3 are invalid with the mark `SizeTooLarge`: they ask for more than 8,160 bytes, the longest output of HKDF with SHA-256 (RFC 5869). In a valid test, `okm` is the output for `ikm`, `salt`, `info` and the length `size`. In the 3 invalid ones it is empty, so the length to ask for is always `size` and never the length of `okm`. 23 of the valid tests have an empty salt.

The keys are test values that everybody can read. They protect nothing.
