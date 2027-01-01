# Sealed bytes from libsodium

The folder `sqlcipher/` stands apart: it holds a database, no published vector, and its [README.md](sqlcipher/README.md) and its test in `crates/kexat-store` are its own. The rest of this text is about the other files.

`seals.json` holds the last step of the two seals of release 0.1, which `Vectors/0.1/` leaves out because it has no cipher. libsodium makes it (ADR 0042, amendment of 2026-12-30, item 4; ADR 0054, amendments of 2026-12-31). The other vector files are published ones, except `hchacha20-through-aead.json`, which holds inputs only. `draft-xchacha-03.json` has the two examples of the draft that ADR 0013 (amendment of 2026-12-30, "Vectors") names, section 2.2.1 and appendix A.1, and `wycheproof/` has the file of Wycheproof that it names, with two more for HMAC and HKDF. `cavp/` has two files of NIST for SHA-256, and `rfc-8439.json` has the two examples of RFC 8439 for the whole construction ChaCha20-Poly1305.

The known-answer test is in `crates/kexat-crypto/tests/known_answers/`. It compares every other vector file of this folder with the packages of ADR 0045, on Linux and on macOS with Apple silicon, and it holds the SHA-256 of each vector file but `seals.json`, which grows with each new seal input.

TESTING_STRATEGY 6.10 asks for published vectors of every primitive of ADR 0045. These files cover XChaCha20-Poly1305, ChaCha20-Poly1305, SHA-256, HMAC-SHA-256 and HKDF-SHA-256 only. Still missing are the vectors of RFC 9180 (HPKE), RFC 8032 (Ed25519) and RFC 7748 (X25519), and published ones for the verification of ECDSA P-256, for which 6.10 names no source, so 6.10 is not met. The vectors for the `age` format are never committed: a CI job of TESTING_STRATEGY DF-04 will fetch them.

For each seal input in `value-seal.json`, `kval-wrap.json` and `canary-item.json` of `Vectors/0.1/`, `seals.json` gives:

- `stored`: the format byte, the nonce, the ciphertext and the tag. A form of more than 1024 bytes is given by its `size` and its `sha256`.
- `refused_changes`: how many changed inputs libsodium refused. The field of the same name at the top of the file says which changes these are.

In the seal inputs, every key and nonce is made up, and so is every plaintext except that of the good canary. That one is the fixed payload that every vault has (ADR 0051). It is public and no secret. Several cases use one key with one nonce, so that they are easy to compare. A real seal draws a new random nonce each time (ADR 0013).

`draft-xchacha-03.json` gives, in hexadecimal and as the draft prints them:

- `hchacha20`: the test vector of section 2.2.1, the subkey that HChaCha20 makes from a key and the first 16 bytes of a nonce.
- `aead_xchacha20_poly1305`: the example of appendix A.1, with the Poly1305 key as a step in between.

The source is https://www.ietf.org/archive/id/draft-irtf-cfrg-xchacha-03.txt, read on 2026-12-31, with the SHA-256 `fa796b50265eeee383d40e82fed880267c7835e1b3d64c50c4f06162adaa1cfd`.

`rfc-8439.json` gives, in hexadecimal, the example of section 2.8.2 (a plaintext of 114 bytes) and the one of appendix A.5 (265 bytes), each with the Poly1305 key as a step in between. In section 2.8.2 the RFC prints the nonce in two parts, 4 bytes and 8 bytes; `nonce` holds both, in this order. The value seal and the wrap of `K_val` do not use this construction with its nonce of 12 bytes, but XChaCha20-Poly1305 is built on it (ADR 0013, amendment of 2026-12-30).

The source is https://www.rfc-editor.org/rfc/rfc8439.txt, read on 2026-12-31, with the SHA-256 `25bef70fbf7a07ff45c2fe4cb7c6ce954eac687413d8610603268b4e4415324c`.

`hchacha20-through-aead.json` has no expected bytes. It gives two keys with their nonces, for two seals that have to be equal. The key of the first and the first 16 bytes of its nonce are the inputs of the vector `hchacha20`, and the key of the second is the subkey that the draft prints for them. The last 8 bytes of both nonces are the same and made up. The plaintext and the associated data are those of RFC 8439, appendix A.5. ADR 0013 (amendment of 2026-12-31) says what this comparison shows and what it does not.

## Terms of the two IETF documents

The IETF Trust and the authors hold the copyright of both documents, of 2018 for RFC 8439 and of 2020 for the draft. Both name the Trust Legal Provisions as their terms (https://trustee.ietf.org/documents/trust-legal-provisions/tlp-5/, read on 2026-12-31). Both come from the Internet Research Task Force, whose documents these terms count as an alternate stream. For such a stream section 8.c puts section 3.a in the place of section 3.c.

- **RFC 8439.** Section 3.a lets everybody copy and distribute the document or parts of it. The BSD licence for code components in section 4 does not apply, because the RFC belongs to that stream (section 8.g).
- **draft-irtf-cfrg-xchacha-03.** The same section 3.a applies. The notice of the draft also says that code components taken from it have to include the text of the Simplified BSD License. This folder takes no code from it, only printed values.

| File | Examples | SHA-256 of the file |
|---|---|---|
| `rfc-8439.json` | 2 | `8d8d5bce649f253c93b1603cad3971bb4ee3451cdd2b1594d04c6d0091e77c3c` |
| `draft-xchacha-03.json` | 2 | `ee87abe04ff8feaab456c11ea37725d6882bc6008786f3afb031c9890d77f8c2` |

Both files are portions of a document of the IETF, with the printed values unchanged and only written as one line of hexadecimal each. The licence of Kexat does not cover them.

## What the bytes show

They are the work of one implementation. libsodium is checked with published vectors, and the inputs come from the second implementation in `Vectors/0.1/`. The known-answer test seals the same inputs with the `chacha20poly1305` crate and has to get the same bytes, so two implementations are compared. These bytes open no gate by themselves (ADR 0042).

## How they were made

The job `seal-check` of the harness workflow printed them on 2026-12-31, in run 52901411450 (job 163776920654) at commit `497e09ad58cda8b56b947fea75827a909a23acbb`. It used the Ubuntu package `libsodium23` 1.0.18-1ubuntu0.24.04.1 with the SHA-256 `74d6f8fbd65f7f71b6f4f4223bef5fb57c1c14cd4e9ce788ead2b88e8c3ee236`. It loaded the unpacked `libsodium.so.23.3.0` by its full path, after a check that this file has the SHA-256 `fe00408090ea084504d7cb0130af56a22554fe299034b864551b65a64ca8a7b5`. In that run the library first gave the published result of draft-irtf-cfrg-xchacha-03, appendix A.1, and passed the 306 tests of Wycheproof with a nonce of 24 bytes. The job was red, because this file did not exist yet.

The entries of four later seal inputs come from the same job in run 52921181123 (job 163841527797) at commit `12c00633e4a299ca1a93fd68f2bca4376e4f9ffb`, with the same package and the same library file: the value of 1,300 bytes, the wrap with the greatest key epoch and the two canaries that are refused after they open. The job was red until they stood here, and it gave the earlier entries unchanged.

The whole file as it stands here was printed by the same job in run 52938382553 (job 163898274462) at commit `0b377fd6364993ac28e2bc5bfa8fbf92f7ad39d5`, with the same package and the same library file. The job was red there too, until this file had the new entry, the refused canary with an `api_key` of 24 bytes. The input of 1,300 bytes had another name in the run before; its bytes are the same.

A changed or new seal input in `Vectors/0.1/` needs new bytes here. They come from that job too.
