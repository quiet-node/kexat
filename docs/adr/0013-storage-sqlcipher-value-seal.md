# ADR 0013: Storage: SQLCipher 4.21.x plus per-value ChaCha20-Poly1305 seal

## Status

Accepted 2026-12-07 (decision panel F5). Pending spikes F5/SP-1, F5/SP-2, F5/SP-3. Amended 2026-12-09 (PD-50, PD-51, see Amendment): SQLCipher through `rusqlite` `bundled-sqlcipher`; seal with the `chacha20poly1305` crate. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the value seal for release 0.1. Amended 2026-12-22 (see Amendment, value-seal nonce rule; Proposed): recommends XChaCha20-Poly1305 with a random 24-byte nonce for PRD OQ-109 and changes nothing until the maintainers rule. Amended 2026-12-24 (see Amendment, the SQLCipher version and its source crate; Proposed): SQLCipher 4.21.0 from `sqlcipher-src` `=421.0.0` with `libsqlite3-sys` `=0.41.0` and `rusqlite` `=0.44.0`, compared byte for byte with the signed release before the allowlist entry merges; CommonCrypto only.

## Date

2026-12-07

## Context and problem

Kexat stores items, versions (all kept, PD-21), places, sessions, a hash-chained log and settings, must hide Never-secret names and places from files and Time Machine copies (PD-10 intent), and must survive crashes and power loss. The core cannot use the keychain (ADR 0008).

## Requirements and constraints

- PD-10, PD-21, PD-04, FS-05, FS-06, FS-17, NFR-06 (vault id in every derivation), NFR-08.
- R6 R-3 and project rule: no custom cryptography.

## Options considered

| Option | Summary | Outcome |
|---|---|---|
| S-A | SQLCipher only | Leaves every value in plaintext in the page cache and in each per-minute backup export |
| S-B | Plain SQLite with per-record AEAD | More of our own crypto than one maintained dependency; fails PD-10 intent if metadata is plain |
| S-C | SQLCipher plus a per-value ChaCha20-Poly1305 seal | **Chosen** (R5 8.3 C2) |
| S-D | Single encrypted file (KDBX style) | Rewrites a growing file on every change; wrong shape under PD-21 |
| S-E | File per item | No atomic multi-item update; leaks counts |
| S-F | macOS keychain | Only the file-based keychain is available to a daemon (on a deprecation road); no versions or log |

## Trade-off analysis

Two layers cost one small, dependency-free record format and a second key (K_val), and in return values are not in the page cache or in an export in plaintext, and a SQLCipher spill exposes only sealed payloads. SQLCipher gives page HMAC authentication and encrypts names and places, which S-B would need keyed indexes to hide. SQLCipher 4.21.x is built from vendored C source with `SQLITE_TEMP_STORE=3` and the CommonCrypto provider because the official Swift package is a prebuilt binary with no way to set C defines.

## Security and operational implications

- Raw 256-bit key K_db = HKDF(VMK, vault id, `sqlcipher-key/v1`). WAL, `synchronous=FULL`, `fullfsync=ON`, `secure_delete=ON`, `foreign_keys=ON`, `cipher_memory_security=ON` unless F5/SP-3 shows unacceptable cost.
- At every open the core asserts a non-empty `PRAGMA cipher_version` and the expected `cipher_provider`, else refuses to start (finding F5 RT-11, SQLCipher fail-open evidence).
- Value seal: ChaCha20-Poly1305 per version, random 12-byte nonce, AAD `item-payload/v1` || vault id || item id || version id, format byte `0x01`, under K_val.
- Clearing keeps a tombstone; the UI says "cleared", never "erased" (F5 RT-16).
- `data/` excluded from Time Machine as hygiene only; local APFS snapshots keep it for up to 24 hours (F5 RT-12). Moving to a new Mac always goes through restore.
- Whether SQLCipher 4.21.x is the current release is UNVERIFIED in this task (the release history page could not be fetched on 2026-12-07); the pinned version is re-checked at M0.

## Evidence

- Decision panel F5 (findings RT-11, RT-12, RT-16), as summarised in this ADR; [R5](../research/tech/R5-storage-crypto-backup-import.md); [SYSTEM_ARCHITECTURE 5.1 to 5.3](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 5.1](../security/SECURITY_ARCHITECTURE.md)
- SQLCipher design: https://www.zetetic.net/sqlcipher/design/ ; source: https://github.com/sqlcipher/sqlcipher/blob/master/src/sqlcipher.c
- SQLite `temp_store`: https://sqlite.org/pragma.html#pragma_temp_store ; atomic commit: https://sqlite.org/atomiccommit.html ; serialize: https://sqlite.org/c3ref/serialize.html
- TN3137 (file-based keychain on the deprecation road): https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains

## Decision

Store all vault state in one SQLCipher 4.21.x database (`vault.db`, WAL) keyed by K_db, statically linked and built from vendored source with `SQLITE_TEMP_STORE=3`, plus a per-version ChaCha20-Poly1305 seal of every sensitive payload under K_val. Move to SQLCipher 5.x when a final release exists, by `sqlcipher_export`.

## Consequences and accepted compromises

- A second maintained C dependency in the core (SQLCipher).
- Vault metadata is plaintext in core memory during each export.
- Backup size grows without bound under PD-21 (ADR 0014, ADR 0028 bound the growth).
- Time Machine and Migration Assistant never carry the vault.

## Revisit conditions

- SQLCipher 5.0 final, or F5/SP-2 finds a plaintext spill in 4.21: plan the move to 5.x.
- Teams or multiple users (NFR-06): one database per vault id, shared nothing.
- A public monotonic counter or sealed-storage API for daemons appears: anchor rollback detection in hardware.

## Amendment (2026-12-09, PD-50, PD-51)

Read with ADR 0044 and ADR 0045. The storage design is unchanged: one SQLCipher database keyed by K_db, WAL, the pragmas above, the `cipher_version` and `cipher_provider` checks at every open that refuse to start on mismatch, and a per-version ChaCha20-Poly1305 seal under K_val.

