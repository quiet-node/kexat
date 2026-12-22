# ADR 0013: Storage: SQLCipher 4.21.x plus per-value ChaCha20-Poly1305 seal

## Status

Accepted 2026-12-07 (decision panel F5). Pending spikes F5/SP-1, F5/SP-2, F5/SP-3. Amended 2026-12-09 (PD-50, PD-51, see Amendment): SQLCipher through `rusqlite` `bundled-sqlcipher`; seal with the `chacha20poly1305` crate. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the value seal for release 0.1.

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
