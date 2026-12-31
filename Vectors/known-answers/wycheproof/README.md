# Wycheproof tests of XChaCha20-Poly1305

`xchacha20_poly1305_test.json` is the file `testvectors_v1/xchacha20_poly1305_test.json` of the project Wycheproof (https://github.com/C2SP/wycheproof), unchanged. ADR 0013 (amendment of 2026-12-30, "Vectors") names it as a source of vectors for the construction of the two seals of release 0.1.

- **Commit:** `cb2308fa39a7451e03405ef4796d62dc9924d82d`, fetched on 2026-12-31.
- **SHA-256:** `a79de072571b90eb40c3a63ce0c7f75dcb4b62323c8870228e1f61dcc61d63a9`.
- **Licence:** Apache License 2.0, whose text is in `LICENSE`, unchanged from the same commit. The project has no `NOTICE` file at that commit. The licence covers the two files, not this one.

The file holds 315 tests, counted on 2026-12-31:

| Tests | Nonce | Result | Mark in the file |
|---|---|---|---|
| 246 | 24 bytes | valid | `Ktv`, `Pseudorandom` and four kinds of edge case |
| 60 | 24 bytes | invalid | `ModifiedTag` |
| 9 | 0, 8, 11, 12, 13, 14, 16, 20 and 32 bytes, one test each | invalid | `InvalidNonceSize` |

A seal of Kexat always has a nonce of 24 bytes. A program that takes no other nonce leaves out the 9 tests of the last row, whose nonce does not have 24 bytes, and says so. It leaves out no other test. In the file, each of the 9 is a test group of its own, and the other 306 are in one group.

The keys are test values that everybody can read. They protect nothing.