- **Build.** SQLCipher is compiled from the source bundled with `libsqlite3-sys` through the `rusqlite` feature `bundled-sqlcipher`; this replaces "built from vendored source" with the vendored copy that crate ships, pinned and audited under ADR 0044. It is the only C compiled at build time (ADR 0045). Which SQLCipher version a given `libsqlite3-sys` release bundles, and whether it is 4.21.x, is UNVERIFIED until the pin is chosen at M0.
- **Crypto provider.** The `libsqlite3-sys` build script selects CommonCrypto (`-DSQLCIPHER_CRYPTO_CC`, linking the Security and CoreFoundation frameworks) on Apple hosts and targets when no OpenSSL is configured or vendored (VERIFIED from the build script source, https://raw.githubusercontent.com/rusqlite/rusqlite/master/libsqlite3-sys/build.rs , read 2026-12-09). The build must not enable `bundled-sqlcipher-vendored-openssl` or an OpenSSL path for the macOS release. The `cipher_provider` check at open stays and names the expected provider.
- **`SQLITE_TEMP_STORE=3`.** The same build script hard-codes `-DSQLITE_TEMP_STORE=2` for `bundled-sqlcipher` and appends defines from `LIBSQLITE3_FLAGS` without removing it (VERIFIED from the same source, 2026-12-09). Which value the compiler keeps when both are passed is UNVERIFIED. The build must prove the value is 3, for example from `PRAGMA compile_options` in a build check and an assertion at open that refuses to start otherwise; spike F5/SP-2 (plaintext spill scan) covers the result.
- **Export.** The backup export (`ATTACH ':memory:'` and `sqlite3_serialize`) is reached through `rusqlite`; whether its serialize API is available with `bundled-sqlcipher` is UNVERIFIED until M0.
- **Value seal.** The `chacha20poly1305` crate, with 12-byte random nonces from `getrandom`; format and AAD unchanged.

## Amendment (2026-12-22): byte layout of the value seal for release 0.1 (Proposed)

**Status of this amendment: Proposed.** Maintainers accept or reject it, after the ADR 0042 internal cryptography review of it is recorded with no blocking finding. No value-seal code or test vector is written before it is accepted. It changes no text above. The choices that wait for a ruling are PRD OQ-109 and OQ-133 (f) and (h).

**Context.** This ADR names the parts of the value seal (ChaCha20-Poly1305 per version under K_val, a random 12-byte nonce, the associated data `item-payload/v1` || vault id || item id || version id, format byte `0x01`) but not its bytes. No record gives the order of the stored parts, and rule 15 of the ADR 0016 amendment of 2026-12-13 (Proposed) names one point as undecided: whether the format byte `0x01` is inside the associated data (the bytes an AEAD authenticates but does not encrypt, AAD below). This amendment fixes both. It is written under the encoding rules of that amendment ("rule n" below) and depends on its acceptance.

**Scope.** Release 0.1 (ADR 0059). ADR 0059 changes nothing in the value seal: its item 24 (delete keeps every version payload, restore appends a new version, `expected_version`) and the blind or visible mark of its item 10 add no field to the AAD or to the seal. A later release that needs other bytes takes a new format byte value. Item 7 also gives the form in which K_db reaches SQLCipher. Outside this amendment: the derivation of K_val and the K_val wrap (ADR 0016), the nonce question (PRD OQ-109), and how the fields of one payload are serialized (item 5).

**Decision.**

1. **Construction.** AEAD_CHACHA20_POLY1305 of RFC 8439 section 2.8, through the `chacha20poly1305` crate (ADR 0045), under the 32-byte key K_val. One seal operation covers one item version. The output is a ciphertext as long as the plaintext and a 16-byte tag.

2. **Associated data.** AEAD associated data under K_val, label `item-payload/v1`. Every field is fixed-width, so none has a length prefix, and the whole is always 65 bytes.

    | # | Field | Encoding (rule n) | Width or cap |
    |---|---|---|---|
    | 1 | Label `item-payload/v1` | Encoded label: 15 ASCII bytes, then 0x00 (rule 3) | 16 bytes |
    | 2 | Vault id | Raw identifier (rule 8) | 16 bytes |
    | 3 | Item id | Raw identifier (rule 8) | 16 bytes |
    | 4 | Version id | Raw identifier (rule 8) | 16 bytes |
    | 5 | Format byte, `0x01` | u8 format version (rule 6) | 1 byte |

    - **Version id, not version number.** Field 4 is the 128-bit version id, as this ADR, ADR 0051 rule 2 and SEC 5.1 write it. The version number is a different field of the version row (ADR 0051, fields per type; IMPLEMENTATION_PLAN 6.1): a u64 that starts at 1 (rules 6 and 17). It is not in the AAD, and the seal does not authenticate it. An all-zero identifier is never issued (rule 17), and the seal refuses one with a typed error.
    - **No key epoch (proposed choice).** A sealed value belongs to the K_val derived from the MK of the vault generation whose database holds the row. MK, and so K_val, is new whenever the key epoch rises (SEC 5.3), so a value from another epoch does not open under the current K_val, and an epoch field would add nothing. A rotation or a restore opens each value under the old K_val and seals it again under the new one; the vault, item and version ids do not change, so the 65 bytes are the same and only the nonce, the ciphertext and the tag differ.
    - **Format byte inside the AAD (proposed choice).** The records give the byte beside the AAD and do not say whether it is also inside. Proposed: inside, as the last field, so the four fields of the Accepted text keep their order. Reason: outside the AAD the byte is read before anything authenticates it, so once a second format exists, a changed byte would send a stored value to the other format's rules with nothing in the seal to detect the change; inside, a changed byte gives different AAD and the tag does not verify. The cost is one byte of AAD and no stored byte. The alternative, leaving it outside, is equal only while `0x01` is the only value.
    - **Order of checks.** The reader refuses any format byte other than `0x01` first, then builds the AAD from the byte it read and from the identifiers of the row it is opening, never from identifiers stored beside the ciphertext.

3. **Stored form.** The sealed payload field of the version row (SA 5.1) holds these bytes and nothing else.

    | # | Field | Encoding (rule n) | Width or cap |
    |---|---|---|---|
    | 1 | Format byte, `0x01` | u8 (rule 6) | 1 byte |
    | 2 | Nonce | Raw bytes | 12 bytes |
    | 3 | Ciphertext | Raw bytes, as long as the plaintext; its length is the stored length minus 29 | 0 to 1,048,576 bytes |
    | 4 | Tag | Raw bytes | 16 bytes |

    - **Order (proposed choice).** Format byte first, because it decides how the rest is read. Nonce, ciphertext, tag is the order in which the reader needs them. The ciphertext then the tag is also the output order of RFC 8439 section 2.8; no record of this repository states an order.
    - **Cap (proposed choice).** At most 1,048,576 bytes (1 MiB) of plaintext, so at most 1,048,605 stored bytes. The one recorded cap is 64 KiB for each value an agent writes (ADR 0028, L-1), which stays and is checked before the seal; no record caps a whole payload, which can also hold notes and custom fields that the owner imports. The seal refuses a plaintext over the cap, so nothing is stored that could not be opened.
    - **Refusals.** A stored form shorter than 29 bytes or over the cap, an unknown format byte, or a tag that does not verify gives a typed error and no plaintext. Nothing is repaired, and no other format or key is tried. An empty field is not a stored form: it is the state of a cleared version (IMPLEMENTATION_PLAN 6.1), it is never passed to the seal, and no 0.1 action creates it (ADR 0059: `clear_versions` is absent).

4. **Nonce.** Field 2 of the stored form is the 12-byte nonce given to the AEAD, exactly as used. How its value is made is not decided here: it is the nonce rule of this ADR in force when the seal is built, which is open as PRD OQ-109 and is ruled by a separate amendment. Every seal operation takes its own nonce under that rule, a restored version and a value sealed again under a new K_val included; if no nonce can be made under it, nothing is sealed. The layout holds for any rule that gives a 12-byte nonce. If the ruling gives another width, items 2 and 3 are corrected before any value is stored; once values are stored, another width takes a new format byte value.

5. **Plaintext.** The plaintext is the version's sensitive payload: the fields that ADR 0051 (fields per type) marks "sealed" for the item's type. An AEAD plaintext is not a covered input (rule 1), and the seal treats it as one opaque byte string. Several types put more than one field in one payload (a website login: password, authenticator seed, username, notes, custom fields), and no record says how those fields are joined into bytes. This amendment does not decide it. It belongs to an amendment of ADR 0051, which gives the serialization a version of its own, and it is needed before the first payload is stored. The first payload stored is the canary item of setup (SA 6.2 step 6; ADR 0015), which is sealed in this layout like any other version, under its own item id and version id; no record gives its item type or its plaintext, and the same ADR 0051 amendment gives both. The bytes of one field, the authenticator seed, are given by the ADR 0045 amendment of 2026-12-22 on the TOTP seed record (Proposed).

6. **Label uses.** `item-payload/v1` has two uses: the HKDF info of K_val (SA 5.2) and the first field of this AAD. Rule 2 allows exactly this case, because Accepted text already gives the label both uses, and the registry records both in one entry. This amendment needs no new label and gives no label another use.

7. **Raw key form of K_db (proposed choice).** SQLCipher takes K_db in its raw key form, so it runs no password-based derivation on it: the 67 ASCII bytes `x'`, then the 64 hexadecimal digits of the 32 bytes of K_db in order, then `'`. The 32 bytes are never passed as they are, because SQLCipher would treat them as a passphrase. No salt is passed: SQLCipher makes a random 16-byte salt for each file and keeps it in the first 16 bytes of that file. Every file under K_db (`vault.db` and each closed `log-<n>.db`) is opened with this form, and every `ATTACH` of such a file states the key. A wrong key shows only at the first read, so the core reads the schema right after it sets the key and refuses to continue on an error. The 67 bytes are key material: they are held only in the secret buffer type. Which call carries them, and what copies SQLCipher keeps, is measured by F2/S-2 (SEC 6).

**Evidence.**

- RFC 8439 section 2.8: a 256-bit key; "A 96-bit nonce -- different for each invocation with the same key"; the output "is the concatenation of" "A ciphertext of the same length as the plaintext" and "A 128-bit tag"; the nonce is exactly 12 octets; the plaintext is at most 274,877,906,880 bytes and the associated data at most 2^64-1 octets; "It is up to the application to create a structure in the AAD input if it is needed." VERIFIED (https://www.rfc-editor.org/rfc/rfc8439.txt , fetched 2026-12-22).
- RFC 8439 section 2.6, on the nonce: "This MUST be unique per invocation with the same key, so it MUST NOT be randomly generated." The current nonce rule departs from this wording, which is the subject of PRD OQ-109. VERIFIED (same source, fetched 2026-12-22).
- The `chacha20poly1305` crate, version 0.11.0, returns the tag after the ciphertext (`TagPosition::Postfix` in `src/lib.rs`) and also offers it apart (`encrypt_inout_detached`). VERIFIED (crate source from https://crates.io/crates/chacha20poly1305/0.11.0 , fetched 2026-12-22). The version is pinned at M1 and checked again then. The stored form above holds whichever way the crate returns the tag.
- SQLCipher raw key form: "it is the calling application's responsibility to ensure that the data provided is a 64 character hex string, which will be converted directly to 32 bytes (256 bits) of key data"; the salt is "generated randomly by SQLCipher and stored in the first 16 bytes of the database". VERIFIED (https://www.zetetic.net/sqlcipher/sqlcipher-api/ , fetched 2026-12-22). That the bundled build behaves so: UNVERIFIED until F5/SP-1.

**Consequences.**

- **Dependents at acceptance.** ADR 0051 rule 2 and the Values row of SEC 5.1 list four AAD fields; each gains a pointer to this layout, whose fifth field is the format byte (in ADR 0051, which is Accepted, by a dated Amendment). The registry entry of `item-payload/v1` in SA 5.2 records both uses. The layout is published in the format document under `docs/format/` (rule 14). The ADR index entry of this ADR is updated.
- **Vectors needed, not written here.** They wait for M1 (spike F5/SP-10) and are checked against an independent implementation (ADR 0042): a seal with fixed key, nonce, identifiers and plaintext; an empty plaintext and one at the cap. Refusal cases: each identifier changed in turn, format byte 0x00 and 0x02, a changed nonce, ciphertext and tag byte, a stored form of 28 bytes, one cut short by a byte, one with a byte added, and one over the cap; and, on the sealing side, a plaintext over the cap and an all-zero identifier in each place.
- **What stays open.** The nonce rule (PRD OQ-109), the serialization of a payload with several fields, and the type and plaintext of the canary item (item 5).
- No guard changes, and no security claim is added (SEC 11 unchanged).

## Amendment (2026-12-22): recommendation on the value-seal nonce rule, OQ-109 (Proposed)

**Status of this amendment: Proposed.** It decides nothing: OQ-109 stays open in PRD section 21 until the ADR 0042 review and the maintainers rule. Until then the text above stands unchanged.

**Context.** This ADR seals each item version with ChaCha20-Poly1305 under K_val and a random 12-byte nonce. ADR 0045 and ADR 0051 rule 2 repeat that rule, and ADR 0045 gives it to the inner slot D wrap (ADR 0008) too. The ADR 0016 amendment of 2026-12-22 (Proposed, Decision 3) gives it to the K_val wrap under K_bk as well, until OQ-109 is ruled. RFC 8439 says such a nonce must not be randomly generated. This amendment gives fresh evidence, the collision arithmetic, the options and a recommendation. No code and no sealed data exist, so no option needs a data migration today.

**Evidence.**

- **RFC 8439 section 2.6** is the rule in question. The section defines how the one-time Poly1305 key is generated from the ChaCha20 key and nonce: "The protocol will specify a 96-bit or 64-bit nonce. This MUST be unique per invocation with the same key, so it MUST NOT be randomly generated. A counter is a good way to implement this, but other methods, such as a Linear Feedback Shift Register (LFSR) are also acceptable." It reaches the AEAD because section 2.8 says "First, a Poly1305 one-time key is generated from the 256-bit key and nonce using the procedure described in Section 2.6." and then encrypts "using the same key and nonce". VERIFIED (https://www.rfc-editor.org/rfc/rfc8439.txt , fetched 2026-12-22).
- **The other RFC 8439 sentences on nonces ask for uniqueness and do not mention random generation.** Section 2.3: "Words 13-15 are a nonce, which MUST not be repeated for the same key." Section 2.8: "A 96-bit nonce -- different for each invocation with the same key". Section 4: "The most important security consideration in implementing this document is the uniqueness of the nonce used in ChaCha20. Counters and LFSRs are both acceptable ways of generating unique nonces, as is encrypting a counter using a block cipher with a 64-bit block size such as DES. Note that it is not acceptable to use a truncation of a counter encrypted with block ciphers with 128-bit or 256-bit blocks, because such a truncation may repeat after a short time." Section 4 therefore accepts ways other than a plain counter, but each one it accepts cannot repeat within its period, and it does not name random generation. Its last sentence counts against a random 96-bit nonce: it refuses a 96-bit value cut from a longer encrypted counter because such a value may repeat, and a random 96-bit value may repeat too. VERIFIED (same source and date).
- **Nonce sizes in RFC 8439.** Section 2.3: "the original ChaCha had a 64-bit nonce and 64-bit block count. We have modified this here". Section 2.8 leaves a protocol nonce of another length to the protocol document: "it is up to the protocol document to define how to transform the protocol nonce into a 96-bit nonce". VERIFIED (same source and date).
- **Cost of a repeated nonce.** Section 4: "If a nonce is repeated, then both the one-time Poly1305 key and the keystream are identical between the messages. This reveals the XOR of the plaintexts, because the XOR of the plaintexts is equal to the XOR of the ciphertexts." Section 2.5 makes the Poly1305 key a one-time key, so the two messages also lose the forgery protection that rests on it: an attacker who holds both can work out that key and forge other messages under the same nonce, with any AAD, so the binding to item and version fails there too. VERIFIED for the quotes (same source and date); the last sentence is this amendment's reading.
- **Errata.** None of the eight errata listed for RFC 8439 (five verified, one held, two rejected) changes a rule on nonce generation. VERIFIED (https://www.rfc-editor.org/errata/rfc8439 , fetched 2026-12-22).
- **The crate already contains XChaCha20-Poly1305.** `chacha20poly1305` 0.11.0 (published 2026-06-28, the latest stable release, not yanked) exports `XChaCha20Poly1305`, with a 24-byte nonce, behind no feature flag, and enables the `xchacha` feature of its dependency `chacha20` 0.10 unconditionally. The dependency tree is the same for both types, so no crate is added. The crate's test file runs Wycheproof vectors for both. VERIFIED (https://crates.io/api/v1/crates/chacha20poly1305 and the source at tag `chacha20poly1305-v0.11.0`, https://raw.githubusercontent.com/RustCrypto/AEADs/chacha20poly1305-v0.11.0/chacha20poly1305/ , fetched 2026-12-22). `chacha20` 0.10.0 and 0.10.1 are yanked and 0.10.2 is not, so the pin must resolve to 0.10.2 or later. The project gives the reason: "The yanked versions contain UB in SSE2 backend, see #580." (UB is undefined behaviour; SSE2 is an x86 instruction set, so an Apple silicon build does not contain that backend, which is this amendment's inference.) VERIFIED for the yanks (https://crates.io/api/v1/crates/chacha20 ) and the reason (https://github.com/RustCrypto/stream-ciphers/pull/583 ), both fetched 2026-12-22.
- **The crate's own nonce guidance** is the code comment "MUST be unique per message", beside a randomly generated nonce, for both types; the crate source and README read for this amendment give no limit for random 12-byte nonces. The `aead` crate, which it re-exports, does: the documentation of its `Nonce` type applies the limit of 2^32 messages per key of NIST SP 800-38D to random nonces, and names the 192-bit nonce of `XChaCha20Poly1305` as large enough to avoid the risk (`src/lib.rs` of the published `aead` 0.6.1, fetched from crates.io 2026-12-22). The `chacha20poly1305` changelog for 0.11.0 lists as removed the "`std` and `stream` features"; the counter-based STREAM helper is now a separate crate, `aead-stream`, which is outside the ADR 0045 set. VERIFIED (same tag; https://crates.io/api/v1/crates/aead-stream , fetched 2026-12-22).
- **Key residue in memory.** XChaCha20-Poly1305 runs HChaCha20 on K_val before each seal and each open. In `chacha20` 0.10.2 the function `hchacha` keeps its working state in a local array, and `XChaChaCore::new` keeps the derived subkey in a local value; neither is wiped, with or without the `zeroize` feature. HChaCha20 does not add the input state at the end, so its full final state can be run backwards to K_val. The `zeroize` feature of `chacha20poly1305` is off by default, for both types. When on, it wipes the cipher's own key copy, the cipher state kept in `ChaChaCore` and the temporary buffer that holds the one-time Poly1305 key. With either type, at least three more places stay unwiped: the authenticator state in `poly1305`, which holds the one-time key and is wiped only under that crate's own `zeroize` feature; the 64-byte keystream buffer of the stream wrapper in `cipher`, a type of `block-buffer` that is wiped only when the `zeroize` feature of `block-buffer` is on; and, on Apple silicon, the local copies of the NEON code in `chacha20`, which hold keystream and the key that ChaCha20 runs under: K_val itself with the 12-byte type, the derived subkey with XChaCha20. `chacha20poly1305` turns on neither of those two features. Another crate of the same build can turn on the one of `block-buffer`: the `zeroize` feature of `cipher` does it, and so does that of `digest`, which the `zeroize` features of `hmac` and `sha2` turn on. The wipe then depends on that other crate and is lost without a notice if its feature is dropped. So both types can leave K_val, or a state that leads back to it, in memory. The full list of such places is the work of `F2/S-2`. VERIFIED for the source (`Cargo.toml`, `src/lib.rs`, `src/xchacha.rs` and `src/backends/neon.rs` of the published `chacha20` 0.10.2; `Cargo.toml`, `src/lib.rs` and `src/cipher.rs` of the published `chacha20poly1305` 0.11.0; `Cargo.toml` and `src/lib.rs` of the published `poly1305` 0.9.1; `Cargo.toml` and `src/stream/wrapper.rs` of the published `cipher` 0.5.3; `Cargo.toml` and `src/read.rs` of the published `block-buffer` 0.12.3; `Cargo.toml` of the published `digest` 0.11.3, `hmac` 0.13.0 and `sha2` 0.11.0; all fetched from crates.io 2026-12-22). Whether these values stay in memory in a compiled build is UNVERIFIED.
- **Audit.** The crate README says: "This crate has received one security audit by NCC Group, with no significant findings." (link markup removed). Its link is to a report post of 2020-02-26. VERIFIED for the statement and the link (same tag, fetched 2026-12-22). The report names its target as the `aes-gcm` and `chacha20poly1305` crates at commit `a15698fdba23ffb17b84d9ecaa2c9c80706ecf03` of the AEADs repository, where the version of `chacha20poly1305` is 0.3.0; it did not cover 0.11.0. That commit already contains `XChaCha20Poly1305` (`chacha20poly1305/src/xchacha20poly1305.rs`, behind a feature that was on by default), but the report text never mentions XChaCha. VERIFIED (report: https://web.archive.org/web/20200929011538/https://research.nccgroup.com/wp-content/uploads/2020/02/NCC_Group_MobileCoin_RustCrypto_AESGCM_ChaCha20Poly1305_Implementation_Review_2020-02-12_v1.0.pdf ; source: https://github.com/RustCrypto/AEADs/tree/a15698fdba23ffb17b84d9ecaa2c9c80706ecf03 ; both fetched 2026-12-22). Whether the reviewers examined the XChaCha code is UNVERIFIED, so this amendment does not count it as audited.
- **XChaCha20-Poly1305 has no RFC.** Its document is the CFRG draft `draft-irtf-cfrg-xchacha-03` (2020-01-10), whose page reads "Expired Internet-Draft (cfrg RG)", "This I-D is not endorsed by the IETF and has no formal standing in the IETF standards process." and "Dead IRTF Document". VERIFIED (https://datatracker.ietf.org/doc/draft-irtf-cfrg-xchacha/ , fetched 2026-12-22). The crate's documentation says the same: "No authoritative specification exists for XChaCha20Poly1305, however the construction has "rough consensus and running code" in the form of several interoperable libraries and protocols (e.g. libsodium, WireGuard)". VERIFIED (crate source, same tag).
- **What the draft says about random nonces.** Section 2.1: "The nonce used by the original ChaCha20-Poly1305 is too short to safely use with random strings for long-lived keys. XChaCha20-Poly1305 does not have this restriction." and "with XChaCha20-Poly1305, users can safely generate a random 192-bit nonce for each message and not worry about nonce-reuse vulnerabilities." and, on the limit, "A more conservative threshold (2^-32 chance of collision) still allows for 2^80 messages to be sent under a single key." and "As long as ChaCha20-Poly1305 is a secure AEAD cipher and ChaCha is a secure pseudorandom function (PRF), XChaCha20-Poly1305 is secure." Its section 3.1 carries the proof argument. Section 2.3 derives a subkey from the key and the first 16 nonce bytes with HChaCha20, then runs RFC 8439 ChaCha20 under that subkey with the other 8 bytes "prefixed by 4 NUL bytes". VERIFIED (https://www.ietf.org/archive/id/draft-irtf-cfrg-xchacha-03.txt , fetched 2026-12-22).
- **libsodium** says of the same construction: "Unlike other variants directly using the ChaCha20 cipher, generating a random nonce for each message is acceptable with this XChaCha20-based construction, provided that the output of the PRNG is indistinguishable from random data." VERIFIED (https://doc.libsodium.org/secret-key_cryptography/aead/chacha20-poly1305/xchacha20-poly1305_construction , fetched 2026-12-22).
- **NIST SP 800-38D section 8.3, an analogy only.** It is a rule for AES-GCM and does not bind ChaCha20-Poly1305. For randomly generated IVs of any length, "The total number of invocations of the authenticated encryption function shall not exceed 2^32, including all IV lengths and all instances of the authenticated encryption function with the given key." It shows that a standard for a comparable AEAD allows random 96-bit nonces under a hard limit per key, which RFC 8439 does not. VERIFIED (https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf , fetched 2026-12-22; the exponent is written as 2^32 here).

**Collision arithmetic.** For n random nonces of b bits under one key, the chance that any two are equal is about n(n-1)/2 divided by 2^b, so about n^2 / 2^(b+1): n^2 / 2^97 for 96 bits and n^2 / 2^193 for 192 bits. This is the birthday bound, worked out here, not a cited figure. It is an upper bound on the exact value. It assumes that `getrandom` returns uniform output.

| Seals under one key (n) | 96-bit nonce, n^2 / 2^97 | 192-bit nonce, n^2 / 2^193 |
|---|---|---|
| 10^3 | 6.3 x 10^-24 (2^-77) | 8.0 x 10^-53 (2^-173) |
| 10^4 | 6.3 x 10^-22 (2^-70) | 8.0 x 10^-51 (2^-166) |
| 10^6 | 6.3 x 10^-18 (2^-57) | 8.0 x 10^-47 (2^-153) |
| 2^27 (about 1.3 x 10^8) | 1.1 x 10^-13 (2^-43) | 1.4 x 10^-42 (2^-139) |
| 10^9 | 6.3 x 10^-12 (2^-37) | 8.0 x 10^-41 (2^-133) |
| 2^32 | 1.2 x 10^-10 (2^-33) | 1.5 x 10^-39 (2^-129) |

- **Value seals under one K_val.** At the first write limit of 200 agent writes a day (PD-38), ten years give 200 x 3,650 = 730,000 seals. ADR 0059 raises that limit for 0.1 to a number not set yet and gives imports their own cap, so the records fix no firm maximum. This amendment takes 2^27 seals under one K_val as its upper case, the count behind the 2^-43 of research note R5 finding F7, which puts a single-user vault below 10^8: about 2^-43 with 96 bits, 2^-139 with 192 bits. Over ten years 2^27 seals are about 36,800 a day. It is an assumption, not a recorded limit. K_val changes only at a full rotation, which in 0.1 happens only at a restore, so n does not restart in normal use; a restore seals every kept version again under the new K_val, so n then restarts at that number of versions.
- **K_val wrap under K_bk.** K_bk is used once, at setup, rotation or re-issue (SA 5.2), and each manifest carries a copy of the stored wrap, not a new one. So n is 1 for each K_bk and no two nonces meet under one key, with either size. If a later design wrapped again at every backup, 10^4 backups would give the 10^4 row.
- **Inner slot D wrap (0.2).** K_e is new at every unlock and seals once (ADR 0008), so n is 1 there too.

**Options.**

| Option | Correctness and RFC conformity | Crate | Storage | Migration | Failure modes |
|---|---|---|---|---|---|
| (a) Keep the random 12-byte nonce, add a seal limit per K_val, and record the deviation | Collision chance very small at the expected n, but it departs from a "MUST NOT" of the AEAD's own specification for as long as the format lives | In the set | 12 bytes per version | None | The limit has to be enforced at every seal, and a rolled-back database undercounts the seals already made; depends on `getrandom`. On Apple silicon each seal and open can leave a copy of K_val unwiped on the stack |
| (b) XChaCha20-Poly1305 with a random 24-byte nonce | Random nonces are the documented use of the construction. Uniqueness is still by probability. The specification is an expired draft, not an RFC | In the set, same crate, no new dependency or feature | 24 bytes per version, 12 more (about 12 MB for 10^6 versions, 1.6 GB for 2^27) | None before the first build | Depends on `getrandom`, as (a) does. Each seal and open can leave a state that leads back to K_val, and a subkey, unwiped on the stack, on every platform |
| (c) 12-byte nonce from a persisted counter | Follows RFC 8439 sections 2.6 and 4 to the letter, if the counter never goes back | In the set, but the counter is Kexat's own code | 12 bytes per version, plus the counter | None before the first build | A crash after a sealed value left the process and before the counter was committed, or a database file put back from a disk snapshot or a copy while K_val stays the same, repeats nonces with certainty, not by chance. A Kexat restore is safe because it makes a new K_val |
| (d) A key per value, HKDF from K_val with a random salt, then a fixed nonce | Each derived key seals once, so the nonce is unique for its key; uniqueness moves to the random salt | In the set | A salt of 16 to 32 bytes per version | None before the first build | Kexat would own the composition: salt size, label, info encoding, key lifetime |

- **On (d) and AGENTS.md section 3 rule 1.** HKDF with a salt is standard and deriving a key per message is a known pattern (R5 finding F10 records it in age). The exact combination here would still be Kexat's own, with a new registered label (ADR 0016) and no outside specification or vectors for the whole. It is close enough to a new construction that this amendment treats it as one. XChaCha20-Poly1305 applies the same idea, a subkey from the key and part of a long random nonce, in a published form with independent implementations.
- **On (c).** R5 recommendation R4 says "Never write nonce or counter code by hand", and the rollback case is the failure that a database restored outside Kexat would bring. The rollback is the stronger case: a crash repeats a nonce only if a sealed value left the process before the counter was committed.
- **Outside this comparison.** AES-GCM-SIV (RFC 8452, for nonce misuse) and XAES-256-GCM (C2SP, for random 192-bit nonces) are not in the ADR 0045 set, so each would need its own dependency decision. VERIFIED for what each is for (https://www.rfc-editor.org/rfc/rfc8452.txt and https://c2sp.org/XAES-256-GCM , fetched 2026-12-22).

**Recommendation: option (b).** Seal every item version with XChaCha20-Poly1305, `XChaCha20Poly1305` of the `chacha20poly1305` crate, with a fresh random 24-byte nonce from `getrandom` for each seal; if `getrandom` returns an error, the seal is refused. The crate's `zeroize` feature is on. K_val and the AAD fields stay as they are, except the value of the format byte, which the amendment above on the byte layout puts in the AAD: it takes the new value below.

1. It moves to a construction whose own specification covers random nonces, where RFC 8439 forbids them. The inner RFC 8439 call still receives 8 random nonce bytes, so the literal departure from the section 2.6 sentence remains; it is recorded here, and the draft's own argument covers it.
2. It keeps no state, so a crash, a rollback or a copied database cannot make a nonce repeat other than by chance. One case remains, as it does for (a): a virtual machine resumed twice from one memory snapshot may replay the state of the random generator (UNVERIFIED for macOS guests).
3. It adds 96 bits to the collision bound at every n, so no seal limit per key is needed at any volume a vault can reach.
4. It adds no crate and no nonce code of Kexat's own, and the type needs no feature flag; the `zeroize` feature is wanted with option (a) too. R5 recommendation R4 allowed XChaCha only if "a Rust or Go core already ships it as a library function"; the core is now Rust (ADR 0044) and the crate ships it.
5. Doing it before the first build costs no migration; later it costs a reseal of every version.

What speaks against it, for the review to weigh: its specification is an expired draft; the audit report does not mention it and covers version 0.3.0 only; the crate leaves the HChaCha20 state and the subkey unwiped, one more unavoidable sink for the list that `F2/S-2` owns (AGENTS.md section 7.2), beside the places that both options leave unwiped, among them a copy of K_val itself with option (a) on Apple silicon (turning on the `zeroize` feature of `poly1305` would need a direct dependency on that crate, which is a separate decision; the `zeroize` feature of `sha2`, a crate of the ADR 0045 set, turns on the wipe of the keystream buffer; neither reaches the NEON copies); and the step from the draft to RFC 8439 passes random bytes in the inner nonce, so the recommendation does not meet the section 2.6 sentence literally but moves to a construction whose own argument covers that use. Option (a) has a collision chance of about 2^-43 at 2^27 seals, so if maintainers do not accept a construction without an RFC, (a) with a limit of 2^32 seals per K_val (2^-33) and the deviation written here is the fallback, not (c) or (d).

For the two wraps that seal once per key, either nonce size meets the uniqueness rule in practice. This amendment recommends the same rule for them, so that the vault has one AEAD and one nonce rule; the decision belongs to ADR 0016 and ADR 0008.

**What maintainers and the ADR 0042 review must rule on.**

- Whether option (b) replaces the nonce rule of this ADR, and that of ADR 0008 for the inner slot D wrap and of ADR 0016 for the K_val wrap (OQ-109).
- Whether XChaCha20-Poly1305 counts as a vetted construction under AGENTS.md section 3 rule 1 although its specification is an expired draft.

**What a ruling for (b) would change.** The list names the places found on 2026-12-22. Any other text of these records that states the cipher, the 12-byte nonce or the format byte `0x01` of the value seal, the inner slot D wrap or the K_val wrap, or that calls their nonce rule open, is read with the ruling too.

- **Format byte.** A new value, `0x02`, for XChaCha20-Poly1305 with a 24-byte nonce. The decoder accepts only that value; `0x01` is retired and never reused, so no text or vector that carries `0x01` can be read as the new form. SEC 5.1 gives `0x01` to this seal today.
- **The older text of this ADR.** Its title, the value-seal item of its Security and operational implications, its Decision and its amendment of 2026-12-09 name the cipher, the 12-byte nonce or the format byte `0x01`. The text stays as written and is read with the ruling.
- **The amendment above on the byte layout of the value seal.** Its item 1 names XChaCha20-Poly1305 of the draft in place of the RFC 8439 construction. In item 2, field 5, the item "Format byte inside the AAD" (which speaks of `0x01` as the only value) and the order of checks take `0x02`; the AAD stays 65 bytes. In item 3, the format byte is `0x02` and the nonce is 24 bytes, so the ciphertext length is the stored length minus 41, a stored form is at least 41 and at most 1,048,617 bytes, and a shorter one is refused. Item 4 states the 24-byte nonce. In its vectors, the refused format bytes include `0x00`, `0x01` and `0x03`, and the short stored form is 40 bytes. Its Context and Evidence describe the 12-byte form and gain a pointer to the ruling. Its status paragraph, its scope, item 4 and its item "What stays open" call the nonce rule open and take the ruling.
- **ADR 0045.** Its AEAD row, its requirement for the value seal and item 7 of its amendment on TOTP, and item 1 of its amendment on the TOTP seed record, name XChaCha20-Poly1305 with 24-byte nonces, through an amendment of that ADR. The item "What stays open" of its amendment on the TOTP seed record no longer names the value-seal nonce rule. The crate allowlist does not change.
- **ADR 0016.** In Decision 3 of its amendment of 2026-12-22, the K_val wrap takes the new construction, a 24-byte nonce and format version 2, which is also field 2 of its associated data; the associated data stays 38 bytes and the stored form grows from 61 to 73 bytes, so the length check, the vectors for 60 and 62 bytes and the vector for version 2 change with it. The item on output lengths in Decision 2 of that amendment names the cipher. These places of that amendment call the nonce rule open and take the ruling: its status paragraph, the paragraph "Nonce rule" of Decision 3, the K_val wrap row and the value-seal row of "Coverage for 0.1", and the item "What stays open". The cipher name in its amendment of 2026-12-09 and in the opening of its amendment of 2026-12-13, the vector line under its Evidence (F5/SP-10), and, in the amendment of 2026-12-13, the `0x01` format byte in rules 6 and 15, the last item of rule 15 and the item "The value-seal nonce and RFC 8439" (both treat the nonce rule as an open question, and the second states the 12-byte nonce) change too.
- **ADR 0015.** In its amendment of 2026-12-22, the manifest field `kval_wrap` holds 73 bytes, so 146 hexadecimal digits instead of 122, and the greatest manifest size stated there becomes 946,918 bytes, still under the 1 MiB cap. That amendment gives a changed field a new format version, so `format_version` of the manifest becomes `2`, and the reader's check of it and the vector for version 2 change with it; the delta and segment formats do not carry the field and keep `1`.
- **ADR 0008.** The inner slot D wrap takes the same rule, through an amendment before 0.2 builds it. Its amendment on the 0.1 key file names PRD OQ-109 for that nonce, in its item "Out of scope", and takes the ruling.
- **Dependents.** Each place that names the cipher, the nonce or the format byte of these seals:
  - ADR 0051 rule 2, and the title row of this ADR in the ADR index and in SA section 14.
  - SA 5.2, and the `slot_d.bin` row of SA 5.3.
  - SEC 5.1: the rows for the slot D inner layer, the values and the K_val wrap. SEC section 12: the row of the known-answer vectors (F5/SP-10).
  - THREAT_MODEL WA-05 and WA-06.
  - TESTING_STRATEGY, the known-answer tests item: RFC 8439 alone does not give an XChaCha20-Poly1305 vector.
  - IMPLEMENTATION_PLAN: the F5/SP-10 row (nonce size and AEAD vector), the crypto work package that lists slot D and the value seal, and the item version row of section 6.1 (format byte).
  - RISK_REGISTER R-25, which names the seal.
  - TECHNICAL_RESEARCH, the storage bullet that names the per-value cipher.

  PRD OQ-109 and RISK_REGISTER R-98 close with the ruling.

**Consequences.**

- While this is Proposed, nothing changes: no value seal, no inner slot D wrap and no K_val wrap is built before the ruling (PRD OQ-109).
- If (b) is accepted: 12 more bytes per version and one more ChaCha-sized block computation per seal and open; the vault depends on a construction without an RFC; a broken random source still breaks the seal, as it does today.
- No claim changes: SEC section 11 carries no text that depends on this choice being made.
- Revisit if the review finds a flaw in the draft's proof argument, if the crate drops or gates `XChaCha20Poly1305`, if an RFC for an extended-nonce AEAD is published, or if the K_val wrap or K_e comes to seal more than once per key.

## Amendment (2026-12-24): the SQLCipher version and its source crate (Proposed)

**Status of this amendment: Proposed.** The maintainers rule on it, because it changes the dependency allowlist. Nothing below is admitted to the allowlist, built or pinned until it is accepted.

**Context.** The Decision asks for SQLCipher 4.21.x, and the amendment of 2026-12-09 takes the C source from `libsqlite3-sys` and leaves open which version that is. The last `libsqlite3-sys` release that carries the SQLCipher source itself is 0.38.2, with SQLCipher 4.14.0. From 0.39.0 the source comes from a separate crate, `sqlcipher-src`, which is not on the allowlist. Spike F5/SP-1 cannot pass or fail its version check until the expected version and its source are settled. ADR 0027 also left open how its control on the SQLCipher source is met when the source arrives inside a pinned crate.

**Options considered.**

1. Admit `sqlcipher-src` and pin the newest set that `libsqlite3-sys` has released: SQLCipher 4.21.0. It meets the 4.21.x Decision and has no open advisory. The cost is one more crate, published by a third party.
2. Stay on `libsqlite3-sys` 0.38.2 with SQLCipher 4.14.0 and change the Decision to that version. Refused: 0.38.2 is in the affected range of RUSTSEC-2026-0459, so the advisory check of ADR 0044 would fail, and its SQLite is 3.51.3, older than the fixes of 3.54.0.
3. Take `sqlcipher-src` 419.0.6 through `libsqlite3-sys` 0.39.x. Refused: 419.0.6 is in the affected range of RUSTSEC-2026-0502, and it is not SQLCipher 4.21.x.
4. Take SQLCipher 4.22.0 (`sqlcipher-src` 422.0.0). Not possible today: no released `libsqlite3-sys` accepts it, because each release from 0.39.0 on requires one exact version of `sqlcipher-src`.

**Decision.**

1. **Pins.** The core and the storage spikes use exactly this set, each with its lockfile hash. A build of `rusqlite` 0.44.0 needs Rust 1.89.0 or later.

| Component | Pin | SHA-256 of the published crate file |
|---|---|---|
| `rusqlite`, feature `bundled-sqlcipher` | `=0.44.0` | `18c59678a9392184cbb205d0b162dd5a96950101ed44679c7afbe676dd6e2cb9` |
| `libsqlite3-sys` | `=0.41.0` | `7afda52a0fe64b054cb7027592478e1121f85e3a81cb767e9920eeb4578572aa` |
| `sqlcipher-src` | `=421.0.0` | `dbcf02307df45f68565e0dcba007c21db0973d911f1fd5956b24a2cea3f3f899` |
| SQLCipher (C source in `sqlcipher-src`) | 4.21.0 community, on SQLite 3.54.1 | `sqlcipher.c`: `db565bf8e296879ea1056b77e2ea57a36c3272c0c17f93bbc893614628984c7b` |

2. **Check of the whole crate (hard condition).** Zetetic makes SQLCipher; `sqlcipher-src` is published by one personal crates.io account, and nothing in the package or on crates.io ties it to Zetetic. So the crate is not trusted as a source by itself. The check has three parts, and a failure of any part blocks the pin and goes to the maintainers.
   - **C source.** Before the allowlist entry for `sqlcipher-src` merges, the amalgamation is generated from the signed tag `v4.21.0` of the official repository (commit `367f8d64f4252a7c1dd478a56ebe4b31c66b1867`), after its signature is checked against the key Zetetic publishes, on a machine that holds no signing credentials. The generated `sqlite3.c`, `sqlite3.h` and `sqlite3ext.h` are compared byte for byte with the crate's `sqlcipher.c`, `sqlite3.h` and `sqlite3ext.h`. The crate's own `SHA256SUMS` file does not replace this comparison, because the same publisher writes both.
   - **The file that is compiled.** The crate's Rust code tells the build script of `libsqlite3-sys` which file to compile: the path `source_dir()` joined with `SOURCE_FILE`. The check resolves that path and confirms that it is the compared `sqlcipher.c`, and that the headers on the include path are the compared ones.
   - **Everything else in the package.** Every file of the package is on a reviewed list with its SHA-256. A file that is not on the list, is missing or has another hash fails the check. `src/lib.rs` and `src/libtomcrypt_sources.rs` run inside the build script of `libsqlite3-sys`, so they are audited as build-time code under ADR 0044, like a `build.rs`, at the first pin and at every change of it.

   All three parts pass before the allowlist entry merges, CI repeats them, and they run again at every change of the pin. This is how the control of ADR 0027 (F2 RT-12) is met for a source that arrives inside a crate (ADR 0027 amendment of 2026-12-24).
3. **CommonCrypto only, built from the compared source.** On macOS the only allowed provider is CommonCrypto. Environment variables, Cargo configuration files, the command line, flags for the Rust compiler and files left by an earlier build can each change what is built. This item therefore sets outcomes, and each one is a hard condition. The exact variables, keys, flags and messages that reach them can be proven only by running the build, and the core has no build before M1. Ticket [#221](https://github.com/quiet-node/kexat/issues/221) settles and records them, and it is done before the first build of the core that links SQLCipher is accepted.

   These bind every build of the core, developer, test, coverage and fuzzing builds included:
   - **Provider.** SQLCipher uses CommonCrypto. A setting that would select another provider, or a library found on the machine, stops the build.
   - **Closed inputs.** The environment, the Cargo configuration and the command lines of each kind of build are closed lists with recorded values. Anything that is not on the list of that kind of build, or that has another value, stops the build. No entry of any list changes the C source, the crypto provider or the library that is linked. An entry that reaches the C compile in any way, a flag for the Rust compiler included, is on a list only together with its recorded effect on the compiler command.
   - **Source.** The only C file compiled for SQLCipher is the `sqlcipher.c` whose hash is in item 1, with the compared headers.
   - **Libraries.** No other SQLite, SQLCipher or OpenSSL library is linked.
   - **Flags and features.** `LIBSQLITE3_FLAGS` has one exact recorded value. It serves `SQLITE_TEMP_STORE=3` (amendment of 2026-12-09) and item 5, and never names a crypto provider. The features `bundled-sqlcipher-vendored-openssl`, `loadable_extension` and `load_extension` stay off.
   - **Checks at open.** The checks of `cipher_version` and `cipher_provider` at every open stay. They refuse to start on a mismatch.

   These bind the build check in CI and every release build as well:
   - **Empty folders.** Each of these builds starts from new, empty target and build folders, and restores none from a cache.
   - **Compiler command.** The whole command that compiles SQLCipher, the compiler included, equals one recorded argument list. Only the parts that the list marks as derived from this build's own folders may differ.
   - **Proof.** The output of the run that made the binary shows that the source was compiled in that run, from which file, with which command and with which libraries. A missing proof is a failure. The checks at open do not replace it, because a substituted library, or the same source built with other flags, can report the expected version and provider.

   Item 3 binds whether or not ADR 0057 (Proposed), which sets a like rule for the courier's TLS provider, is accepted.
4. **Licences.** The licence check of ADR 0044 covers every licence in the package, compiled or not: MIT, BSD-3-Clause (SQLCipher), `blessing` (SQLite) and WTFPL (LibTomCrypt, in the package but not compiled: the build script of `libsqlite3-sys` compiles only `sqlcipher.c`). `blessing` and WTFPL are not on the list of ADR 0032. The ADR 0032 amendment of 2026-12-24 allows these two for `sqlcipher-src` only.
5. **Unused modules are compiled out.** By default the `libsqlite3-sys` build script turns on extension loading, FTS3, FTS5 and R-Tree, and in that build each new connection starts with the C interface for loading extensions on. The design of Kexat uses none of them, and extension loading can bring native code into the process that holds the vault keys. The build script passes the value of `LIBSQLITE3_FLAGS` after its own flags, so that value removes them:
   - The recorded value holds `-USQLITE_ENABLE_LOAD_EXTENSION -DSQLITE_OMIT_LOAD_EXTENSION -USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE`, next to the setting for `SQLITE_TEMP_STORE=3`.
   - A build check reads `PRAGMA compile_options` from the built core. It fails unless `OMIT_LOAD_EXTENSION` is listed and no `ENABLE_LOAD_EXTENSION`, `ENABLE_FTS3`, `ENABLE_FTS3_PARENTHESIS`, `ENABLE_FTS5` or `ENABLE_RTREE` is listed.
   - The other options that the build script sets stay as released. If the build fails without one of the removed modules, that is a result to raise, not a reason to put the module back quietly.

**Evidence.** All read on 2026-12-24 unless a date is given. Files were read, not built or run.

- VERIFIED (crates.io API and the published crate files, whose SHA-256 matched the API values): the versions and hashes of the table; `rusqlite` 0.44.0 states Rust 1.89.0 as its minimum; `rusqlite` 0.44.0 and `libsqlite3-sys` 0.41.0, both of 2026-12-10, are the newest releases; `libsqlite3-sys` 0.39.0 requires `sqlcipher-src` `=419.0.6`, 0.40.0 requires `=420.0.0` and 0.41.0 requires `=421.0.0`; `sqlcipher-src` 421.0.0, of 2026-12-01, has one owner, a personal account, no build script and no dependencies, and 422.0.0 (SQLCipher 4.22.0, SQLite 3.55.0), of 2026-12-16, is its newest release; none of these versions is yanked.
- VERIFIED (the published crate file of `libsqlite3-sys` 0.38.2, whose SHA-256 matched the API value): it carries SQLCipher 4.14.0 on SQLite 3.51.3.
- VERIFIED (the package of `sqlcipher-src` 421.0.0): it declares the licence `MIT AND BSD-3-Clause AND blessing AND WTFPL`; it holds the source of LibTomCrypt, which its own licence file offers as public domain or under WTFPL; `src/lib.rs` names the folder and the file to compile, and no text in the package claims a tie to Zetetic.
- VERIFIED (`sqlcipher.c` in the crate): SQLCipher 4.21.0 community, SQLite 3.54.1; the default state of extension loading and the names that `PRAGMA compile_options` reports in item 5. VERIFIED (https://www.sqlite.org/compile.html): `SQLITE_OMIT_LOAD_EXTENSION` omits the whole extension loading mechanism.
- VERIFIED (`build.rs` of `libsqlite3-sys` 0.41.0): a variable that names an OpenSSL folder switches the build to OpenSSL, also on macOS, and `LIBSQLITE3_SYS_USE_PKG_CONFIG` links a library found on the machine; it compiles only the file that `sqlcipher-src` names, and no LibTomCrypt file; the default modules of item 5; `LIBSQLITE3_FLAGS` accepts `-D` and `-U` values and passes them after the script's own flags, `SQLITE_TEMP_STORE=2` among them.
- VERIFIED (https://doc.rust-lang.org/cargo/reference/config.html and https://doc.rust-lang.org/cargo/reference/build-scripts.html): Cargo merges configuration files from the current folder, every parent folder and the Cargo home; the file and `--config` can set variables for build scripts, or replace a crate's build script with a library that they name; Cargo runs a build script again only when something it tracks for that script has changed, so a library from an earlier build can be reused. VERIFIED (source of the crate `cc` 1.15.0, which runs the C compiler): it adds flags for the C compiler from the environment, and it passes on the C forms of some flags for the Rust compiler. The details, with their sources, are in the ticket of item 3.
- VERIFIED (GitHub API of the official repository): the tag `v4.21.0` is signed, and GitHub reports the signature as valid. VERIFIED (scripts of the crate's repository at the commit named in the package): the publisher states the same tag and commit as its source, checks the tag's signature, and copies the generated files without a change. This is the publisher's own statement; item 2 is the check.
- VERIFIED (2026-12-22, line by line): seven source files of the tag, the crypto provider files among them, match the packaged amalgamation.
- VERIFIED (RustSec database): RUSTSEC-2026-0459 affects `libsqlite3-sys` 0.6.0 to 0.38.2; RUSTSEC-2026-0502 affects `sqlcipher-src` 419.0.3 to 419.0.6; neither affects the pins.
- VERIFIED (https://www.sqlite.org/cves.html): no entry is open for SQLite 3.54.1. Several flaws fixed in 3.54.0 were in FTS3, FTS5 and R-Tree. VERIFIED (SQLCipher changelog): 4.22.0 moves to SQLite 3.55.0 and labels no change as a security fix.
- UNVERIFIED: that the whole packaged source equals the signed tag (item 2); that the three crates build and work together, also with the modules of item 5 removed, and what `cipher_version` and `cipher_provider` report (F5/SP-1); that a build meets every outcome of item 3 and shows the proof it asks for (the lists do not exist yet); which `SQLITE_TEMP_STORE` value the compiler keeps (F5/SP-2 and the build check of 2026-12-09); that the account that publishes the crate has no tie to Zetetic, beyond the absence of a stated one.

**Consequences and accepted compromises.** The version check of F5/SP-1 has a settled expectation: 4.21.0, provider CommonCrypto. The spike's own pin and the allowlist files change in later pull requests, after acceptance and after item 2 passes. The allowlist grows by one crate that carries C source and a small Rust library that runs at build time, and its publisher joins the parties that item 2 must check. The build differs from the default of `libsqlite3-sys` by the flags of item 5, so an update of the pins must confirm them again. ADR 0027 and ADR 0032 carry the matching amendments. SQLCipher stays the only C compiled at build time in the core's binaries. SQLCipher 4.22.0 and SQLite 3.55.0 wait for a `libsqlite3-sys` release. The Decision on SQLCipher 5.x is unchanged. No claim of SEC section 11 changes.

**Revisit conditions.** A `libsqlite3-sys` release that requires a newer `sqlcipher-src`; an advisory on any of the three crates, SQLCipher or SQLite; a failure of any part of item 2; a design that needs one of the modules of item 5; a change of the crate's owner or of how it is published; a failure of F5/SP-1.
